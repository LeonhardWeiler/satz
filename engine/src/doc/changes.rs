use super::{Page, Snapshot, Story, same_layer};
use crate::text;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

type Raw = Box<serde_json::value::RawValue>;

fn raw<T: Serialize + ?Sized>(v: &T) -> serde_json::Result<Raw> {
    serde_json::value::to_raw_value(v)
}

fn fields<T: Serialize>(v: &T) -> serde_json::Result<BTreeMap<String, Raw>> {
    serde_json::from_str(&serde_json::to_string(v)?)
}

pub type Changes = BTreeMap<String, Raw>;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Serialize)]
pub(crate) struct Delta<'a> {
    #[cfg_attr(test, ts(type = "Array<string | Sheet>"))]
    pages: Raw,
    #[cfg_attr(test, ts(type = "Array<string | Sheet>"))]
    masters: Raw,
    stories: BTreeMap<String, Option<Sent<'a>>>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Serialize)]
#[serde(untagged)]
enum Sent<'a> {
    Splice(Splice<'a>),
    Story(&'a Story),
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Splice<'a> {
    at: usize,
    cut: usize,
    text: &'a str,
    spans_at: usize,
    spans_cut: usize,
    spans: &'a [text::Span],
}

fn splice<'a>(o: &Story, s: &'a Story) -> Splice<'a> {
    let (a, b) = (o.text.as_bytes(), s.text.as_bytes());
    let mut p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !o.text.is_char_boundary(p) {
        p -= 1;
    }
    let most = a.len().min(b.len()) - p;
    let mut q = (a.iter().rev().zip(b.iter().rev()))
        .take(most)
        .take_while(|(x, y)| x == y)
        .count();
    while !o.text.is_char_boundary(a.len() - q) {
        q -= 1;
    }
    let ps = o
        .spans
        .iter()
        .zip(&s.spans)
        .take_while(|(a, b)| a == b)
        .count();
    let qs = (o.spans[ps..].iter().rev().zip(s.spans[ps..].iter().rev()))
        .take_while(|(a, b)| a == b)
        .count();
    let units = |t: &str| t.encode_utf16().count();
    Splice {
        at: units(&o.text[..p]),
        cut: units(&o.text[p..o.text.len() - q]),
        text: &s.text[p..s.text.len() - q],
        spans_at: ps,
        spans_cut: o.spans.len() - ps - qs,
        spans: &s.spans[ps..s.spans.len() - qs],
    }
}

pub fn changes(old: Option<&Snapshot>, snap: &Snapshot) -> serde_json::Result<Changes> {
    let sent: HashMap<&str, &Rc<Page>> = old
        .iter()
        .flat_map(|s| s.pages.iter().chain(&s.masters))
        .map(|p| (p.id.as_str(), p))
        .collect();
    let sheets = |list: &[Rc<Page>]| -> serde_json::Result<Raw> {
        let list = list.iter().map(|p| {
            let old = sent.get(p.id.as_str());
            if old.is_some_and(|o| Rc::ptr_eq(o, p)) {
                return raw(&p.id);
            }
            let mut same = old.is_some_and(|o| {
                o.head() == p.head()
                    && (o.children.iter().map(|n| &n.id)).eq(p.children.iter().map(|n| &n.id))
            });
            let children = (p.children.iter().enumerate())
                .map(|(i, n)| {
                    let o = old.and_then(|o| same_layer(&o.children, i, &n.id));
                    if o.is_some_and(|o| Rc::ptr_eq(o, n) || o == n) {
                        return raw(&n.id);
                    }
                    let v = raw(n)?;
                    if o.map(raw).transpose()?.is_some_and(|o| o.get() == v.get()) {
                        return raw(&n.id);
                    }
                    same = false;
                    Ok(v)
                })
                .collect::<serde_json::Result<Vec<_>>>()?;
            if same {
                return raw(&p.id);
            }
            let mut v = fields(&p.head())?;
            v.insert("children".into(), raw(&children)?);
            raw(&v)
        });
        raw(&list.collect::<serde_json::Result<Vec<_>>>()?)
    };
    let mut stories = BTreeMap::new();
    for (id, s) in &snap.stories {
        match old.and_then(|o| o.stories.get(id)) {
            Some(o) if Rc::ptr_eq(o, s) => {}
            Some(o) => _ = stories.insert(id.to_string(), Some(Sent::Splice(splice(o, s)))),
            None => _ = stories.insert(id.to_string(), Some(Sent::Story(s))),
        }
    }
    for id in old.iter().flat_map(|o| o.stories.keys()) {
        if !snap.stories.contains_key(id) {
            stories.insert(id.to_string(), None);
        }
    }
    let mut out = fields(&Snapshot {
        pages: Vec::new(),
        masters: Vec::new(),
        stories: BTreeMap::new(),
        ..snap.clone()
    })?;
    out.extend(fields(&Delta {
        pages: sheets(&snap.pages)?,
        masters: sheets(&snap.masters)?,
        stories,
    })?);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_splices_into_the_one_sent_before() {
        let story = |text: &str, sizes: &[(usize, f64)]| Story {
            text: text.into(),
            spans: sizes
                .iter()
                .map(|&(len, size)| text::Span {
                    len,
                    attrs: text::Attrs {
                        size,
                        ..Default::default()
                    },
                })
                .collect(),
        };
        let cases = [
            (story("aaaa", &[(4, 1.0)]), story("aaaaa", &[(5, 1.0)])),
            (
                story("ab€cd", &[(2, 1.0), (3, 2.0)]),
                story("abcd", &[(2, 1.0), (2, 2.0)]),
            ),
            (
                story("x😀y", &[(4, 1.0)]),
                story("x😀😀y", &[(1, 1.0), (4, 3.0), (1, 1.0)]),
            ),
            (story("", &[]), story("new", &[(3, 1.0)])),
        ];
        for (o, s) in cases {
            let v = serde_json::to_value(splice(&o, &s)).unwrap();
            let n = |k: &str| v[k].as_u64().unwrap() as usize;
            let mut text: Vec<u16> = o.text.encode_utf16().collect();
            text.splice(
                n("at")..n("at") + n("cut"),
                v["text"].as_str().unwrap().encode_utf16(),
            );
            let spans = serde_json::to_value(&o.spans).unwrap();
            let mut spans = spans.as_array().unwrap().clone();
            let new = v["spans"].as_array().unwrap().clone();
            spans.splice(n("spansAt")..n("spansAt") + n("spansCut"), new);
            assert_eq!(String::from_utf16(&text).unwrap(), s.text, "{:?}", o.text);
            assert_eq!(
                spans,
                *serde_json::to_value(&s.spans).unwrap().as_array().unwrap(),
                "{:?}",
                o.text
            );
        }
    }
}
