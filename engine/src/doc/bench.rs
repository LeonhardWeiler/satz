use super::tests::*;
use super::*;
use crate::examples::heavy;
use std::time::{Duration, Instant};

fn median(runs: usize, mut f: impl FnMut()) -> Duration {
    let mut t: Vec<Duration> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed()
        })
        .collect();
    t.sort();
    t[runs / 2]
}

fn heavy_page(n: usize) -> (Doc, String, String, String) {
    let d = heavy(n);
    let s = d.snapshot();
    let p = &s.pages[n / 2];
    let (shape, frame) = (p.children[0].id.clone(), p.children.last().unwrap().id.clone());
    let id = p.id.clone();
    drop(s);
    (d, id, shape, frame)
}

#[test]
#[ignore = "benchmark, run on demand"]
fn bench() {
    AUDIT.set(false);
    println!("pages  set_frame  keystroke  json   render  hit    save   (median, ms)");
    for n in [1, 8, 32] {
        let (mut d, page, shape, frame) = heavy_page(n);
        let mut x = 0.0;
        let set_frame = median(21, || {
            x = 10.0 - x;
            let cmd =
                Command::SetFrame { id: shape.clone(), x, y: 0.0, w: 40.0, h: 40.0, crop: false };
            d.apply(cmd).unwrap();
        });
        let at = flow(&d, &frame).1 + 10;
        let keystroke = median(21, || {
            edit(&mut d, &frame, [at, at], "X").unwrap();
        });
        let json = median(21, || {
            serde_json::to_string(&*d.snapshot()).unwrap();
        });
        let render = median(21, || {
            d.render(&page);
        });
        let hit = median(21, || {
            d.hit(&page, 60.0, 100.0, 1.0);
        });
        let save = median(5, || {
            d.save();
        });
        let [a, b, c, e, f, g] =
            [set_frame, keystroke, json, render, hit, save].map(|t| t.as_secs_f64() * 1e3);
        println!("{n:<6} {a:<10.2} {b:<10.2} {c:<6.2} {e:<7.2} {f:<6.2} {g:.2}");
    }
    let (mut d, page, _, _) = heavy_page(1);
    let pdf = median(3, || {
        pdf(&d);
    });
    println!("pdf of 1 page {:.0} ms", pdf.as_secs_f64() * 1e3);
    cmyk(&mut d);
    for ppi in [36.0, 72.0] {
        let inks = median(5, || {
            d.inks(&page, ppi).unwrap();
        });
        let i = d.inks(&page, ppi).unwrap();
        let image = median(5, || {
            i.image(0b0101, 300.0, true, true);
        });
        let [a, b] = [inks, image].map(|t| t.as_secs_f64() * 1e3);
        println!("inks at {ppi} ppi {a:.1} ms, image {b:.1} ms");
    }
    let (mut d, _) = empty();
    let t = text(&mut d, &"ab".repeat(1500));
    for i in 0..1500 {
        format(&mut d, &t, Some([2 * i, 2 * i + 1]), sized(10.0 + i as f64 % 7.0)).unwrap();
    }
    let at = 1500;
    let keystroke = median(21, || {
        edit(&mut d, &t, [at, at], "X").unwrap();
    });
    println!("keystroke in 1500 runs {:.2} ms", keystroke.as_secs_f64() * 1e3);
}

#[test]
#[ignore = "profile run, on demand"]
fn prof() {
    AUDIT.set(false);
    let n = std::env::var("PAGES").map_or(32, |p| p.parse().unwrap());
    let (mut d, page, shape, frame) = heavy_page(n);
    let at = flow(&d, &frame).1 + 10;
    let saved = d.save();
    let printed = pdf(&Doc::sample());
    let phase = std::env::var("PHASE").unwrap_or_default();
    let start = Instant::now();
    let mut runs = 0;
    while start.elapsed() < Duration::from_secs(5) {
        match phase.as_str() {
            "keystroke" => {
                edit(&mut d, &frame, [at, at], "X").unwrap();
            }
            "json" => {
                serde_json::to_string(&*d.snapshot()).unwrap();
            }
            "render" => {
                d.render(&page);
            }
            "save" => {
                d.save();
            }
            "load" => {
                Doc::load(&saved).unwrap();
            }
            "open" => {
                Doc::open(&saved, &[]).unwrap();
            }
            "pdf" => {
                pdf(&d);
            }
            "import" => {
                crate::import::import(&printed, "a.pdf").unwrap();
            }
            "sample" => {
                Doc::sample();
            }
            _ => {
                let cmd = Command::SetFrame {
                    id: shape.clone(),
                    x: f64::from(runs % 2) * 10.0,
                    y: 0.0,
                    w: 40.0,
                    h: 40.0,
                    crop: false,
                };
                d.apply(cmd).unwrap();
            }
        }
        runs += 1;
    }
    println!("{:.2} ms each", start.elapsed().as_secs_f64() * 1e3 / f64::from(runs));
}

#[test]
fn fuzz() {
    use serde_json::{Value, json};
    const COMMANDS: &[(&str, &[&str])] = &[
        ("create", &["parent", "kind", "x", "y", "w", "h"]),
        ("setFrame", &["id", "x", "y", "w", "h", "crop"]),
        ("setText", &["id", "text"]),
        ("editText", &["id", "range", "text"]),
        ("format", &["id", "range", "size"]),
        ("scaleText", &["id", "by"]),
        ("addTextStyle", &["name", "size"]),
        ("deleteTextStyle", &["id"]),
        ("set", &["id", "prop"]),
        ("setPath", &["id", "path"]),
        ("fitImage", &["id", "fit"]),
        ("flip", &["id", "vertical"]),
        ("flatten", &["id"]),
        ("boolean", &["ids", "op"]),
        ("fillArea", &["id", "x", "y"]),
        ("delete", &["ids"]),
        ("group", &["ids", "frame"]),
        ("ungroup", &["ids"]),
        ("mask", &["ids"]),
        ("autoLayout", &["ids"]),
        ("move", &["ids", "parent", "index"]),
        ("order", &["ids", "to"]),
        ("duplicate", &["ids"]),
        ("copy", &["ids"]),
        ("paste", &["above", "page"]),
        ("addPage", &["after"]),
        ("duplicatePage", &["id"]),
        ("setPage", &["id", "width", "height", "bleed", "scale"]),
        ("deletePage", &["id"]),
        ("movePages", &["ids", "index"]),
        ("addMaster", &["like", "layers"]),
        ("deleteMaster", &["id"]),
        ("useMaster", &["page", "master"]),
        ("override", &["page", "id"]),
        ("resetToMaster", &["ids"]),
        ("thread", &["from", "to"]),
        ("unthread", &["id"]),
        ("addSwatch", &["name", "color", "spot"]),
        ("deleteSwatch", &["id"]),
        ("addCollection", &["name"]),
        ("addMode", &["collection", "name"]),
        ("addVariable", &["collection", "name", "value"]),
        ("bind", &["id", "prop", "variable"]),
        ("undo", &[]),
        ("redo", &[]),
    ];
    const NUMBERS: &[f64] = &[-50.0, 0.0, 0.5, 1.0, 10.0, 100.0, 1e6];
    fn collect(v: &Value, ids: &mut Vec<String>) {
        match v {
            Value::Object(o) => o.iter().for_each(|(k, v)| match v {
                Value::String(s) if k == "id" => ids.push(s.clone()),
                _ => collect(v, ids),
            }),
            Value::Array(a) => a.iter().for_each(|v| collect(v, ids)),
            _ => {}
        }
    }
    let env = |k, d| std::env::var(k).map_or(d, |v| v.parse().unwrap());
    let mut seed: u64 = env("SEED", 1);
    let mut rand = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut d = heavy(2);
    let steps = env("STEPS", 40);
    for step in 0..steps {
        let mut ids = Vec::new();
        collect(&serde_json::to_value(&*d.snapshot()).unwrap(), &mut ids);
        let (kind, fields) = COMMANDS[rand(COMMANDS.len())];
        let mut cmd = json!({ "type": kind });
        for &f in fields {
            let id = |r: usize| json!(ids[r % ids.len()]);
            let n = NUMBERS[rand(NUMBERS.len())];
            cmd[f] = match f {
                "ids" | "above" => {
                    json!((0..=rand(3)).map(|_| id(rand(1 << 30))).collect::<Vec<_>>())
                }
                "kind" => {
                    json!(["rect", "ellipse", "star", "line", "path", "text", "frame"][rand(7)])
                }
                "x" | "y" | "w" | "h" | "by" | "width" | "height" | "bleed" | "size" => json!(n),
                "index" => json!(rand(4)),
                "range" => json!([rand(8), 8 + rand(40)]),
                "text" | "name" => json!(["", "a", "Hallo Welt\n", "\u{fb01} x\u{200b}y"][rand(4)]),
                "path" => json!((0..rand(13)).map(|_| n as f32).collect::<Vec<_>>()),
                "crop" | "vertical" | "frame" | "layers" | "spot" | "scale" => json!(rand(2) == 1),
                "fit" => json!(["cover", "contain", "frame"][rand(3)]),
                "op" => json!(["union", "subtract", "intersect", "exclude"][rand(4)]),
                "to" if kind == "order" => json!(["forward", "backward", "front", "back"][rand(4)]),
                "prop" if kind == "bind" => json!(["opacity", "fills", "gap"][rand(3)]),
                "prop" => {
                    let k =
                        ["opacity", "rotation", "radius", "hidden", "gap", "paddingTop"][rand(6)];
                    cmd[k] = if k == "hidden" { json!(rand(2) == 1) } else { json!(n) };
                    continue;
                }
                "color" => json!(rand(0x1000000)),
                "value" => json!({ "number": n }),
                _ if rand(5) == 0 => Value::Null,
                _ => id(rand(1 << 30)),
            };
        }
        let Ok(cmd) = serde_json::from_value::<Command>(cmd.clone()) else {
            continue;
        };
        if std::env::var("VERBOSE").is_ok() {
            println!("{step} {cmd:?}");
        }
        let _ = d.apply(cmd);
        let s = d.snapshot();
        for p in &s.pages {
            d.render(&p.id);
            d.png(&p.id, 9.0);
            d.inks(&p.id, 9.0);
        }
        drop(s);
        pdf(&d);
        if step % 10 == 9 {
            d = Doc::load(&d.save()).unwrap();
        }
    }
}

#[test]
#[ignore = "benchmark, run on demand"]
fn bench_import() {
    AUDIT.set(false);
    for n in [25usize, 100, 400] {
        let (mut d, p) = empty();
        for i in 0..n {
            let at = [(i % 20) as f64 * 20.0, (i / 20) as f64 * 20.0, 10.0, 10.0];
            create(&mut d, &p, NewKind::Rect, at);
        }
        let printed = pdf(&d);
        let start = Instant::now();
        crate::import::import(&printed, "a.pdf").unwrap();
        println!(
            "import of a pdf page with {n} shapes {:.0} ms",
            start.elapsed().as_secs_f64() * 1e3
        );
    }
}

#[test]
#[ignore = "benchmark, run on demand"]
fn bench_start() {
    let cold = |f: fn()| {
        let start = Instant::now();
        std::thread::spawn(f).join().unwrap();
        start.elapsed().as_secs_f64() * 1e3
    };
    let cms = cold(|| _ = crate::color::to_cmyk([0.5; 3]));
    let blank = cold(|| drop(Doc::default()));
    let sample = cold(|| drop(Doc::sample()));
    println!(
        "on a new thread: colour transforms {cms:.1} ms, blank document {blank:.1} ms, sample {sample:.1} ms"
    );
}
