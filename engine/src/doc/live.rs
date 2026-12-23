use super::*;

#[derive(Default)]
pub(super) struct Live {
    known: VersionVector,
    quiet: VersionVector,
}

impl Doc {
    pub fn go_live(&mut self, known: &[u8]) {
        let known = VersionVector::decode(known).unwrap_or_default();
        let now = self.doc.oplog_vv();
        let quiet = if known.includes_vv(&now) { now } else { VersionVector::default() };
        self.live = Live { known, quiet };
    }

    pub fn shared(&self) -> Vec<u8> {
        self.live.known.encode()
    }

    pub fn share(&mut self, all: bool) -> Option<Vec<u8>> {
        let now = self.doc.oplog_vv();
        if self.live.known.includes_vv(&now) || !all && self.live.quiet == now {
            return None;
        }
        let known = &self.live.known;
        let new = self.updates(&if known.is_empty() { vec![] } else { known.encode() });
        self.live = Live { known: now.clone(), quiet: now };
        Some(new)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "updates come from people who may edit this document, not from a file"
    )]
    pub fn receive(&mut self, updates: &[Vec<u8>]) -> Res<()> {
        let quiet = self.live.quiet == self.doc.oplog_vv();
        let entries = self.palette_entries();
        for u in updates {
            let theirs = LoroDoc::decode_import_blob_meta(u, true)?.partial_end_vv;
            self.doc.import(u)?;
            self.live.known.merge(&theirs);
        }
        let kept = self.keep_used(entries)?;
        self.imported()?;
        if quiet && !kept {
            self.live.quiet = self.doc.oplog_vv();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::tests::*;

    fn pair(mut a: Doc) -> (Doc, Doc) {
        let mut b = Doc::open(&a.share(true).unwrap(), &[]).unwrap();
        b.go_live(&b.version_vector());
        (a, b)
    }

    fn pass(from: &mut Doc, to: &mut Doc) -> bool {
        let new = from.share(false);
        to.receive(&new.iter().cloned().collect::<Vec<_>>()).unwrap();
        new.is_some()
    }

    #[test]
    fn browsers_that_measure_a_text_differently_do_not_answer_each_other() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        set_text(&mut d, &t, &text::DATE.to_string());
        let (mut a, mut b) = pair(d);
        b.set_today(2026, 12, 30).unwrap();
        a.set_today(2026, 1, 1).unwrap();
        while pass(&mut b, &mut a) | pass(&mut a, &mut b) {}
        let width = |d: &Doc| page(d).children[0].w;
        assert_ne!(width(&a), width(&b));
        create(&mut a, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        assert!(pass(&mut a, &mut b));
        assert!(!pass(&mut b, &mut a));
        assert_eq!(page(&b).children.len(), 2);
    }

    #[test]
    fn a_swatch_deleted_while_others_use_it_comes_back_once() {
        let (mut d, p) = empty();
        let red = swatch(&mut d, "Red", process(0.0, 1.0, 1.0, 0.0), false).unwrap();
        let (mut a, mut b) = pair(d);
        let mut c = Doc::open(&b.updates(&[]), &[]).unwrap();
        c.go_live(&c.version_vector());
        a.apply(Command::DeleteSwatch { id: red.clone() }).unwrap();
        let gone = a.share(false).unwrap();
        let mut sent = vec![gone.clone()];
        for d in [&mut b, &mut c] {
            let r = create(d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
            let color = Color::Swatch { swatch: red.clone(), tint: 1.0, alpha: 1.0 };
            let props = Props { fills: Some(vec![Fill::solid(color)]), ..Props::default() };
            d.apply(Command::Set { id: r, props }).unwrap();
            sent.push(d.share(false).unwrap());
        }
        for d in [&mut b, &mut c] {
            d.receive(std::slice::from_ref(&gone)).unwrap();
            sent.push(d.share(false).unwrap());
        }
        for d in [&mut a, &mut b, &mut c] {
            d.receive(&sent).unwrap();
            let swatches = d.snapshot().palette.swatches.clone();
            assert_eq!(swatches.iter().map(|s| &s.id).collect::<Vec<_>>(), [&red]);
        }
    }
}
