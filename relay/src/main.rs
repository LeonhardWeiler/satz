mod log;

use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, State, WebSocketUpgrade};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use log::Log;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::task::block_in_place;
use tokio::time::{Instant, interval, timeout};

const HELLO: u8 = 0;
const UPDATE: u8 = log::UPDATE;
const SNAPSHOT: u8 = log::SNAPSHOT;
const CAUGHT_UP: u8 = 3;
const SAVED: u8 = 4;
const PRESENCE: u8 = 5;
const LEFT: u8 = 6;
const GONE: u8 = 7;
const REFUSED: u8 = 8;

const MAX_MESSAGE: usize = 64 << 20;
const MAX_PRESENCE: usize = 4 << 10;
const MAX_PROJECT: u64 = 512 << 20;
const MAX_TOTAL: u64 = 5 << 30;
const UNUSED: Duration = Duration::from_hours(90 * 24);
const PING: Duration = Duration::from_secs(30);

type Sent = (u32, Bytes);

struct Project {
    log: Log,
    out: broadcast::Sender<Sent>,
}

struct Relay {
    dir: PathBuf,
    open: Mutex<HashMap<String, Arc<Mutex<Project>>>>,
    people: AtomicU32,
}

fn frame(kind: u8, number: &[u8], payload: &[u8]) -> Bytes {
    [&[kind], number, payload].concat().into()
}

impl Relay {
    fn join(&self, id: &str, create: Option<[u8; 32]>) -> io::Result<Option<Arc<Mutex<Project>>>> {
        let mut open = self.open.lock().unwrap();
        if let Some(p) = open.get(id) {
            return Ok(Some(p.clone()));
        }
        let path = self.dir.join(id);
        let log = match (path.exists(), create) {
            (true, _) => Log::open(&path)?,
            (false, Some(writer)) if self.stored()? < MAX_TOTAL => Log::create(&path, writer)?,
            (false, Some(_)) => return Err(io::ErrorKind::StorageFull.into()),
            (false, None) => return Ok(None),
        };
        let p = Arc::new(Mutex::new(Project { log, out: broadcast::channel(64).0 }));
        open.insert(id.into(), p.clone());
        Ok(Some(p))
    }

    fn leave(&self, id: &str) {
        let mut open = self.open.lock().unwrap();
        if open.get(id).is_some_and(|p| p.lock().unwrap().out.receiver_count() == 0) {
            open.remove(id);
        }
    }

    fn stored(&self) -> io::Result<u64> {
        std::fs::read_dir(&self.dir)?.map(|f| Ok(f?.metadata()?.len())).sum()
    }

    fn sweep(&self) -> io::Result<()> {
        let open = self.open.lock().unwrap();
        for f in std::fs::read_dir(&self.dir)? {
            let f = f?;
            let used = f.metadata()?.modified()?.elapsed().unwrap_or_default() < UNUSED;
            if !used && !open.contains_key(&*f.file_name().to_string_lossy()) {
                std::fs::remove_file(f.path())?;
            }
        }
        Ok(())
    }
}

struct Hello {
    create: bool,
    since: u64,
    writer: Option<[u8; 32]>,
}

fn hello(b: &[u8]) -> Option<Hello> {
    let (&[HELLO, create, ref since @ ..], secret) = b.split_first_chunk::<10>()? else {
        return None;
    };
    Some(Hello {
        create: create == 1,
        since: u64::from_le_bytes(*since),
        writer: (secret.len() == 32).then(|| Sha256::digest(secret).into()),
    })
}

async fn talk(relay: &Relay, id: &str, mut socket: WebSocket) -> Result<(), axum::Error> {
    let Ok(Some(Ok(Message::Binary(first)))) = timeout(PING, socket.recv()).await else {
        return Ok(());
    };
    let Some(Hello { create, since, writer }) = hello(&first) else {
        return Ok(());
    };
    let joined = block_in_place(|| relay.join(id, writer.filter(|_| create)));
    let project = match joined {
        Ok(Some(p)) => p,
        Ok(None) => return socket.send(Message::Binary(frame(GONE, &[], &[]))).await,
        Err(e) => return refuse(&mut socket, &e).await,
    };
    let me = relay.people.fetch_add(1, Relaxed);
    let (mut news, missed, writes, last) = {
        let p = project.lock().unwrap();
        (p.out.subscribe(), p.log.since(since), writer == Some(p.log.writer), p.log.last)
    };
    let done = async {
        let mut missed = missed.map_err(axum::Error::new)?;
        let greeting = frame(HELLO, &last.to_le_bytes(), &[writes.into()]);
        socket.send(Message::Binary(greeting)).await?;
        while let Some(r) = block_in_place(|| missed.read()).map_err(axum::Error::new)? {
            let f = frame(r.kind, &r.seq.to_le_bytes(), &r.payload);
            socket.send(Message::Binary(f)).await?;
        }
        socket.send(Message::Binary(frame(CAUGHT_UP, &[], &[]))).await?;
        let mut ping = interval(PING);
        let mut heard = Instant::now();
        loop {
            tokio::select! {
                _ = ping.tick() => {
                    if heard.elapsed() > PING * 3 {
                        return Ok(());
                    }
                    socket.send(Message::Ping(Bytes::new())).await?;
                }
                sent = news.recv() => {
                    let Ok((from, f)) = sent else { return Ok(()) };
                    let gone = f[0] == GONE;
                    if from != me || gone {
                        socket.send(Message::Binary(f)).await?;
                    } else if f[0] == UPDATE {
                        socket.send(Message::Binary(frame(SAVED, &f[1..9], &[]))).await?;
                    }
                    if gone {
                        return Ok(());
                    }
                }
                got = socket.recv() => {
                    heard = Instant::now();
                    let f = match got {
                        Some(Ok(Message::Binary(f))) => f,
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                        _ => return Ok(()),
                    };
                    if let Err(e) = block_in_place(|| handle(&project, me, writes, &f)) {
                        return refuse(&mut socket, &e).await;
                    }
                }
            }
        }
    }
    .await;
    drop(news);
    _ = project.lock().unwrap().out.send((me, frame(LEFT, &me.to_le_bytes(), &[])));
    relay.leave(id);
    done
}

async fn refuse(socket: &mut WebSocket, e: &io::Error) -> Result<(), axum::Error> {
    socket.send(Message::Binary(frame(REFUSED, &[], e.to_string().as_bytes()))).await
}

fn handle(project: &Mutex<Project>, me: u32, writes: bool, f: &[u8]) -> io::Result<()> {
    let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
    let (&kind, payload) = f.split_first().ok_or(io::ErrorKind::InvalidData)?;
    let mut p = project.lock().unwrap();
    let out = match kind {
        PRESENCE if payload.len() <= MAX_PRESENCE => frame(PRESENCE, &me.to_le_bytes(), payload),
        UPDATE | SNAPSHOT | GONE if !writes => return Err(denied()),
        UPDATE if p.log.len + payload.len() as u64 > MAX_PROJECT => {
            return Err(io::ErrorKind::StorageFull.into());
        }
        UPDATE => frame(UPDATE, &p.log.append(payload)?.to_le_bytes(), payload),
        SNAPSHOT => {
            let (seq, payload) = payload.split_first_chunk().ok_or(io::ErrorKind::InvalidData)?;
            p.log.compact(u64::from_le_bytes(*seq), payload)?;
            frame(SNAPSHOT, seq, &[])
        }
        GONE => {
            p.log.delete()?;
            frame(GONE, &[], &[])
        }
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    _ = p.out.send((me, out));
    Ok(())
}

async fn live(
    State(relay): State<Arc<Relay>>,
    Path(id): Path<String>,
    up: WebSocketUpgrade,
) -> Response {
    if id.len() != 32 || !id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return StatusCode::NOT_FOUND.into_response();
    }
    up.max_message_size(MAX_MESSAGE).max_frame_size(MAX_MESSAGE).on_upgrade(async move |socket| {
        if let Err(e) = talk(&relay, &id, socket).await {
            eprintln!("a connection ended: {e}");
        }
    })
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(address), Some(dir)) = (args.next(), args.next()) else {
        return Err(io::Error::other("usage: relay <address:port> <directory>"));
    };
    std::fs::create_dir_all(&dir)?;
    let relay =
        Arc::new(Relay { dir: dir.into(), open: Mutex::default(), people: AtomicU32::new(0) });
    let sweeper = relay.clone();
    tokio::spawn(async move {
        let mut day = interval(Duration::from_hours(24));
        loop {
            day.tick().await;
            if let Err(e) = block_in_place(|| sweeper.sweep()) {
                eprintln!("could not delete unused projects: {e}");
            }
        }
    });
    let app = Router::new().route("/live/{id}", get(live)).with_state(relay);
    axum::serve(tokio::net::TcpListener::bind(address).await?, app).await
}
