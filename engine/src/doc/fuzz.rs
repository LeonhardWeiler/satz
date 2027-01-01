use super::tests::*;
use super::*;
use regex::Regex;
use serde_json::{Value as Json, json};
use std::iter::Peekable;

mod every;

enum Ty {
    Is(Json),
    Name(String),
    Object(Vec<(String, bool, Ty)>),
    Map(Box<Ty>),
    Array(Box<Ty>),
    Tuple(Vec<Ty>),
    Either(Vec<Ty>),
    Both(Vec<Ty>),
}

struct Parser<'a>(Peekable<std::vec::IntoIter<&'a str>>);

impl Parser<'_> {
    fn take(&mut self, t: &str) -> bool {
        self.0.next_if(|n| *n == t).is_some()
    }

    fn expect(&mut self, t: &str) {
        let got = self.0.next();
        assert_eq!(got, Some(t));
    }

    fn list(&mut self, by: &str, one: impl Fn(&mut Self) -> Ty) -> Vec<Ty> {
        let mut all = vec![one(self)];
        while self.take(by) {
            all.push(one(self));
        }
        all
    }

    fn ty(&mut self) -> Ty {
        let one = |mut all: Vec<Ty>, many: fn(Vec<Ty>) -> Ty| {
            if all.len() == 1 { all.remove(0) } else { many(all) }
        };
        one(self.list("|", |p| one(p.list("&", Self::one), Ty::Both)), Ty::Either)
    }

    fn one(&mut self) -> Ty {
        match self.0.next().unwrap() {
            "(" => {
                let t = self.ty();
                self.expect(")");
                t
            }
            "[" => {
                let t = self.list(",", Self::ty);
                self.expect("]");
                Ty::Tuple(t)
            }
            "{" if self.take("[") => {
                while self.0.next() != Some(":") {}
                let t = self.ty();
                self.expect("}");
                Ty::Map(t.into())
            }
            "{" => {
                let mut fields = Vec::new();
                while !self.take("}") {
                    let name = self.0.next().unwrap().trim_matches('"').to_string();
                    let optional = self.take("?");
                    self.expect(":");
                    fields.push((name, optional, self.ty()));
                    self.take(",");
                }
                Ty::Object(fields)
            }
            "Array" => {
                self.expect("<");
                let t = self.ty();
                self.expect(">");
                Ty::Array(t.into())
            }
            "null" => Ty::Is(Json::Null),
            t if t.starts_with('"') => Ty::Is(t.trim_matches('"').into()),
            t => Ty::Name(t.into()),
        }
    }
}

fn types() -> HashMap<String, Ty> {
    let token = Regex::new(r#""[^"]*"|\w+|\S"#).unwrap();
    include_str!("../../../web/src/types.ts")
        .lines()
        .filter_map(|l| l.strip_prefix("export type ")?.strip_suffix(';')?.split_once(" = "))
        .filter(|(_, t)| !t.contains("Record<"))
        .map(|(name, t)| {
            let tokens = |t| token.find_iter(t).map(|m| m.as_str()).collect::<Vec<_>>();
            let mut p = Parser(tokens(t).into_iter().peekable());
            (name.to_string(), p.ty())
        })
        .collect()
}

const NUMBERS: [f64; 14] =
    [-1e6, -50.0, -1.0, 0.0, 0.1, 0.5, 1.0, 2.0, 3.0, 5.5, 12.0, 60.0, 300.0, 1e6];
const TEXTS: [&str; 12] = [
    "",
    "",
    "a",
    "ä",
    "ö",
    "Hallo Welt\n",
    "Größe über Übergröße",
    "\u{fb01} x\u{200b}y",
    "\n",
    "1.\t2\t3",
    "\u{1f600}\u{1f601}",
    "Ein längerer Absatz, der in seinem Rahmen mehrere Zeilen füllt und umbricht. ",
];

enum Strings {
    Of(Vec<&'static str>),
    Ids(&'static [&'static str]),
}

fn strings(cmd: &str, key: &str) -> Strings {
    let of = |all: &[&'static str]| Strings::Of(all.to_vec());
    Strings::Ids(match key {
        "prop" => {
            return Strings::Of(BINDABLE.iter().map(|b| b.0).chain(STYLED).collect());
        }
        "features" | "add" | "drop" => return of(&["liga", "smcp", "ss01", "frac", "?"]),
        "axes" | "tag" => return of(&["wght", "opsz", "x"]),
        "pattern" => return of(&["\\d+", "a*", "ä|ö", "^.", "("]),
        "image" | "images" => &["images"],
        "to" if cmd == "relink" => &["images"],
        "mode" => &["modes"],
        "variable" | "condition" => &["variables"],
        "swatch" => &["swatches"],
        "collection" => &["collections"],
        "textStyle" | "style" | "styles" => &["textStyles"],
        "master" => &["masters"],
        "page" | "pages" | "after" | "like" => &["pages"],
        "from" | "to" | "into" | "ranges" => &["text"],
        "text" if cmd == "anchor" => &["text"],
        "parent" => &["pages", "masters", "children"],
        "id" | "ids" | "above" => match cmd {
            "setText" | "editText" | "pasteText" | "format" | "toc" | "thread" | "threadBefore"
            | "unthread" | "replaceAll" | "restyle" => &["text"],
            "tableInsert" | "tableDelete" | "mergeCells" | "splitCell" => &["cell"],
            "sizeTable" => &["cell", "table"],
            "fitImage" => &["ppi"],
            "boolean" | "fillArea" => &["shape"],
            "override" => &["master layers"],
            "resetToMaster" => &["overrideOf"],
            "unanchor" => &["anchored"],
            "setPage" | "setSection" | "setGrids" | "setGuides" | "deletePages" | "movePages"
            | "duplicatePage" => &["pages"],
            "setMaster" | "deleteMasters" => &["masters"],
            "setTextStyle" | "deleteTextStyle" => &["textStyles"],
            "setSwatch" | "deleteSwatch" => &["swatches"],
            "setCollection" | "deleteCollection" => &["collections"],
            "setMode" | "deleteMode" => &["modes"],
            "deleteVariable" | "duplicateVariable" | "setVariable" => &["variables"],
            "useMode" => &["pages", "children"],
            _ => &["children", "children", "text"],
        },
        _ => return of(&TEXTS),
    })
}

struct Fuzz {
    seed: u64,
    pools: HashMap<String, Vec<String>>,
}

impl Fuzz {
    fn rand(&mut self, n: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % n as u64) as usize
    }

    fn pick<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.rand(all.len())].clone()
    }

    fn collect(&mut self, v: &Json, list: &str) {
        match v {
            Json::Object(o) => {
                if let Some(id) = o.get("id").and_then(Json::as_str) {
                    let kind = o.get("kind").and_then(Json::as_str);
                    let has = ["cell", "table", "overrideOf", "anchored", "ppi"];
                    let has = has.into_iter().filter(|&k| o.contains_key(k));
                    for l in [list, "any"].into_iter().chain(kind).chain(has) {
                        self.pools.entry(l.into()).or_default().push(id.into());
                    }
                }
                for (k, v) in o {
                    let of_master = list == "masters" && k == "children";
                    self.collect(v, if of_master { "master layers" } else { k });
                }
            }
            Json::Array(a) => a.iter().for_each(|v| self.collect(v, list)),
            _ => {}
        }
    }

    fn string(&mut self, cmd: &str, key: &str) -> String {
        let list = match strings(cmd, key) {
            Strings::Of(all) => return self.pick(&all).into(),
            Strings::Ids(lists) => self.pick(lists),
        };
        let list = if self.rand(20) == 0 { "any" } else { list };
        match self.pools.get(list).filter(|all| !all.is_empty()).cloned() {
            Some(all) => self.pick(&all),
            None => String::new(),
        }
    }

    fn number(&mut self, key: &str) -> Json {
        let v = match key {
            "cmyk" | "tint" | "alpha" | "opacity" | "sweep" | "inner" | "ratio" | "stops"
            | "adjust" | "transform" => self.pick(&[0.0, 0.3, 0.5, 1.0]),
            "at" | "range" => {
                let n = self.pick(&[4, 4, 30]);
                self.rand(n) as f64
            }
            "index" => self.rand(5) as f64,
            _ if self.rand(3) > 0 => self.rand(100) as f64,
            _ => self.pick(&NUMBERS),
        };
        if v.fract() == 0.0 { json!(v as i64) } else { json!(v) }
    }

    fn path(&mut self) -> Json {
        let mut out = vec![json!(MOVE as i64)];
        for i in 0..2 + self.rand(4) {
            if i > 0 {
                out.push(json!(LINE as i64));
            }
            out.extend([self.number("x"), self.number("y")]);
        }
        json!(out)
    }

    fn value(&mut self, types: &HashMap<String, Ty>, ty: &Ty, cmd: &str, key: &str) -> Json {
        match ty {
            Ty::Is(v) => v.clone(),
            Ty::Name(n) => match n.as_str() {
                "string" => json!(self.string(cmd, key)),
                "number" => self.number(key),
                "boolean" => json!(self.rand(2) == 0),
                "Typeface" if self.rand(3) > 0 => {
                    json!(text::typeface(MONO).unwrap())
                }
                n => self.value(types, &types[n], cmd, key),
            },
            Ty::Object(fields) => {
                let optional = fields.iter().filter(|f| f.1).count();
                let tag = fields.iter().find_map(|f| match (&*f.0, &f.2) {
                    ("type", Ty::Is(Json::String(t))) if cmd.is_empty() => Some(&**t),
                    _ => None,
                });
                let cmd = tag.unwrap_or(cmd);
                let mut out = serde_json::Map::new();
                for (name, skip, ty) in fields {
                    if !skip || self.rand(optional) < 2 {
                        out.insert(name.clone(), self.value(types, ty, cmd, name));
                    }
                }
                Json::Object(out)
            }
            Ty::Map(t) => json!({ self.string(cmd, key): self.value(types, t, cmd, key) }),
            Ty::Array(_) if key == "path" => self.path(),
            Ty::Array(t) => {
                let n = match key {
                    "transform" => 6,
                    "cmyk" | "corners" | "strokeSides" => 4,
                    "columns" | "rows" => 3,
                    _ => self.rand(4),
                };
                let mut out: Vec<_> = (0..n).map(|_| self.value(types, t, cmd, key)).collect();
                if key == "ids" {
                    let mut seen = HashSet::new();
                    out.retain(|v| seen.insert(v.to_string()));
                }
                json!(out)
            }
            Ty::Tuple(all) => {
                let mut out: Vec<_> = all.iter().map(|t| self.value(types, t, cmd, key)).collect();
                if key == "range" {
                    out.sort_by_key(Json::as_i64);
                }
                json!(out)
            }
            Ty::Either(all) => {
                let t = &all[self.rand(all.len())];
                self.value(types, t, cmd, key)
            }
            Ty::Both(all) => {
                let mut out = self.value(types, &all[0], cmd, key);
                for t in &all[1..] {
                    let more = self.value(types, t, cmd, key);
                    out.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
                }
                out
            }
        }
    }
}

fn natural(v: &mut Json) {
    match v {
        Json::Number(n) => *n = ((n.as_f64().unwrap().abs() as u64) % 100).into(),
        Json::Array(a) => a.iter_mut().for_each(natural),
        Json::Object(o) => o.values_mut().for_each(natural),
        _ => {}
    }
}

fn start() -> Doc {
    let (mut d, p, _, a, _) = two_pages();
    let master = add_master(&mut d);
    let number = create(&mut d, &master, NewKind::Text, [0.0, 500.0, 0.0, 0.0]);
    set_text(&mut d, &number, &text::PAGE_NUMBER.to_string());
    style(&mut d, "Body", 11.0);
    let (c, _) = collection(&mut d, "Size");
    d.apply(Command::AddMode { collection: c.clone(), name: "Large".into() }).unwrap();
    let size = variable(&mut d, &c, "Size", Value::Number(10.0)).unwrap();
    variable(&mut d, &c, "Shown", Value::Boolean(false)).unwrap();
    bind(&mut d, &a, "size", Some(&size)).unwrap();
    let table = create(&mut d, &p, NewKind::Table, [300.0, 300.0, 200.0, 60.0]);
    let cells = page(&d).children.iter().find(|n| n.id == table).map(|n| ids(children(n)));
    d.apply(Command::MergeCells { ids: cells.unwrap()[..2].to_vec() }).unwrap();
    create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 12.0, 30.0]);
    swatch(&mut d, "Red", process(0.0, 1.0, 1.0, 0.0), true).unwrap();
    use_master(&mut d, &p, Some(&master)).unwrap();
    for (level, link) in [(99, None), (12, Some("photo.png".into()))] {
        let mut png = Vec::new();
        let image = png::Encoder::new(&mut png, 1, 1);
        image.write_header().unwrap().write_image_data(&[level]).unwrap();
        let image = d.add_image(&png, link).unwrap().hash;
        let [x, y, w, h] = [20.0, 400.0, 50.0, 50.0];
        d.apply(Command::PlaceImage { parent: p.clone(), image, name: "Photo".into(), x, y, w, h })
            .unwrap();
    }
    Doc::load(&d.save()).unwrap()
}

fn show(d: &Doc) {
    let s = d.snapshot();
    let mut rows = HashSet::new();
    for issue in &s.preflight {
        assert!(rows.insert(json!(issue).to_string()), "listed twice: {issue:?}");
    }
    for p in &s.pages {
        d.render(&p.id);
        d.png(&p.id, 9.0);
        d.inks(&p.id, 9.0);
    }
    pdf(d);
}

fn act(f: &mut Fuzz, types: &HashMap<String, Ty>, d: &mut Doc) {
    let verbose = std::env::var("VERBOSE").is_ok();
    let Ty::Either(commands) = &types["Command"] else { panic!("Command is not a union") };
    let s = d.snapshot();
    f.pools.clear();
    f.collect(&serde_json::to_value(&*s).unwrap(), "");
    f.pools.insert("images".into(), s.images.keys().cloned().collect());
    let versions = d.versions();
    for _ in 0..16 {
        let ty = &commands[f.rand(commands.len())];
        let mut v = f.value(types, ty, "", "");
        let kind = v["type"].as_str().unwrap();
        if (kind.starts_with("delete") || kind == "restore") && f.rand(4) > 0 {
            continue;
        }
        if kind == "restore" {
            let at = f.pick(&versions);
            v["peer"] = json!(at.peer);
            v["counter"] = json!(at.counter);
        }
        if serde_json::from_value::<Command>(v.clone()).is_err() {
            natural(&mut v);
        }
        let cmd: Command = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"));
        if verbose {
            println!("{v}");
        }
        match d.apply(cmd) {
            Ok(_) => {
                if verbose {
                    println!("OK");
                }
                break;
            }
            Err(e) => {
                if verbose {
                    println!("ERR {e:?}");
                }
                assert_eq!(d.doc.get_pending_txn_len(), 0, "{e:?} after a write");
            }
        }
    }
    show(d);
}

fn run(types: &HashMap<String, Ty>, seed: u64, steps: usize) {
    let mut f = Fuzz { seed: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1, pools: HashMap::new() };
    let mut d = if seed.is_multiple_of(8) { crate::examples::booklet() } else { start() };
    for step in 0..steps {
        act(&mut f, types, &mut d);
        if step % 10 == 4 {
            let mut other = Doc::open(&d.updates(&[]), &[]).unwrap();
            for _ in 0..3 {
                act(&mut f, types, &mut other);
                act(&mut f, types, &mut d);
            }
            if std::env::var("VERBOSE").is_ok() {
                println!("MERGE");
            }
            d.merge(&other.updates(&[]), &[]).unwrap();
            show(&d);
        }
        if step % 10 == 7 {
            let was = shown(&d);
            let at = f.pick(&d.versions());
            d.preview(Some((&at.peer, at.counter))).unwrap();
            show(&d);
            d.preview(None).unwrap();
            assert_eq!(apart(&was, &shown(&d), ""), None, "previewed a version");
        }
        if step % 10 == 9 {
            let was = shown(&d);
            d = Doc::load(&d.save()).unwrap();
            assert_eq!(apart(&was, &shown(&d), ""), None, "opened again");
            show(&d);
        }
    }
}

struct Peer {
    d: Doc,
    seen: usize,
}

#[derive(Default)]
struct Relay {
    base: usize,
    snapshot: Vec<u8>,
    log: Vec<(usize, Vec<u8>)>,
}

impl Relay {
    fn since(&self, seen: usize, me: usize) -> Vec<Vec<u8>> {
        let old = (seen < self.base).then(|| self.snapshot.clone());
        let new = self.log[seen.max(self.base)..].iter().filter(|u| u.0 != me);
        old.into_iter().chain(new.map(|u| u.1.clone())).collect()
    }

    fn join(&self, me: usize) -> Peer {
        let all = self.since(0, me);
        let mut d = Doc::open(&all[0], &all[1..]).unwrap();
        d.settle_pages(None).unwrap();
        d.go_live(&[]);
        d.receive(&all).unwrap();
        Peer { d, seen: self.log.len() }
    }

    fn exchange(&mut self, peers: &mut [Peer], me: usize, all: bool) {
        let Peer { d, seen } = &mut peers[me];
        let new = self.since(*seen, me);
        if !new.is_empty() {
            d.receive(&new).unwrap();
        }
        self.log.extend(d.share(all).map(|u| (me, u)));
        *seen = self.log.len();
        assert!(d.share(false).is_none());
        if all {
            (self.base, self.snapshot) = (self.log.len(), d.updates(&[]));
        }
    }
}

fn live(types: &HashMap<String, Ty>, seed: u64, steps: usize) {
    AUDIT.set(false);
    let mut f = Fuzz { seed: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1, pools: HashMap::new() };
    let mut peers = vec![Peer { d: start(), seen: 0 }];
    let mut relay = Relay::default();
    relay.exchange(&mut peers, 0, true);
    peers.extend((1..3).map(|me| relay.join(me)));
    for _ in 0..steps {
        let me = f.rand(peers.len());
        act(&mut f, types, &mut peers[me].d);
        if f.rand(2) == 0 {
            let all = f.rand(10) == 0;
            relay.exchange(&mut peers, me, all);
        }
        if f.rand(10) == 0 {
            meet(&mut peers, &mut relay);
        }
    }
    meet(&mut peers, &mut relay);
}

fn meet(peers: &mut [Peer], relay: &mut Relay) {
    for me in (0..peers.len()).chain(0..peers.len()) {
        relay.exchange(peers, me, false);
    }
    for me in 0..peers.len() {
        relay.exchange(peers, me, false);
    }
    let sent = relay.log.len();
    for me in 0..peers.len() {
        relay.exchange(peers, me, false);
    }
    assert_eq!(relay.log.len(), sent, "the peers go on answering each other");
    let all = shown(&peers[0].d);
    for d in peers.iter().map(|p| &p.d).chain([&relay.join(peers.len()).d]) {
        assert_eq!(apart(&all, &shown(d), ""), None);
        d.check_file().unwrap();
        d.check_refs();
        assert_eq!(apart(&all, &shown(&Doc::load(&d.save()).unwrap()), ""), None, "saved");
    }
}

fn shown(d: &Doc) -> Json {
    let mut s = serde_json::to_value(&*d.snapshot()).unwrap();
    for own in ["canUndo", "canRedo", "images", "links"] {
        s.as_object_mut().unwrap().remove(own);
    }
    s
}

fn apart(a: &Json, b: &Json, at: &str) -> Option<String> {
    match (a, b) {
        (Json::Object(x), Json::Object(y)) if x.keys().eq(y.keys()) => {
            x.iter().find_map(|(k, v)| apart(v, &y[k], &format!("{at}.{k}")))
        }
        (Json::Array(x), Json::Array(y)) if x.len() == y.len() => {
            (x.iter().zip(y).enumerate()).find_map(|(i, (v, w))| apart(v, w, &format!("{at}.{i}")))
        }
        _ => (a != b).then(|| format!("{at}: {a} and {b}")),
    }
}

#[test]
fn fuzz() {
    fuzzed(run);
}

#[test]
fn fuzz_live() {
    fuzzed(live);
}

fn fuzzed(run: fn(&HashMap<String, Ty>, u64, usize)) {
    let env = |k| std::env::var(k).ok().map(|v| v.parse::<u64>().unwrap());
    let steps = env("STEPS").unwrap_or(40) as usize;
    let seeds = env("SEED").map_or(1..=env("SEEDS").unwrap_or(48), |s| s..=s);
    let types = types();
    let next = Mutex::new(seeds);
    let failed = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            s.spawn(|| {
                while let Some(seed) = { next.lock().unwrap().next() } {
                    let run = std::panic::AssertUnwindSafe(|| run(&types, seed, steps));
                    if std::panic::catch_unwind(run).is_err() {
                        failed.lock().unwrap().push(seed);
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap();
    failed.sort_unstable();
    assert!(failed.is_empty(), "failing seeds, rerun one with SEED=… VERBOSE=1: {failed:?}");
}
