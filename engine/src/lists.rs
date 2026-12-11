use crate::display_list::encode;
use crate::doc::{Doc, Page, Snapshot};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Drawn = (u32, Vec<u32>, [Option<Rc<Page>>; 2]);

#[derive(Default)]
pub struct Lists {
    plates: HashMap<(String, bool), (u32, Vec<u32>)>,
    lists: HashMap<String, Drawn>,
    seen: Option<Rc<Snapshot>>,
    fresh: HashSet<String>,
    versions: u32,
}

impl Lists {
    pub fn drawn(&mut self, doc: &Doc, page: &str) -> &Drawn {
        let snap = doc.snapshot();
        if !self.seen.as_ref().is_some_and(|s| Rc::ptr_eq(s, &snap)) {
            let ids: HashSet<&str> = snap
                .pages
                .iter()
                .chain(&snap.masters)
                .map(|p| p.id.as_str())
                .collect();
            self.lists.retain(|id, _| ids.contains(id.as_str()));
            self.plates.retain(|(id, _), _| ids.contains(id.as_str()));
            self.fresh.clear();
            self.seen = Some(snap.clone());
        }
        if self.fresh.insert(page.to_string()) {
            let of = |id: &str| snap.pages.iter().chain(&snap.masters).find(|p| p.id == id);
            let p = of(page);
            let from = [p, p.and_then(|p| of(p.master.as_deref()?))].map(Option::<&_>::cloned);
            let entry = self.lists.entry(page.to_string()).or_default();
            let same = |(a, b): (&Option<Rc<Page>>, &Option<Rc<Page>>)| match (a, b) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            };
            if p.is_some() && entry.2.iter().zip(&from).all(same) {
                debug_assert_eq!(entry.1, encode(&doc.render(page)));
            } else {
                let list = encode(&doc.render(page));
                if entry.1 != list {
                    self.versions += 1;
                    (entry.0, entry.1) = (self.versions, list);
                }
                entry.2 = from;
            }
        }
        &self.lists[page]
    }

    pub fn plate(&mut self, doc: &Doc, page: &str, k: bool) -> &[u32] {
        let version = self.drawn(doc, page).0;
        let key = (page.to_string(), k);
        if self.plates.get(&key).is_none_or(|p| p.0 != version) {
            let list = encode(&doc.plate(page, k));
            self.plates.insert(key.clone(), (version, list));
        }
        &self.plates[&key].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Command;

    #[test]
    fn a_display_list_keeps_its_version_until_its_page_changes() {
        let mut d = Doc::sample();
        let mut l = Lists::default();
        let a = d.snapshot().pages[0].id.clone();
        let b = d
            .apply(Command::DuplicatePage { id: a.clone() })
            .unwrap()
            .remove(0);
        let rect = d.snapshot().pages[0].children[0].id.clone();
        let (va, vb) = (l.drawn(&d, &a).0, l.drawn(&d, &b).0);
        assert_ne!(va, vb);
        let cmd = Command::SetFrame {
            id: rect,
            x: 5.0,
            y: 5.0,
            w: 50.0,
            h: 50.0,
            crop: false,
        };
        d.apply(cmd).unwrap();
        assert_ne!(l.drawn(&d, &a).0, va);
        assert_eq!(l.drawn(&d, &b).0, vb);
        let list = encode(&d.render(&b));
        assert_eq!(l.drawn(&d, &b).1, list);
    }
}
