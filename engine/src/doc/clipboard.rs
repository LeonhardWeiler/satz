use super::*;

const PAGE_GAP: f64 = 10.0 * MM;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Deserialize)]
pub struct Caret {
    pub id: String,
    pub range: [usize; 2],
}

pub(super) struct Clip {
    pub(super) id: TreeID,
    pub(super) meta: LoroValue,
    pub(super) text: Vec<TextDelta>,
    pub(super) children: Vec<Clip>,
}

impl Doc {
    pub(super) fn clip(&self, id: TreeID) -> Clip {
        let mut meta = self.meta(id).get_deep_value();
        let head = self.story(id);
        if let LoroValue::Map(m) = &mut meta
            && head != id
        {
            let m = m.make_mut();
            for k in STORY {
                match value(&self.meta(head), k) {
                    Some(v) => m.insert(k.into(), v),
                    None => m.remove(k),
                };
            }
        }
        Clip {
            id,
            meta,
            text: self.text(id).map_or_default(|t| t.to_delta()),
            children: self.children(id).into_iter().map(|c| self.clip(c)).collect(),
        }
    }

    pub(super) fn paste(&self, clip: &Clip, parent: TreeParentId, index: usize) -> Res<TreeID> {
        let new = self.new_node(parent, Some(index))?;
        let to = self.meta(new);
        for (k, v) in clip.meta.clone().into_map().unwrap().iter() {
            match (k.as_str(), v) {
                (NEXT, _) => {}
                ("text", LoroValue::String(_)) => {
                    to.insert_container(k, LoroText::new())?.apply_delta(&clip.text)?;
                }
                _ => to.insert(k, v.clone())?,
            }
        }
        for (i, c) in clip.children.iter().enumerate() {
            self.paste(c, new.into(), i)?;
        }
        Ok(new)
    }

    pub(super) fn rethread<C: std::borrow::Borrow<Clip>>(&self, pasted: &[(C, TreeID)]) -> Res<()> {
        let mut pairs = Vec::new();
        for (clip, copy) in pasted {
            self.pair_up(clip.borrow(), *copy, &mut pairs);
        }
        let copies: HashMap<String, TreeID> =
            pairs.iter().map(|(old, new, _)| (old.to_string(), *new)).collect();
        for (_, new, next) in &pairs {
            if let Some(&to) = next.as_ref().and_then(|n| copies.get(n)) {
                self.set_next(*new, Some(to))?;
                let own = self.own_text(to)?;
                own.delete_utf16(0, own.len_utf16())?;
                self.meta(to).delete(TOC)?;
            }
        }
        self.reanchor(pairs.iter().map(|p| p.1), &copies)
    }

    pub(super) fn pair_up(
        &self,
        clip: &Clip,
        copy: TreeID,
        out: &mut Vec<(TreeID, TreeID, Option<String>)>,
    ) {
        let next = clip.meta.as_map().and_then(|m| m.get(NEXT)?.as_string().cloned());
        out.push((clip.id, copy, next.map(|n| n.to_string())));
        for (c, n) in clip.children.iter().zip(self.children(copy)) {
            self.pair_up(c, n, out);
        }
    }

    pub fn clip_out(&self) -> Vec<u8> {
        let d = Doc::with(LoroDoc::new());
        let page = d.tree.create(None).unwrap();
        d.meta(page).insert(KIND, NodeKind::Page.as_str()).unwrap();
        for name in ["swatches", "collections", "variables"] {
            for v in self.list::<serde_json::Value>(name) {
                d.put(name, None, v).unwrap();
            }
        }
        let mut pasted = Vec::new();
        for (i, (clip, _)) in self.clipboard.iter().enumerate() {
            pasted.push((clip, d.paste(clip, page.into(), i).unwrap()));
        }
        d.rethread(&pasted).unwrap();
        d.recolor(|c, s| {
            matches!(c, Color::Swatch { .. } | Color::Variable { .. }).then(|| c.resolve(s))
        })
        .unwrap();
        let images = self.doc.get_map("images");
        let to = d.doc.get_map("images");
        for h in d.used_images() {
            if let Some(ValueOrContainer::Value(v)) = images.get(&h) {
                to.insert(&h, v).unwrap();
            }
        }
        d.save()
    }

    pub fn take_clip(&mut self, bytes: &[u8]) -> Res<()> {
        let d = Doc::read(bytes)?;
        d.convert(self.color_mode())?;
        let images = d.doc.get_map("images").get_value().into_map().unwrap_or_default();
        for (h, v) in images.iter() {
            match v {
                LoroValue::Binary(b) => self.add_image(b, None).map(|_| ())?,
                v => self.keep_image(h, v.clone())?,
            }
        }
        let mut clips = Vec::new();
        let [mut right, mut down, mut row] = [0.0_f64; 3];
        for page in d.pages() {
            let [width, height] = ["width", "height"].map(|k| num(&d.meta(page), k));
            if right + width > MAX_PAGE {
                (right, down, row) = (0.0, down + row, 0.0);
            }
            for c in d.children(page) {
                let [x, y, w, h] = d.bounds(c);
                if right + down > 0.0 {
                    d.reframe(&c.to_string(), x + right, y + down, w, h, false)?;
                }
                clips.push((d.clip(c), None));
            }
            right += width + PAGE_GAP;
            row = row.max(height + PAGE_GAP);
        }
        self.clipboard = clips;
        Ok(())
    }

    pub(super) fn duplicate(&self, ids: &[String], by: Option<[f64; 2]>) -> Res<Vec<String>> {
        let [dx, dy] = by.unwrap_or_default();
        check_frame([dx, dy, 0.0, 0.0])?;
        let mut out = Vec::new();
        let mut clips = Vec::new();
        for id in self.sorted_loose(ids)?.into_iter().rev() {
            let (parent, index) = self.beside(id)?;
            let clip = self.clip(id);
            let copy = self.paste(&clip, parent, index)?;
            self.meta(copy).delete(OVERRIDE_OF)?;
            out.push(copy.to_string());
            clips.push((clip, copy));
        }
        self.rethread(&clips)?;
        if dx != 0.0 || dy != 0.0 {
            for (_, copy) in &clips {
                let [x, y, w, h] = self.bounds(*copy);
                self.reframe(&copy.to_string(), x + dx, y + dy, w, h, false)?;
            }
        }
        out.reverse();
        Ok(out)
    }

    fn beside(&self, id: TreeID) -> Res<(TreeParentId, usize)> {
        Ok(match self.above_table(id) {
            Some((table, up)) => (up.into(), self.index(table) + 1),
            None => (self.tree.parent(id).ok_or(Error::NoParent)?, self.index(id) + 1),
        })
    }

    pub(super) fn copy(&mut self, ids: &[String]) -> Res<Vec<String>> {
        self.clipboard = self
            .sorted(ids)?
            .into_iter()
            .map(|id| (self.clip(id), self.beside(id).ok().and_then(|(p, _)| parent_node(p))))
            .collect();
        Ok(vec![])
    }

    pub(super) fn paste_clipboard(
        &self,
        above: &[String],
        page: Option<String>,
        at: Option<[f64; 2]>,
        into: Option<Caret>,
    ) -> Res<Vec<String>> {
        let above = self.sorted(above)?.pop();
        let page = page.map(|p| self.sheet(&p)).transpose()?;
        if let Some(Caret { id, range }) = &into {
            check_range(&self.text(self.node(id)?)?, *range)?;
        }
        if let Some(at) = at {
            check_frame([at[0], at[1], 0.0, 0.0])?;
        }
        let mut out = Vec::new();
        let mut pasted = Vec::new();
        for (i, (clip, from)) in self.clipboard.iter().enumerate() {
            let (parent, index) = if let Some(a) = above {
                let (parent, index) = self.beside(a)?;
                (parent, index + i)
            } else {
                let p = from
                    .filter(|&p| {
                        self.node(&p.to_string()).is_ok() && page.is_none_or(|g| self.root(p) == g)
                    })
                    .or(page)
                    .or_else(|| self.pages().first().copied())
                    .ok_or(Error::NoPage)?;
                (p.into(), self.children(p).len())
            };
            let copy = self.paste(clip, parent, index)?;
            self.meta(copy).delete(OVERRIDE_OF)?;
            self.meta(copy).delete(CELL)?;
            out.push(copy.to_string());
            pasted.push((clip, copy));
        }
        self.rethread(&pasted)?;
        let copies: Vec<TreeID> = pasted.iter().map(|p| p.1).collect();
        if let Some(Caret { id, range }) = into {
            self.edit_text(&id, range, "")?;
            for &copy in copies.iter().rev() {
                self.meta(copy).delete(ANCHORED)?;
                self.anchor(copy.to_string(), &id, range[0])?;
            }
        } else if let Some([x, y]) = at
            && !copies.is_empty()
        {
            let [bx, by, bw, bh] = union(copies.iter().map(|&c| self.bounds(c)));
            if !(bx..=bx + bw).contains(&x) || !(by..=by + bh).contains(&y) {
                let (dx, dy) = (x - bx - bw / 2.0, y - by - bh / 2.0);
                for &c in &copies {
                    let [cx, cy, cw, ch] = self.bounds(c);
                    self.reframe(&c.to_string(), cx + dx, cy + dy, cw, ch, false)?;
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::tests::*;

    fn paste(d: &mut Doc, at: Option<[f64; 2]>, into: Option<Caret>) -> Res<Vec<String>> {
        d.apply(Command::Paste { above: vec![], page: None, at, into })
    }

    #[test]
    fn pasted_layers_center_on_a_point_outside_them_and_stay_over_one_inside() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [10.0, 10.0, 20.0, 10.0]);
        d.apply(Command::Copy { ids: vec![r] }).unwrap();
        let inside = paste(&mut d, Some([15.0, 15.0]), None).unwrap().remove(0);
        assert_eq!(d.bounds(d.node(&inside).unwrap()), [10.0, 10.0, 20.0, 10.0]);
        let moved = paste(&mut d, Some([70.0, 50.0]), None).unwrap().remove(0);
        assert_eq!(d.bounds(d.node(&moved).unwrap()), [60.0, 45.0, 20.0, 10.0]);
    }

    #[test]
    fn copying_beside_a_swatch_with_deeply_nested_json_does_not_panic() {
        use serde_json::{Value as J, json};
        let raw = |v: &J| json!({ "$serde_json::private::RawValue": v.to_string() });
        let deep = |v: J| (0..100).fold(v, |v, _| json!([v]));
        let half = raw(&deep(json!(1)));
        for nested in [half.clone(), raw(&deep(half.clone())), deep(half)] {
            let (mut d, p) = empty();
            let r = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
            let m = d.doc.get_list("swatches").insert_container(0, LoroMap::new()).unwrap();
            m.insert("x", loro(nested).unwrap()).unwrap();
            let Ok(mut d) = Doc::load(&d.save()) else { continue };
            d.apply(Command::Copy { ids: vec![r] }).unwrap();
            d.clip_out();
        }
    }

    #[test]
    fn layers_pasted_into_text_replace_the_selected_range_in_order() {
        let (mut d, p) = empty();
        let t = fixed_text(&mut d, &p, [0.0, 0.0, 300.0, 300.0]);
        set_text(&mut d, &t, "ab cd");
        let r = create(&mut d, &p, NewKind::Rect, [200.0, 200.0, 20.0, 40.0]);
        let e = create(&mut d, &p, NewKind::Ellipse, [200.0, 200.0, 20.0, 40.0]);
        d.apply(Command::Copy { ids: vec![r, e] }).unwrap();
        let caret = |range| Caret { id: t.clone(), range };
        assert_eq!(paste(&mut d, None, Some(caret([4, 9]))).err(), Some(Error::RangeOutsideText));
        let ids = paste(&mut d, Some([0.0, 0.0]), Some(caret([1, 4]))).unwrap();
        let own = d.own_text(d.node(&t).unwrap()).unwrap();
        let objects: Vec<String> = anchor::anchors(&own).into_iter().map(|(_, id)| id).collect();
        assert_eq!(objects, ids);
        assert_eq!(own.len_utf16(), 4);
    }

    #[test]
    fn duplicates_move_by_the_step_they_are_given() {
        let (mut d, p) = empty();
        let r = create(&mut d, &p, NewKind::Rect, [10.0, 10.0, 20.0, 10.0]);
        let dup = |d: &mut Doc, by| d.apply(Command::Duplicate { ids: vec![r.clone()], by });
        let copy = dup(&mut d, Some([5.0, -2.5])).unwrap().remove(0);
        assert_eq!(d.bounds(d.node(&copy).unwrap()), [15.0, 7.5, 20.0, 10.0]);
        let before = page(&d).children.len();
        assert!(dup(&mut d, Some([f64::NAN, 0.0])).is_err());
        assert_eq!(page(&d).children.len(), before);
    }

    #[test]
    fn duplicate_copies_subtrees_above_the_originals() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 9.0, 9.0]);
        let t = create(&mut d, &f, NewKind::Text, [1.0, 1.0, 5.0, 5.0]);
        d.apply(Command::SetText { id: t, text: "Hi".into() }).unwrap();
        let copy =
            d.apply(Command::Duplicate { ids: vec![f.clone()], by: None }).unwrap().remove(0);
        let pg = page(&d);
        assert_eq!(ids(&pg.children), [&f, &copy].map(String::clone));
        let (orig, dup) = (&pg.children[0], &pg.children[1]);
        assert_ne!(children(orig)[0].id, children(dup)[0].id);
        let text = |n: &Node| match &n.kind {
            Kind::Text { content, frame, .. } => (content.clone(), frame.clone()),
            k => panic!("not text: {k:?}"),
        };
        assert_eq!(text(&children(dup)[0]), text(&children(orig)[0]));
        assert_eq!(frame(&children(dup)[0]), frame(&children(orig)[0]));
    }

    #[test]
    fn layers_copied_out_paste_into_another_document_in_its_colour_mode() {
        let (mut a, p) = empty();
        let red = swatch(&mut a, "Red", process(0.0, 1.0, 1.0, 0.0), false).unwrap();
        let r = create(&mut a, &p, NewKind::Rect, [0.0, 0.0, 9.0, 9.0]);
        a.apply(Command::Set {
            id: r.clone(),
            props: Props { fills: Some(vec![Fill::solid(bound(&red, 1.0))]), ..Props::default() },
        })
        .unwrap();
        a.apply(Command::Copy { ids: vec![r] }).unwrap();
        let mut b = Doc::blank(100.0, 100.0, 1, false, ColorMode::Cmyk);
        b.take_clip(&a.clip_out()).unwrap();
        let ids =
            b.apply(Command::Paste { above: vec![], page: None, at: None, into: None }).unwrap();
        assert_eq!(ids.len(), 1);
        let n = &page(&b).children[0];
        assert!(matches!(n.kind, Kind::Shape(Shape::Rect { .. })));
        assert!(
            matches!(n.style.fills[0].color, Color::Cmyk { .. }),
            "{:?}",
            n.style.fills[0].color
        );
        assert_eq!(b.take_clip(b"no").err(), Some(Error::NotSatz));
        for ((k, v), e) in [
            (
                ("opacity", LoroValue::from("x")),
                Error::Internal { message: "invalid type: string \"x\", expected f32".into() },
            ),
            (("w", f64::NAN.into()), Error::OutOfRange { what: "width", lo: 0.0, hi: MAX_LENGTH }),
        ] {
            let c = Doc::load(&a.clip_out()).unwrap();
            let n = c.children(c.pages()[0])[0];
            c.meta(n).insert(k, v).unwrap();
            assert_eq!(b.take_clip(&c.save()).err(), Some(e), "{k}");
        }
    }

    #[test]
    fn a_file_with_several_pages_is_placed_with_its_pages_in_rows() {
        let mut a = Doc::blank(6000.0, 100.0, 3, false, ColorMode::Rgb);
        for (i, p) in a.build_snapshot().pages.iter().enumerate() {
            create(&mut a, &p.id, NewKind::Rect, [i as f64, 2.0, 9.0, 9.0]);
        }
        let (mut b, _) = empty();
        b.take_clip(&a.save()).unwrap();
        b.apply(Command::Paste { above: vec![], page: None, at: None, into: None }).unwrap();
        let first = &page(&b).children[0];
        let placed: Vec<_> =
            page(&b).children.iter().map(|n| (n.x - first.x, n.y - first.y)).collect();
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        let want = [(0.0, 0.0), (6001.0 + PAGE_GAP, 0.0), (2.0, 100.0 + PAGE_GAP)];
        assert!(
            placed.len() == 3
                && placed.iter().zip(want).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)),
            "{placed:?}"
        );
    }

    #[test]
    fn paste_goes_above_the_target_or_back_into_the_source_parent() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 9.0, 9.0]);
        let t = create(&mut d, &f, NewKind::Text, [1.0, 1.0, 5.0, 5.0]);
        let a = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        let b = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        d.apply(Command::Copy { ids: vec![t.clone(), a.clone()] }).unwrap();
        d.apply(Command::Delete { ids: vec![t.clone()] }).unwrap();
        let pasted = d
            .apply(Command::Paste { above: vec![a.clone()], page: None, at: None, into: None })
            .unwrap();
        assert_eq!(pasted.len(), 2);
        let pg = page(&d);
        assert_eq!(ids(&pg.children), [&f, &a, &pasted[0], &pasted[1], &b].map(String::clone));
        assert!(matches!(pg.children[2].kind, Kind::Text { .. }));
        assert!(matches!(pg.children[3].kind, Kind::Shape(Shape::Rect { .. })));
        let again =
            d.apply(Command::Paste { above: vec![], page: None, at: None, into: None }).unwrap();
        let pg = page(&d);
        assert_eq!(pg.children.last().unwrap().id, again[1]);
        assert_eq!(ids(children(&pg.children[0])), [again[0].clone()]);
    }
}
