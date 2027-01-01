use super::*;

pub(super) const OBJECT: &str = "object";
pub(super) const ANCHORED: &str = "anchored";
const ANCHOR_AT: &str = "anchorAt";

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Anchoring {
    Inline,
    Custom,
}

impl Doc {
    pub(super) fn anchor(&self, id: String, text: &str, at: usize) -> Res<Vec<String>> {
        let (o, f) = (self.loose(&id)?, self.node(text)?);
        let t = self.text(f)?;
        if at > t.len_utf16() {
            return Err(Error::IndexOutsideText);
        }
        if value(&self.meta(o), ANCHORED).is_some() {
            return Err(Error::Anchored { id });
        }
        let mut under = Vec::new();
        self.walk(o, &mut under);
        let head = self.story(f);
        if under.iter().any(|&n| self.story(n) == head) {
            return Err(Error::AnchorInOwnText);
        }
        t.insert_utf16(at, &text::ANCHOR.to_string())?;
        t.mark_utf16(at..at + 1, OBJECT, id)?;
        let m = self.meta(o);
        m.insert(ANCHORED, "inline")?;
        m.insert("absolute", true)?;
        self.tree.mov_after(o, f)?;
        Ok(vec![])
    }

    pub(super) fn unanchor(&self, id: String) -> Res<Vec<String>> {
        let o = self.layer(&id)?;
        let m = self.meta(o);
        if value(&m, ANCHORED).is_none() {
            return Err(Error::NotAnchored { id });
        }
        for head in self.heads() {
            let t = self.own_text(head)?;
            for (i, _) in anchors(&t).into_iter().rev().filter(|a| a.1 == id) {
                t.delete_utf16(i, 1)?;
            }
        }
        clear(&m, ANCHORED)?;
        clear(&m, ANCHOR_AT)?;
        if let Some((table, up)) = self.above_table(o) {
            self.reparent(&[o], up, self.index(table) + 1)?;
        }
        Ok(vec![])
    }

    pub(super) fn reanchor(
        &self,
        pasted: impl Iterator<Item = TreeID> + Clone,
        copies: &HashMap<String, TreeID>,
    ) -> Res<()> {
        let mut named = HashSet::new();
        for n in pasted.clone() {
            let Ok(t) = self.own_text(n) else { continue };
            for (i, id) in anchors(&t).into_iter().rev() {
                match copies.get(&id) {
                    Some(&c) => {
                        t.mark_utf16(i..i + 1, OBJECT, c.to_string())?;
                        named.insert(c);
                    }
                    None => t.delete_utf16(i, 1)?,
                }
            }
        }
        for n in pasted.filter(|n| !named.contains(n)) {
            let m = self.meta(n);
            if value(&m, ANCHORED).is_some() {
                clear(&m, ANCHORED)?;
                clear(&m, ANCHOR_AT)?;
            }
        }
        Ok(())
    }

    pub(super) fn anchoring(&self, id: TreeID) -> Option<Anchoring> {
        value(&self.meta(id), ANCHORED).and_then(from_loro)
    }

    pub(super) fn object_size(&self, id: &str) -> [f64; 2] {
        let Ok(o) = self.node(id) else {
            return [0.0; 2];
        };
        match field::<Anchoring>(&self.meta(o).get_deep_value(), ANCHORED) {
            Some(Anchoring::Inline) => {
                let [_, _, w, h] = self.bounds(o);
                [w, h]
            }
            _ => [0.0; 2],
        }
    }

    pub(super) fn place_anchored(&self, heads: &HashSet<TreeID>) -> Res<bool> {
        let mut moved = false;
        for &head in heads {
            if !self.own_text(head).is_ok_and(|t| t.to_string().contains(text::ANCHOR)) {
                continue;
            }
            let Ok((story, frames)) = self.flow(head) else {
                continue;
            };
            for (f, start, _, placed) in &frames {
                for g in placed.lines.iter().flatten() {
                    let b = start + g.cluster;
                    if !story.text[b..].starts_with(text::ANCHOR) {
                        continue;
                    }
                    let a = &story.spans[span_at(&story.spans, utf16_of(&story.text, b))].attrs;
                    let Ok(o) = self.node(&a.object) else {
                        continue;
                    };
                    let v = self.meta(o).get_deep_value();
                    let Some(how) = field::<Anchoring>(&v, ANCHORED) else {
                        continue;
                    };
                    if self.root(o) != self.root(*f) {
                        self.tree.mov_after(o, *f)?;
                        moved = true;
                    }
                    let to = [g.x, g.y].map(f64::from);
                    let was = field::<[f64; 2]>(&v, ANCHOR_AT).unwrap_or(to);
                    let [x, y, w, h] = self.bounds(o);
                    let [nx, ny] = match how {
                        Anchoring::Inline => [to[0], to[1] - h],
                        Anchoring::Custom => [x + to[0] - was[0], y + to[1] - was[1]],
                    };
                    if [nx, ny] != [x, y] {
                        self.set_frame(o, [nx, ny, w, h])?;
                        moved |= self.bounds(o) != [x, y, w, h];
                    }
                    if field::<[f64; 2]>(&v, ANCHOR_AT) != Some(to) {
                        self.meta(o).insert(ANCHOR_AT, loro(to)?)?;
                    }
                }
                let was = self.bounds(*f);
                self.fit(*f)?;
                moved |= self.bounds(*f) != was;
            }
        }
        Ok(moved)
    }
}

pub(super) fn anchors(t: &LoroText) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut at = 0;
    for d in t.to_delta() {
        let TextDelta::Insert { insert, attributes } = d else {
            continue;
        };
        let named = attributes.and_then(|a| a.get(OBJECT)?.as_string().map(|s| s.to_string()));
        for (i, c) in insert.encode_utf16().enumerate() {
            if let Some(id) = named.as_ref().filter(|_| c == text::ANCHOR as u16) {
                out.push((at + i, id.clone()));
            }
        }
        at += insert.encode_utf16().count();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn anchor(d: &mut Doc, id: &str, text: &str, at: usize) -> Res<Vec<String>> {
        d.apply(Command::Anchor { id: id.into(), text: text.into(), at })
    }

    fn xy(d: &Doc, id: &str) -> [f64; 2] {
        let [x, y, ..] = d.bounds(d.node(id).unwrap());
        [x, y]
    }

    fn line(d: &Doc, id: &str) -> (Vec<f32>, f32) {
        let flows = d.flows();
        let l = &flows[&d.node(id).unwrap()].placed.lines[0];
        (l.iter().map(|g| g.x).collect(), l[0].y)
    }

    #[test]
    fn an_inline_layer_sits_on_the_baseline_and_takes_its_width_in_the_line() {
        let (mut d, p) = empty();
        let t = fixed_text(&mut d, &p, [0.0, 0.0, 300.0, 300.0]);
        set_text(&mut d, &t, "ab cd");
        let (plain, base) = line(&d, &t);
        let r = create(&mut d, &p, NewKind::Rect, [200.0, 200.0, 20.0, 40.0]);
        anchor(&mut d, &r, &t, 2).unwrap();
        assert_eq!(d.own_text(d.node(&t).unwrap()).unwrap().to_string(), "ab\u{FFFC} cd");
        let (xs, low) = line(&d, &t);
        assert_eq!(xs.len(), plain.len() + 1);
        assert!(close(f64::from(xs[3]) - f64::from(plain[2]), 20.0));
        assert!(low > base, "the line grows to hold the layer");
        assert_eq!(xy(&d, &r), [f64::from(xs[2]), f64::from(low) - 40.0]);
        assert_eq!(d.snapshot().pages[0].children.last().unwrap().id, r);

        edit(&mut d, &t, [0, 0], "xx").unwrap();
        assert!(xy(&d, &r)[0] > f64::from(xs[2]));
        let moved = xy(&d, &r);
        d.apply(Command::Undo).unwrap();
        assert_eq!(xy(&d, &r), [f64::from(xs[2]), f64::from(low) - 40.0]);
        d.apply(Command::Redo).unwrap();
        assert_eq!(xy(&d, &r), moved);
        set_frame(&mut d, &r, [0.0, 0.0, 50.0, 40.0]);
        let (xs, _) = line(&d, &t);
        assert_eq!(xy(&d, &r), [f64::from(xs[4]), f64::from(low) - 40.0]);
        assert!((50.0..55.0).contains(&(xs[5] - xs[4])), "{xs:?}");
        assert_eq!(anchor(&mut d, &r, &t, 0).err(), Some(Error::Anchored { id: r.clone() }));
        assert_eq!(anchor(&mut d, &t, &t, 0).err(), Some(Error::AnchorInOwnText));

        d.apply(Command::Undo).unwrap();
        d.apply(Command::Unanchor { id: r.clone() }).unwrap();
        assert_eq!(d.own_text(d.node(&t).unwrap()).unwrap().to_string(), "xxab cd");
        assert_eq!(
            field::<Anchoring>(&d.meta(d.node(&r).unwrap()).get_deep_value(), ANCHORED),
            None
        );
        assert_eq!(
            d.apply(Command::Unanchor { id: r.clone() }).err(),
            Some(Error::NotAnchored { id: r })
        );
    }

    #[test]
    fn a_text_grows_with_the_inline_text_in_it() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        set_text(&mut d, &t, "ab");
        let r = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        set_text(&mut d, &r, "x");
        anchor(&mut d, &r, &t, 1).unwrap();
        set_text(&mut d, &r, "x\ny\nz");
        let was = d.render(&p);
        let [.., h] = d.bounds(d.node(&t).unwrap());
        let [.., inner] = d.bounds(d.node(&r).unwrap());
        assert!(h > inner, "{h} > {inner}");
        assert_eq!(was, Doc::load(&d.save()).unwrap().render(&p));
    }

    #[test]
    fn a_custom_layer_keeps_its_offset_and_follows_its_character_onto_the_next_page() {
        let (mut d, p1, p2, a, b) = two_pages();
        let r = create(&mut d, &p1, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        anchor(&mut d, &r, &a, 0).unwrap();
        set(&mut d, &r, Props { anchored: Some(Anchoring::Custom), ..Props::default() });
        set_frame(&mut d, &r, [150.0, 5.0, 10.0, 10.0]);
        assert_eq!(xy(&d, &r), [150.0, 5.0]);
        edit(&mut d, &a, [0, 0], "\n\n\n\n").unwrap();
        let [x, y] = xy(&d, &r);
        let n = d.node(&r).unwrap();
        assert_eq!(d.root(n), d.node(&p2).unwrap());
        assert_eq!(d.tree.parent(n), d.tree.parent(d.node(&b).unwrap()));
        assert!(close(x, 160.0), "{x}");
        assert!(y > 10.0);
        let inline = Props { anchored: Some(Anchoring::Inline), ..Props::default() };
        let set = Command::Set { id: b.clone(), props: inline };
        assert_eq!(
            d.apply(set).err(),
            Some(Error::NotAnchored { id: b }),
            "only an anchored layer is anchored inline"
        );
    }

    #[test]
    fn copies_of_a_text_anchor_the_copies_of_its_layers_and_drop_the_others() {
        let (mut d, p) = empty();
        let t = fixed_text(&mut d, &p, [0.0, 0.0, 300.0, 300.0]);
        set_text(&mut d, &t, "ab");
        let r = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        anchor(&mut d, &r, &t, 1).unwrap();
        let dup = |d: &mut Doc, ids: &[&String]| {
            d.apply(Command::Duplicate {
                ids: ids.iter().map(|s| (*s).clone()).collect(),
                by: None,
            })
            .unwrap()
        };
        let copies = dup(&mut d, &[&t, &r]);
        let text = d.own_text(d.node(&copies[0]).unwrap()).unwrap();
        assert_eq!(anchors(&text), [(1, copies[1].clone())]);
        let alone = dup(&mut d, &[&t]).remove(0);
        assert_eq!(d.own_text(d.node(&alone).unwrap()).unwrap().to_string(), "ab");
        let free = dup(&mut d, &[&r]).remove(0);
        let v = d.meta(d.node(&free).unwrap()).get_deep_value();
        assert_eq!(field::<Anchoring>(&v, ANCHORED), None);
    }
}
