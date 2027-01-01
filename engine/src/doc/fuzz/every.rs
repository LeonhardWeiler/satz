use super::*;
use std::collections::BTreeMap;

const PLAIN: [&str; 6] = ["undo", "redo", "beginUndoGroup", "endUndoGroup", "restore", "copy"];

fn shape(v: &Json) -> String {
    match v {
        Json::Number(n) => (n.as_f64() == Some(0.0)).to_string(),
        Json::String(s) => s.is_empty().to_string(),
        Json::Array(a) => a.len().min(2).to_string(),
        Json::Object(o) => o.keys().cloned().collect(),
        v => v.to_string(),
    }
}

fn shapes(v: &Json, out: &mut HashMap<String, String>) {
    match v {
        Json::Object(o) => {
            if let Some(id) = o.get("id").and_then(Json::as_str) {
                let all = o.iter().filter(|(k, _)| !matches!(&***k, "x" | "y"));
                let all = all.map(|(k, v)| {
                    if matches!(&**k, "kind" | "cell") {
                        v.to_string()
                    } else {
                        k.clone() + &shape(v)
                    }
                });
                out.insert(id.into(), all.collect());
            }
            o.values().for_each(|v| shapes(v, out));
        }
        Json::Array(a) => a.iter().for_each(|v| shapes(v, out)),
        _ => {}
    }
}

struct Every<'a> {
    types: &'a HashMap<String, Ty>,
    pools: HashMap<String, Vec<String>>,
    more: Vec<Case>,
}

type Case = (String, Json);

impl<'a> Every<'a> {
    fn new(types: &'a HashMap<String, Ty>, d: &Doc) -> Self {
        let s = d.snapshot();
        let all = serde_json::to_value(&*s).unwrap();
        let mut f = Fuzz { seed: 1, pools: HashMap::new() };
        f.collect(&all, "");
        let mut shape = HashMap::new();
        shapes(&all, &mut shape);
        for pool in f.pools.values_mut() {
            let mut seen = HashSet::new();
            pool.retain(|id| seen.insert(&shape[id]));
        }
        let mut images: Vec<_> = s.images.keys().cloned().collect();
        images.sort();
        f.pools.insert("images".into(), images);
        let restore = |v: &history::Version| json!({ "type": "restore", "peer": v.peer, "counter": v.counter });
        let mut more: Vec<Case> =
            d.versions().iter().map(|v| ("restore".into(), restore(v))).collect();
        for id in &f.pools["children"] {
            let at = d.bounds(d.node(id).unwrap());
            for (k, key) in ["x", "y", "w", "h"].iter().enumerate() {
                for by in [0.0, 7.0, -3.0] {
                    let mut to = at;
                    to[k] += by;
                    let [x, y, w, h] = to;
                    let v = json!({ "type": "setFrame", "id": id, "x": x, "y": y, "w": w, "h": h });
                    more.push((format!("setFrame.{key} alone"), v));
                }
            }
        }
        Self { types, pools: f.pools, more }
    }

    fn ids(&self, lists: &[&str]) -> Vec<Json> {
        let mut seen = HashSet::new();
        let all = lists.iter().filter_map(|l| self.pools.get(*l)).flatten();
        all.filter(|id| seen.insert(*id)).map(|id| json!(id)).collect()
    }

    fn numbers(key: &str) -> Vec<Json> {
        match key {
            "cmyk" | "tint" | "alpha" | "opacity" | "sweep" | "inner" | "ratio" | "stops"
            | "adjust" | "transform" => vec![json!(0.5), json!(0), json!(1)],
            "at" | "range" | "index" => vec![json!(1), json!(0), json!(3), json!(30), json!(1000)],
            _ => [12.0, -50.0, 0.0, 0.1, 1.0, 5.5, 300.0, 1e6]
                .map(|v: f64| if v.fract() == 0.0 { json!(v as i64) } else { json!(v) })
                .into(),
        }
    }

    fn lists(&self, ty: &Ty, cmd: &str, key: &str) -> Vec<Json> {
        let all = self.values(ty, cmd, key);
        let n = match key {
            "transform" => 6,
            "cmyk" | "corners" | "strokeSides" => 4,
            _ => 0,
        };
        if n > 0 {
            return all.iter().map(|v| json!(vec![v; n])).collect();
        }
        if let (Ty::Name(t), Strings::Ids(lists)) = (ty, strings(cmd, key))
            && t == "string"
        {
            let few = self.ids(lists);
            let two = few
                .iter()
                .flat_map(|a| few.iter().filter(move |b| a != *b).map(move |b| json!([a, b])));
            return all
                .iter()
                .map(|v| json!([v]))
                .chain(two)
                .chain([json!(few), json!([])])
                .collect();
        }
        if matches!(key, "columns" | "rows") {
            return (1..5).flat_map(|n| all.iter().map(move |v| json!(vec![v; n]))).collect();
        }
        let two = all.iter().skip(1).take(1).map(|b| json!([all[0], b]));
        all.iter().map(|v| json!([v])).chain(two).chain([json!([])]).collect()
    }

    fn values(&self, ty: &Ty, cmd: &str, key: &str) -> Vec<Json> {
        match ty {
            Ty::Is(v) => vec![v.clone()],
            Ty::Name(n) => match n.as_str() {
                "string" => match strings(cmd, key) {
                    Strings::Of(all) => all.into_iter().map(|s| json!(s)).collect(),
                    Strings::Ids(lists) => {
                        let mut all = self.ids(&[lists, &["any"]].concat());
                        all.push(json!("?"));
                        all
                    }
                },
                "number" => Self::numbers(key),
                "boolean" => vec![json!(true), json!(false)],
                "Typeface" => {
                    let Ty::Object(fields) = &self.types[n] else {
                        panic!("Typeface is not an object")
                    };
                    let none = self.fields(fields, cmd, false).swap_remove(0).1;
                    vec![json!(text::typeface(MONO).unwrap()), none]
                }
                n => self.values(&self.types[n], cmd, key),
            },
            Ty::Object(fields) => {
                self.fields(fields, cmd, false).into_iter().map(|c| c.1).collect()
            }
            Ty::Map(t) => {
                let keys = match strings(cmd, key) {
                    Strings::Of(all) => all.into_iter().map(|s| json!(s)).collect(),
                    Strings::Ids(lists) => self.ids(lists),
                };
                let all = self.values(t, cmd, key);
                let pairs = keys
                    .iter()
                    .flat_map(|k| all.iter().map(move |v| json!({ k.as_str().unwrap(): v })));
                pairs.chain([json!({})]).collect()
            }
            Ty::Array(_) if key == "path" => {
                let [m, l] = [json!(MOVE as i64), json!(LINE as i64)];
                let to = |x, y| [l.clone(), json!(x), json!(y)];
                let of = |rest: &[[Json; 3]]| {
                    json!([&[m.clone(), json!(0), json!(0)][..], &rest.concat()].concat())
                };
                vec![
                    of(&[to(30, 0), to(30, 40)]),
                    of(&[to(30, 0)]),
                    of(&[to(0, 0)]),
                    of(&[]),
                    json!([]),
                ]
            }
            Ty::Array(t) => self.lists(t, cmd, key),
            Ty::Tuple(all) => {
                let mut out = vec![Vec::new()];
                for t in all {
                    let next = self.values(t, cmd, key);
                    out = out
                        .iter()
                        .flat_map(|a: &Vec<Json>| {
                            next.iter().map(move |v| [&a[..], std::slice::from_ref(v)].concat())
                        })
                        .collect();
                }
                if key == "range" {
                    out.retain(|r| r[0].as_i64() <= r[1].as_i64());
                }
                out.into_iter().map(Json::Array).collect()
            }
            Ty::Either(all) => {
                let mut out: Vec<_> = all.iter().flat_map(|t| self.values(t, cmd, key)).collect();
                out.sort_by_key(Json::is_null);
                out.dedup();
                out
            }
            Ty::Both(all) => {
                let parts: Vec<_> = all.iter().map(|t| self.values(t, cmd, key)).collect();
                let all = |k: usize| parts[k].iter().map(move |v| (k, v));
                (0..parts.len())
                    .flat_map(all)
                    .map(|(k, v)| {
                        let mut out = serde_json::Map::new();
                        for (i, p) in parts.iter().enumerate() {
                            let p = if i == k { v } else { &p[0] };
                            out.extend(p.as_object().unwrap().clone());
                        }
                        Json::Object(out)
                    })
                    .collect()
            }
        }
    }

    fn fields(&self, fields: &[(String, bool, Ty)], cmd: &str, top: bool) -> Vec<Case> {
        let all: Vec<_> = fields.iter().map(|(name, _, ty)| self.values(ty, cmd, name)).collect();
        let mut plain = vec![serde_json::Map::new()];
        for ((name, optional, _), all) in fields.iter().zip(&all) {
            let target = top && matches!(strings(cmd, name), Strings::Ids(_));
            if *optional {
                continue;
            }
            let all = if target { &all[..] } else { &all[..1] };
            plain = plain
                .iter()
                .flat_map(|p| {
                    all.iter().map(move |v| {
                        let mut p = p.clone();
                        p.insert(name.clone(), v.clone());
                        p
                    })
                })
                .collect();
        }
        let mut out = Vec::new();
        for p in plain {
            out.push((String::new(), Json::Object(p.clone())));
            for ((name, optional, _), all) in fields.iter().zip(&all) {
                let target = top && matches!(strings(cmd, name), Strings::Ids(_));
                for v in all.iter().skip(usize::from(!optional)).filter(|_| *optional || !target) {
                    let mut p = p.clone();
                    p.insert(name.clone(), v.clone());
                    out.push((name.clone(), Json::Object(p)));
                }
            }
        }
        out
    }

    fn cases(&self) -> Vec<Case> {
        let Ty::Either(commands) = &self.types["Command"] else { panic!("Command is not a union") };
        let mut out = Vec::new();
        for ty in commands {
            match ty {
                Ty::Object(fields) => {
                    let Ty::Is(name) = &fields[0].2 else { panic!("a command without a type") };
                    let name = name.as_str().unwrap();
                    if !PLAIN.contains(&name) {
                        let all = self.fields(fields, name, true);
                        out.extend(all.into_iter().map(|(f, v)| (format!("{name}.{f}"), v)));
                    }
                }
                ty => out.extend(self.values(ty, "", "").into_iter().map(|v| {
                    let of = v.as_object().unwrap().keys().find(|k| *k != "type");
                    (format!("{}.{}", v["type"], of.map_or("", |k| k)), v)
                })),
            }
        }
        out.extend(self.more.iter().cloned());
        let mut seen = HashSet::new();
        out.retain(|c| seen.insert(c.1.to_string()));
        out
    }
}

fn command(v: &Json) -> Command {
    serde_json::from_value(v.clone()).unwrap_or_else(|_| {
        let mut v = v.clone();
        natural(&mut v);
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
    })
}

fn same(a: &Json, d: &Doc, what: &str) {
    if let Some(at) = apart(a, &shown(d), "") {
        panic!("{what}: {at}");
    }
}

fn changes(d: &mut Doc, v: &Json) -> bool {
    let was = d.undo.undo_count();
    let done = d.apply(command(v)).is_ok();
    assert_eq!(d.doc.get_pending_txn_len(), 0, "a write is left open");
    let step = d.undo.undo_count() > was;
    assert!(done || !step, "refused after a write");
    step
}

fn one(d: &mut Doc, was: &Json, v: &Json) -> bool {
    let at = d.doc.state_frontiers();
    let before = d.doc.oplog_vv();
    let held = held(d);
    if !changes(d, v) {
        if d.doc.state_frontiers() != at {
            same(was, d, "changed without an undo step");
        }
        return false;
    }
    let now = shown(d);
    assert!(
        apart(was, &now, "").is_some() || apart(&held, &self::held(d), "").is_some(),
        "an undo step without a change: {}",
        written(d, &before)
    );
    same(&now, &Doc::load(&d.save()).unwrap(), "opened again");
    d.apply(Command::Undo).unwrap();
    same(was, d, "undone");
    d.apply(Command::Redo).unwrap();
    same(&now, d, "done again");
    d.apply(Command::Undo).unwrap();
    same(was, d, "undone twice");
    true
}

fn written(d: &Doc, since: &VersionVector) -> String {
    let all =
        serde_json::to_value(d.doc.export_json_updates(since, &d.doc.oplog_vv()).unwrap()).unwrap();
    let ops = all["changes"].as_array().unwrap().iter().flat_map(|c| c["ops"].as_array().unwrap());
    ops.map(|o| o["content"].to_string() + " ").collect()
}

fn held(d: &Doc) -> Json {
    fn bare(v: &mut Json) {
        match v {
            Json::Object(o) => {
                o.remove("fractional_index");
                o.values_mut().for_each(bare);
                o.retain(|k, v| k == "axes" || !matches!(v, Json::Object(o) if o.is_empty()));
            }
            Json::Array(a) => a.iter_mut().for_each(bare),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(d.doc.get_deep_value()).unwrap();
    bare(&mut v);
    v
}

fn told(e: &(dyn std::any::Any + Send)) -> String {
    let text = e.downcast_ref::<String>().map(|s| &**s).or(e.downcast_ref::<&str>().copied());
    text.unwrap_or("?").chars().take(400).collect()
}

#[derive(Clone, Copy)]
struct Row<'a> {
    first: Option<&'a Case>,
    grouped: bool,
    cases: &'a [Case],
}

fn open(bytes: &[u8]) -> Doc {
    let mut d = Doc::load(bytes).unwrap();
    let ids = page(&d).children.iter().map(|n| n.id.clone()).collect();
    d.apply(Command::Copy { ids }).unwrap();
    d
}

fn grouped(d: &mut Doc, was: &Json, both: [&Json; 2]) -> bool {
    let before = d.undo.undo_count();
    d.apply(Command::BeginUndoGroup).unwrap();
    for v in both {
        let _ = d.apply(command(v));
    }
    d.apply(Command::EndUndoGroup).unwrap();
    let steps = d.undo.undo_count() - before;
    assert!(steps < 2, "{steps} undo steps in a group");
    if steps == 0 {
        same(was, d, "changed without an undo step");
        return false;
    }
    let now = shown(d);
    d.apply(Command::Undo).unwrap();
    same(was, d, "group undone");
    d.apply(Command::Redo).unwrap();
    same(&now, d, "group done again");
    d.apply(Command::Undo).unwrap();
    same(was, d, "group undone twice");
    true
}

fn all(rows: &[Row], bytes: &[u8]) {
    let next = Mutex::new(rows.iter());
    let faults = Mutex::new(BTreeMap::<String, (usize, String)>::new());
    let done = Mutex::new(0);
    let row = |row: &Row| {
        let start = || {
            let mut d = open(bytes);
            if let Some(first) = row.first.filter(|_| !row.grouped) {
                let _ = d.apply(command(&first.1));
            }
            let was = shown(&d);
            (d, was)
        };
        let mut open = None;
        for case in row.cases {
            let run = std::panic::AssertUnwindSafe(|| {
                let (d, was) = open.get_or_insert_with(start);
                match row.first.filter(|_| row.grouped) {
                    Some(first) => grouped(d, was, [&first.1, &case.1]),
                    None => one(d, was, &case.1),
                }
            });
            match std::panic::catch_unwind(run) {
                Ok(changed) => *done.lock().unwrap() += usize::from(changed),
                Err(e) => {
                    open = None;
                    let both = || row.first.into_iter().chain([case]);
                    let label = both().map(|c| &*c.0).collect::<Vec<_>>().join(" + ");
                    let text = both().map(|c| c.1.to_string() + "\n  ").collect::<String>();
                    let mut faults = faults.lock().unwrap();
                    if !faults.contains_key(&label) {
                        println!("{label}: {text}{}", told(&*e));
                    }
                    let fault = || (0, text + &told(&*e));
                    faults.entry(label).or_insert_with(fault).0 += 1;
                }
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            s.spawn(|| {
                while let Some(r) = { next.lock().unwrap().next() } {
                    row(r);
                }
            });
        }
    });
    let faults = faults.into_inner().unwrap();
    let tried: usize = rows.iter().map(|r| r.cases.len()).sum();
    println!("{tried} tried, {} changed the document", done.into_inner().unwrap());
    for (label, (n, text)) in &faults {
        println!("{n} × {label}: {text}");
    }
    assert!(faults.is_empty(), "{} kinds of step fail", faults.len());
}

fn part<T>(all: &mut Vec<T>) {
    if let Ok(part) = std::env::var("PART") {
        let (i, n) = part.split_once('/').unwrap();
        let [i, n] = [i, n].map(|v| v.parse::<usize>().unwrap());
        let mut k = 0..;
        all.retain(|_| k.next().unwrap() % n == i % n);
    }
}

fn alphabet(cases: Vec<Case>, bytes: &[u8]) -> Vec<Case> {
    let d = open(bytes);
    let kind = |v: &Json| {
        let id = v.get("id").or_else(|| v.get("ids")?.get(0))?.as_str()?;
        d.node(id).ok().and_then(|n| d.kind(n)).map(super::super::NodeKind::as_str)
    };
    let mut groups = BTreeMap::<_, Vec<Case>>::new();
    for c in cases {
        groups.entry((c.0.clone(), kind(&c.1))).or_default().push(c);
    }
    let found = |all: Vec<Case>| {
        let mut d = open(bytes);
        all.into_iter().take(40).find(|c| {
            let step = changes(&mut d, &c.1);
            if step {
                d.apply(Command::Undo).unwrap();
            }
            step
        })
    };
    groups.into_values().filter_map(found).collect()
}

fn world() -> Doc {
    let mut d = start();
    let p = page(&d).id.clone();
    let mut at = 0.0;
    let mut make = |d: &mut Doc, kind| {
        at += 30.0;
        create(d, &p, kind, [at, 450.0, 20.0, 15.0])
    };
    let mut two = |d: &mut Doc| [NewKind::Rect, NewKind::Ellipse].map(|k| make(d, k)).to_vec();
    for make in [
        |ids| Command::Group { ids, frame: false },
        |ids| Command::Group { ids, frame: true },
        |ids| Command::AutoLayout { ids },
        |ids| Command::Mask { ids },
        |ids| Command::Boolean { ids, op: boolean::BooleanOp::Subtract },
    ] {
        let ids = two(&mut d);
        d.apply(make(ids)).unwrap();
    }
    for kind in [NewKind::Polygon, NewKind::Star, NewKind::Line, NewKind::Path, NewKind::Frame] {
        make(&mut d, kind);
    }
    let text = fixed_text(&mut d, &p, [200.0, 100.0, 60.0, 40.0]);
    set_text(&mut d, &text, "one two three");
    let id = make(&mut d, NewKind::Rect);
    d.apply(Command::Anchor { id, text, at: 4 }).unwrap();
    Doc::load(&d.save()).unwrap()
}

fn documents() -> Vec<Vec<u8>> {
    let only = std::env::var("DOC").ok();
    [
        ("world", world as fn() -> Doc),
        ("poster", crate::examples::poster),
        ("booklet", crate::examples::booklet),
    ]
    .into_iter()
    .filter(|(name, _)| only.as_deref().is_none_or(|only| only == *name))
    .map(|(_, make)| make().save())
    .collect()
}

#[test]
#[ignore = "runs for hours, by ./check every"]
fn every_command() {
    let types = types();
    for bytes in documents() {
        let mut cases = Every::new(&types, &Doc::load(&bytes).unwrap()).cases();
        if let Ok(only) = std::env::var("ONLY") {
            cases.retain(|c| only.split(' ').any(|o| c.0.starts_with(o)));
        }
        part(&mut cases);
        let rows = cases.chunks(32).map(|cases| Row { first: None, grouped: false, cases });
        all(&rows.collect::<Vec<_>>(), &bytes);
    }
}

#[test]
#[ignore = "runs for hours, by ./check every"]
fn every_pair() {
    let types = types();
    let bytes = &documents()[0];
    let cases = alphabet(Every::new(&types, &Doc::load(bytes).unwrap()).cases(), bytes);
    let mut rows = Vec::new();
    for first in &cases {
        for cases in cases.chunks(32) {
            rows.extend([false, true].map(|grouped| Row { first: Some(first), grouped, cases }));
        }
    }
    part(&mut rows);
    all(&rows, bytes);
}
