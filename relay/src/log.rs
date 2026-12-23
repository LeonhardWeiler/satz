use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const UPDATE: u8 = 1;
pub const SNAPSHOT: u8 = 2;
const WRITER: usize = 32;
const HEAD: usize = 13;

pub struct Log {
    path: PathBuf,
    file: File,
    pub writer: [u8; WRITER],
    pub base: u64,
    pub last: u64,
    pub len: u64,
}

pub struct Record {
    pub kind: u8,
    pub seq: u64,
    pub payload: Vec<u8>,
}

pub struct Records {
    file: File,
    at: u64,
    end: u64,
    since: u64,
}

fn head(kind: u8, seq: u64, len: usize) -> io::Result<[u8; HEAD]> {
    let len = u32::try_from(len).map_err(io::Error::other)?;
    let mut h = [kind; HEAD];
    h[1..9].copy_from_slice(&seq.to_le_bytes());
    h[9..].copy_from_slice(&len.to_le_bytes());
    Ok(h)
}

impl Records {
    fn next_head(&mut self) -> io::Result<Option<(u8, u64, u64)>> {
        if self.at + HEAD as u64 > self.end {
            return Ok(None);
        }
        let mut h = [0; HEAD];
        self.file.seek(SeekFrom::Start(self.at))?;
        self.file.read_exact(&mut h)?;
        let seq = u64::from_le_bytes(h[1..9].try_into().unwrap());
        let len = u64::from(u32::from_le_bytes(h[9..].try_into().unwrap()));
        if self.at + HEAD as u64 + len > self.end {
            return Ok(None);
        }
        self.at += HEAD as u64 + len;
        Ok(Some((h[0], seq, len)))
    }

    pub fn read(&mut self) -> io::Result<Option<Record>> {
        while let Some((kind, seq, len)) = self.next_head()? {
            if seq > self.since {
                let mut payload = vec![0; len as usize];
                self.file.read_exact(&mut payload)?;
                return Ok(Some(Record { kind, seq, payload }));
            }
        }
        Ok(None)
    }
}

impl Log {
    pub fn create(path: &Path, writer: [u8; WRITER]) -> io::Result<Log> {
        let mut file = OpenOptions::new().append(true).create_new(true).open(path)?;
        file.write_all(&writer)?;
        file.sync_all()?;
        Ok(Log { path: path.into(), file, writer, base: 0, last: 0, len: WRITER as u64 })
    }

    pub fn open(path: &Path) -> io::Result<Log> {
        let mut file = OpenOptions::new().read(true).append(true).open(path)?;
        file.set_modified(SystemTime::now())?;
        let mut writer = [0; WRITER];
        file.read_exact(&mut writer)?;
        let mut all = Records {
            file: File::open(path)?,
            at: WRITER as u64,
            end: file.metadata()?.len(),
            since: 0,
        };
        let (mut base, mut last) = (0, 0);
        while let Some((kind, seq, _)) = all.next_head()? {
            last = seq;
            if kind == SNAPSHOT {
                base = seq;
            }
        }
        file.set_len(all.at)?;
        Ok(Log { path: path.into(), file, writer, base, last, len: all.at })
    }

    pub fn append(&mut self, payload: &[u8]) -> io::Result<u64> {
        let seq = self.last + 1;
        let head = head(UPDATE, seq, payload.len())?;
        let written = (self.file.write_all(&head))
            .and_then(|()| self.file.write_all(payload))
            .and_then(|()| self.file.sync_data());
        if let Err(e) = written {
            self.file.set_len(self.len)?;
            return Err(e);
        }
        self.last = seq;
        self.len += (HEAD + payload.len()) as u64;
        Ok(seq)
    }

    pub fn since(&self, seq: u64) -> io::Result<Records> {
        Ok(Records {
            file: File::open(&self.path)?,
            at: WRITER as u64,
            end: self.len,
            since: if seq > self.last { 0 } else { seq },
        })
    }

    pub fn compact(&mut self, seq: u64, payload: &[u8]) -> io::Result<()> {
        if seq <= self.base || seq > self.last {
            return Ok(());
        }
        let new = self.path.with_extension("new");
        let mut file = File::create(&new)?;
        file.write_all(&self.writer)?;
        file.write_all(&head(SNAPSHOT, seq, payload.len())?)?;
        file.write_all(payload)?;
        let mut later = self.since(seq)?;
        while let Some(r) = later.read()? {
            file.write_all(&head(r.kind, r.seq, r.payload.len())?)?;
            file.write_all(&r.payload)?;
        }
        file.sync_all()?;
        std::fs::rename(&new, &self.path)?;
        *self = Log::open(&self.path)?;
        Ok(())
    }

    pub fn delete(&self) -> io::Result<()> {
        std::fs::remove_file(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(log: &Log, since: u64) -> Vec<(u8, u64, Vec<u8>)> {
        let mut all = log.since(since).unwrap();
        std::iter::from_fn(|| all.read().unwrap().map(|r| (r.kind, r.seq, r.payload))).collect()
    }

    #[test]
    fn a_log_gives_what_came_after_a_number_across_snapshots_and_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let mut log = Log::create(&path, [7; 32]).unwrap();
        for p in [b"one", b"two", b"six"] {
            log.append(p).unwrap();
        }
        assert_eq!(seen(&log, 2), [(UPDATE, 3, b"six".to_vec())]);
        let mut early = log.since(0).unwrap();
        log.compact(2, b"both").unwrap();
        log.compact(1, b"late").unwrap();
        log.compact(9, b"ahead").unwrap();
        assert_eq!(early.read().unwrap().unwrap().payload, b"one");
        log.append(b"ten").unwrap();
        let after = [(UPDATE, 3, b"six".to_vec()), (UPDATE, 4, b"ten".to_vec())];
        assert_eq!(seen(&log, 2), after);
        let all = [vec![(SNAPSHOT, 2, b"both".to_vec())], after.to_vec()].concat();
        assert_eq!(seen(&log, 1), all);
        assert_eq!(seen(&log, 99), all);
        drop(log);
        let log = Log::open(&path).unwrap();
        assert_eq!((log.writer, log.base, log.last), ([7; 32], 2, 4));
        assert_eq!(seen(&log, 0), all);
    }

    #[test]
    fn a_record_cut_off_by_a_crash_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        let mut log = Log::create(&path, [0; 32]).unwrap();
        log.append(b"kept").unwrap();
        log.append(b"lost").unwrap();
        for cut in [1, 10] {
            let mut log = Log::open(&path).unwrap();
            log.file.set_len(log.len - cut).unwrap();
            log = Log::open(&path).unwrap();
            assert_eq!(seen(&log, 0), [(UPDATE, 1, b"kept".to_vec())]);
            assert_eq!(log.append(b"again").unwrap(), 2);
        }
    }
}
