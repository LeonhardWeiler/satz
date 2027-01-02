use super::*;

const PAGE_GAP: f64 = 10.0 * MM;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Deserialize)]
pub struct Caret {
    pub id: String,
    pub range: [usize; 2],
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub text: String,
    pub attrs: Attrs,
    pub fill: Option<Color>,
    pub shading: Option<Color>,
}

pub(super) struct Clip {
    pub(super) id: TreeID,
    pub(super) meta: LoroValue,
    pub(super) text: Vec<TextDelta>,
    pub(super) children: Vec<Clip>,
}

impl Clip {
    pub(super) fn size(&self) -> usize {
        1 + self.children.iter().map(Clip::size).sum::<usize>()
    }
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
                clear(&self.meta(to), TOC)?;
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
        let mut pasted = Vec::new();
        for (i, (clip, _)) in self.clipboard.iter().enumerate() {
            pasted.push((clip, d.paste(clip, page.into(), i).unwrap()));
        }
        d.rethread(&pasted).unwrap();
        d.keep_used(self.clipped.clone()).unwrap();
        for s in d.list::<TextStyle>("textStyles") {
            d.delete_text_style(&s.id).unwrap();
        }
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
        self.clipped = d.palette_entries();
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
            clear(&self.meta(copy), OVERRIDE_OF)?;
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
        self.clipped = self.palette_entries();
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
            clear(&self.meta(copy), OVERRIDE_OF)?;
            clear(&self.meta(copy), CELL)?;
            out.push(copy.to_string());
            pasted.push((clip, copy));
        }
        self.rethread(&pasted)?;
        self.keep_used(self.clipped.clone())?;
        let copies: Vec<TreeID> = pasted.iter().map(|p| p.1).collect();
        if let Some(Caret { id, range }) = into {
            self.edit_text(&id, range, "")?;
            for &copy in copies.iter().rev().filter(|&&c| self.anchoring(c).is_none()) {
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

    fn layer_fill(&self, head: TreeID) -> Option<Color> {
        match &self.json::<Vec<Fill>>(head, "fills")[..] {
            [f] if f.visible && f.kind == FillKind::Solid => Some(f.color.clone()),
            _ => None,
        }
    }

    pub fn copy_text(&self, id: &str, range: [usize; 2]) -> Res<Vec<Run>> {
        let head = self.story(self.node(id)?);
        let t = self.text(head)?;
        check_range(&t, range)?;
        let units: Vec<u16> = t.to_string().encode_utf16().collect();
        let (palette, modes) = (self.palette(), self.active_modes(head));
        let s = Scope { palette: &palette, modes: &modes };
        let own = self.layer_fill(head);
        let mut at = 0;
        let mut out = Vec::new();
        for span in self.story_spans(head)? {
            let (a, b) = (at.max(range[0]), (at + span.len).min(range[1]));
            at += span.len;
            if a >= b {
                continue;
            }
            let text = String::from_utf16_lossy(&units[a..b]).replace(text::ANCHOR, "");
            let mut attrs = Attrs { object: String::new(), ..span.attrs };
            attrs.fill = attrs.fill.or_else(|| own.clone());
            let [fill, shading] =
                [&attrs.fill, &attrs.shading].map(|c| c.as_ref().map(|c| c.resolve(&s)));
            out.push(Run { text, attrs, fill, shading });
        }
        out.retain(|r| !r.text.is_empty());
        Ok(out)
    }

    fn adopt(&self, run: Run) -> Res<(String, serde_json::Map<String, serde_json::Value>)> {
        let Run { text, mut attrs, fill, shading } = run;
        let mode = self.color_mode();
        let color = |linked: Option<Color>, plain: Option<Color>| {
            let known = self.known(&serde_json::json!(linked)).is_ok();
            let c = if known { linked } else { plain }?;
            Some(c.convert(mode).unwrap_or(c))
        };
        attrs.fill = color(attrs.fill, fill);
        attrs.shading = color(attrs.shading, shading);
        if self.find::<TextStyle>("textStyles", &attrs.text_style).is_err() {
            attrs.text_style.clear();
        }
        let boolean = |v: &Variable| v.values.values().all(|v| matches!(v, Value::Boolean(_)));
        if !self.find("variables", &attrs.condition).is_ok_and(|(_, v)| boolean(&v)) {
            attrs.condition.clear();
        }
        let mut props = fields(attrs)?;
        props.remove(anchor::OBJECT);
        self.known(&serde_json::json!(props))?;
        serde_json::from_value::<TextProps>(serde_json::json!(props))?.check()?;
        Ok((story::clean(&text), props))
    }

    pub(super) fn paste_text(&self, id: &str, [a, b]: [usize; 2], runs: Vec<Run>) -> Res<()> {
        let runs = runs.into_iter().map(|r| self.adopt(r)).collect::<Res<Vec<_>>>()?;
        let text: String = runs.iter().map(|r| &*r.0).collect();
        self.edit_text(id, [a, b], &text)?;
        let head = self.story(self.node(id)?);
        if text.is_empty() || self.is_toc(head) {
            return Ok(());
        }
        let id = &head.to_string();
        let t = self.text(head)?;
        let end = a + text.encode_utf16().count();
        let around = story::paragraphs(&t.to_string(), &(a..end));
        let whole = [
            if around.start == a {
                a
            } else {
                text.find('\n').map_or(end, |i| a + story::utf16_of(&text, i + 1))
            },
            if around.end == end {
                end
            } else {
                text.rfind('\n').map_or(a, |i| a + story::utf16_of(&text, i + 1))
            },
        ];
        let kept = if around.start < a { around.start } else { end };
        let mut at = 0;
        let spans = self.story_spans(head)?;
        let kept = spans.into_iter().find(|s| {
            at += s.len;
            at > kept
        });
        let kept = kept.map_or(Ok(serde_json::Map::new()), |s| fields(s.attrs))?;
        for k in STYLED.iter().chain(&PARAGRAPH).chain(&["fill", "textStyle", "condition"]) {
            t.unmark_utf16(a..end, k)?;
        }
        let mut pieces = Vec::new();
        let mut at = a;
        for (text, props) in &runs {
            for p in text.split_inclusive('\n') {
                let r = at..at + p.encode_utf16().count();
                at = r.end;
                let mut want = props.clone();
                if r.start < whole[0] || r.end > whole[1] {
                    want.extend(
                        PARAGRAPH.iter().filter_map(|&k| Some((k.into(), kept.get(k)?.clone()))),
                    );
                }
                pieces.push((r, want));
            }
        }
        for keys in [&["textStyle"][..], &[]] {
            let own = self.layer_fill(head);
            let mut at = 0;
            let mut spans = Vec::new();
            for mut s in self.story_spans(head)? {
                s.attrs.fill = s.attrs.fill.or_else(|| own.clone());
                spans.push((at..at + s.len, fields(s.attrs)?));
                at += s.len;
            }
            for (r, want) in &pieces {
                for (at, has) in &spans {
                    let r = [r.start.max(at.start), r.end.min(at.end)];
                    if r[0] >= r[1] {
                        continue;
                    }
                    let differs = |k: &String, v| {
                        has.get(k) != Some(v) && (keys.is_empty() || keys.contains(&k.as_str()))
                    };
                    let set: serde_json::Map<_, _> = (want.iter())
                        .filter(|(k, v)| differs(k, v))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    if !set.is_empty() {
                        self.format(id, Some(r), &serde_json::from_value(set.into())?)?;
                    }
                }
            }
        }
        Ok(())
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

        let label = fixed_text(&mut d, &p, [0.0, 0.0, 50.0, 50.0]);
        d.apply(Command::Anchor { id: ids[0].clone(), text: label.clone(), at: 0 }).unwrap_err();
        d.apply(Command::Unanchor { id: ids[0].clone() }).unwrap();
        d.apply(Command::Anchor { id: ids[0].clone(), text: label.clone(), at: 0 }).unwrap();
        d.apply(Command::Copy { ids: vec![label, ids[0].clone()] }).unwrap();
        paste(&mut d, None, Some(caret([0, 0]))).unwrap();
        let held = d.own_text(d.node(&t).unwrap()).unwrap().len_utf16();
        assert_eq!(held, 4, "a layer anchored in a pasted text stays there");
    }

    fn paste_text(d: &mut Doc, id: &str, range: [usize; 2], runs: Vec<Run>) {
        d.apply(Command::PasteText { id: id.into(), range, runs }).unwrap();
    }

    #[test]
    fn text_pasted_within_a_document_keeps_its_formatting_and_its_links() {
        let (mut d, _) = empty();
        let t = text(&mut d, "one two");
        let red = swatch(&mut d, "Red", process(0.0, 1.0, 1.0, 0.0), false).unwrap();
        let quote = style(&mut d, "Quote", 20.0);
        let props = TextProps {
            fill: Some(bound(&red, 1.0)),
            text_style: Some(quote.clone()),
            ..TextProps::default()
        };
        format(&mut d, &t, Some([4, 7]), props).unwrap();
        let runs = d.copy_text(&t, [3, 7]).unwrap();
        assert_eq!(runs.iter().map(|r| &*r.text).collect::<Vec<_>>(), [" ", "two"]);
        edit(&mut d, &t, [3, 7], "").unwrap();
        paste_text(&mut d, &t, [0, 0], runs);
        let look = |d: &Doc| lens_and(d, |a| (a.text_style.clone(), a.size, a.fill.clone()));
        assert_eq!(
            look(&d),
            [
                (1, (String::new(), 12.0, None)),
                (3, (quote.clone(), 20.0, Some(bound(&red, 1.0)))),
                (3, (String::new(), 12.0, None)),
            ]
        );
        d.apply(Command::SetTextStyle { id: quote, name: None, grep: None, props: sized(30.0) })
            .unwrap();
        assert_eq!(look(&d)[1].1.1, 30.0);
    }

    #[test]
    fn text_pasted_into_another_document_looks_the_same_without_its_links() {
        let (mut a, _) = empty();
        let t = text(&mut a, "word");
        let red = swatch(&mut a, "Red", Color::Rgb(0xff00_00ff), false).unwrap();
        let quote = style(&mut a, "Quote", 20.0);
        set(
            &mut a,
            &t,
            Props { fills: Some(vec![Fill::solid(bound(&red, 1.0))]), ..Props::default() },
        );
        let props = TextProps { text_style: Some(quote), ..TextProps::default() };
        format(&mut a, &t, None, props).unwrap();
        let runs = a.copy_text(&t, [0, 4]).unwrap();
        let (mut b, _) = empty();
        let t = text(&mut b, "x");
        paste_text(&mut b, &t, [1, 1], runs);
        assert_eq!(
            lens_and(&b, |a| (a.text_style.clone(), a.size, a.fill.clone())),
            [
                (1, (String::new(), 12.0, None)),
                (4, (String::new(), 20.0, Some(Color::Rgb(0xff00_00ff)))),
            ]
        );
    }

    #[test]
    fn only_paragraphs_pasted_whole_bring_their_alignment() {
        let aligned = |t| TextProps { text_align: Some(t), ..TextProps::default() };
        for (content, at, want) in [
            ("ab", 1, vec![(3, TextAlign::Right), (2, TextAlign::Center), (2, TextAlign::Right)]),
            ("ab", 0, vec![(4, TextAlign::Center), (3, TextAlign::Right)]),
            ("ab\n", 3, vec![(3, TextAlign::Right), (5, TextAlign::Center)]),
        ] {
            let (mut d, _) = empty();
            let t = text(&mut d, "x\ny\nz");
            format(&mut d, &t, None, aligned(TextAlign::Center)).unwrap();
            let runs = d.copy_text(&t, [0, 5]).unwrap();
            set_text(&mut d, &t, content);
            format(&mut d, &t, None, aligned(TextAlign::Right)).unwrap();
            paste_text(&mut d, &t, [at, at], runs);
            assert_eq!(lens_and(&d, |a| a.text_align), want, "{content:?} {at}");
        }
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
    fn pasted_layers_bring_back_the_swatches_and_styles_deleted_since_the_copy() {
        let (mut d, p) = empty();
        let red = swatch(&mut d, "Red", process(0.0, 1.0, 1.0, 0.0), false).unwrap();
        let unused = swatch(&mut d, "Grey", process(0.0, 0.0, 0.0, 0.5), false).unwrap();
        let quote = style(&mut d, "Quote", 20.0);
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 50.0, 50.0]);
        let props = Props { fills: Some(vec![Fill::solid(bound(&red, 1.0))]), ..Props::default() };
        d.apply(Command::Set { id: t.clone(), props }).unwrap();
        d.apply(Command::Toc { id: t.clone(), styles: vec![quote.clone()] }).unwrap();
        d.apply(Command::Copy { ids: vec![t] }).unwrap();
        let file = d.save();
        for id in [&red, &unused] {
            d.apply(Command::DeleteSwatch { id: id.clone() }).unwrap();
        }
        d.apply(Command::DeleteTextStyle { id: quote.clone() }).unwrap();
        let (mut placed, _) = empty();
        placed.take_clip(&file).unwrap();
        let (mut other, _) = empty();
        other.take_clip(&d.clip_out()).unwrap();
        for (d, known) in [(&mut d, true), (&mut placed, true), (&mut other, false)] {
            paste(d, None, None).unwrap();
            d.check_refs();
            let s = d.snapshot();
            let swatches: Vec<_> = s.palette.swatches.iter().map(|s| &s.id).collect();
            let styles: Vec<_> = s.palette.text_styles.iter().map(|s| &s.id).collect();
            let want = |id| if known { vec![id] } else { vec![] };
            assert_eq!((swatches, styles), (want(&red), want(&quote)));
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
