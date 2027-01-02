use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flow {
    pub(super) head: TreeID,
    pub(super) story: Rc<Story>,
    pub(super) content: Rc<Story>,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) units: [usize; 2],
    pub(super) rest: Option<usize>,
    pub(super) prev: Option<TreeID>,
    pub(super) next: Option<TreeID>,
    pub(super) overset: Option<usize>,
    pub(super) placed: Rc<text::Placed>,
}

impl Flow {
    pub(super) fn shows(&self, b: &Flow) -> bool {
        Rc::ptr_eq(&self.content, &b.content)
            && Rc::ptr_eq(&self.placed, &b.placed)
            && self.lead() == b.lead()
            && (self.head, self.prev, self.next, self.overset)
                == (b.head, b.prev, b.next, b.overset)
    }

    pub(super) fn lead(&self) -> &str {
        let t = &self.story.text[self.start..];
        &t[..t.char_indices().nth(41).map_or(t.len(), |(i, _)| i)]
    }
}

pub(super) struct Reach {
    pub(super) roots: HashSet<TreeID>,
    texts: HashSet<TreeID>,
    pub(super) heads: HashSet<TreeID>,
}

pub(super) struct Set {
    story: Rc<Story>,
    frames: Vec<(TreeID, [f32; 4], TextFrame)>,
    added: [usize; 2],
    out: Vec<Placing>,
}

pub(super) struct Measured {
    story: Rc<Story>,
    frame: TextFrame,
    w: Option<f32>,
    from: usize,
    size: [f32; 2],
}

struct Tail<'a> {
    old: &'a Set,
    head: Option<(usize, usize)>,
    same: usize,
    q: usize,
    bytes: isize,
    frames: usize,
}

impl<'a> Tail<'a> {
    fn of(
        old: &'a Set,
        text: &str,
        spans: &[Span],
        frames: &[(TreeID, [f32; 4], TextFrame)],
        added: [usize; 2],
    ) -> Option<Tail<'a>> {
        let o = &old.story;
        if old.added != added
            || old.frames.len() != frames.len()
            || spans.iter().chain(&o.spans).any(|s| s.attrs.list == text::List::Number)
        {
            return None;
        }
        let [p, q] = changes::common(&o.text, text);
        let head = o.text[..p].rfind('\n').and_then(|h| {
            let h16 = utf16_of(text, h) + 1;
            let (mut end, mut kept) = (0, 0);
            for (x, y) in o.spans.iter().zip(spans) {
                if end >= h16 {
                    break;
                }
                if x.attrs != y.attrs || (x.len != y.len && end + x.len.min(y.len) < h16) {
                    return None;
                }
                if x.attrs.keep_next {
                    kept = (end + x.len).min(h16 - 1);
                }
                end += x.len;
            }
            (end >= h16).then_some(())?;
            Some((h, byte_of(&o.text, kept).ok()?))
        });
        let same = frames.iter().rev().zip(old.frames.iter().rev());
        Some(Tail {
            old,
            head,
            same: frames.iter().zip(&old.frames).take_while(|(x, y)| x == y).count(),
            q,
            bytes: text.len() as isize - o.text.len() as isize,
            frames: frames.len() - same.take_while(|(x, y)| x == y).count(),
        })
    }

    fn head(&self, j: usize, start: usize) -> Option<&Placing> {
        let (h, kept) = self.head?;
        let p = &self.old.out[j];
        let n = p.2?;
        let t = &self.old.story.text;
        (j < self.same && p.1 == start && n <= h && t[..n].rfind('\n').map_or(0, |b| b + 1) >= kept)
            .then_some(p)
    }

    fn keeps(&self, j: usize, start: usize, text: &str, spans: &[Span]) -> bool {
        fn tail(s: &[Span], from: usize) -> impl Iterator<Item = (usize, &Attrs)> {
            let mut end = 0;
            s.iter().filter_map(move |s| {
                end += s.len;
                (end > from).then(|| (end - from, &s.attrs))
            })
        }
        let (o, at) = (&self.old.story, self.old.out[j].1);
        let Some(nl) = o.text[..at].rfind('\n') else {
            return false;
        };
        let moved = |v: usize| v.wrapping_add_signed(self.bytes);
        j >= self.frames
            && start == moved(at)
            && nl >= o.text.len() - self.q
            && tail(&o.spans, utf16_of(&o.text, nl)).eq(tail(spans, utf16_of(text, moved(nl))))
    }

    fn from(&self, j: usize) -> impl Iterator<Item = Placing> {
        let moved = |v: usize| v.wrapping_add_signed(self.bytes);
        self.old.out[j..].iter().map(move |(f, start, next, placed)| {
            (*f, moved(*start), next.map(moved), placed.clone())
        })
    }
}

pub(super) type Placing = (TreeID, usize, Option<usize>, Rc<text::Placed>);

pub(super) fn span_at(spans: &[Span], at: usize) -> usize {
    let mut end = 0;
    spans
        .iter()
        .take_while(|s| {
            end += s.len;
            end <= at
        })
        .count()
        .min(spans.len() - 1)
}

pub(super) fn set_from(
    text: &str,
    spans: &[Span],
    frame: [f32; 4],
    tf: &TextFrame,
    start: usize,
) -> (text::Placed, Option<usize>) {
    let (placed, rest) = text::set(text, spans, frame, tf, start);
    let k = span_at(spans, utf16_of(text, start));
    (placed.shifted(-(start as isize), -(k as isize)), rest)
}

pub(super) fn part(story: &Story, b: Range<usize>, u: [usize; 2]) -> Story {
    let k = span_at(&story.spans, u[0]);
    let mut start: usize = story.spans[..k].iter().map(|s| s.len).sum();
    let mut spans = Vec::new();
    for (i, s) in story.spans.iter().enumerate().skip(k) {
        if i > k && start >= u[1] {
            break;
        }
        let len = (start + s.len).min(u[1]).saturating_sub(start.max(u[0]));
        spans.push(Span { len, attrs: s.attrs.clone() });
        start += s.len;
    }
    Story { text: story.text[b].into(), spans }
}

pub(super) fn paragraphs(text: &str, r: &Range<usize>) -> Range<usize> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let nl = |c: &u16| *c == '\n' as u16;
    let last = if r.end > r.start { r.end - 1 } else { r.end }.min(units.len());
    let start = units[..r.start.min(units.len())].iter().rposition(nl).map_or(0, |i| i + 1);
    let end = units[last..].iter().position(nl).map_or(units.len(), |i| last + i + 1);
    start..end
}

pub(super) fn byte_of(s: &str, index: usize) -> Res<usize> {
    let mut units = 0;
    for (b, c) in s.char_indices() {
        if units >= index {
            return Ok(b);
        }
        units += c.len_utf16();
    }
    if units >= index { Ok(s.len()) } else { Err(Error::IndexOutsideText) }
}

pub(super) fn check_range(t: &LoroText, [a, b]: [usize; 2]) -> Res<()> {
    let whole = |i| {
        t.convert_pos(i, PosType::Utf16, PosType::Unicode)
            .and_then(|c| t.convert_pos(c, PosType::Unicode, PosType::Utf16))
            == Some(i)
    };
    if a <= b && whole(a) && whole(b) { Ok(()) } else { Err(Error::RangeOutsideText) }
}

pub(super) fn utf16_of(s: &str, byte: usize) -> usize {
    s[..byte.min(s.len())].encode_utf16().count()
}

pub(super) fn clean(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\r' | '\u{b}' | '\u{c}' | '\u{2028}' | '\u{2029}' => Some('\n'),
            '\n' | '\t' | text::PAGE_NUMBER | text::DATE => Some(c),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

impl Doc {
    pub fn add_font(&mut self, bytes: &[u8]) -> Res<Typeface> {
        let face = text::add_font(bytes)?;
        self.relayout(false)?;
        Ok(face)
    }

    pub fn add_patterns(&mut self, lang: &str, bytes: &[u8]) -> Res<()> {
        crate::hyph::add(lang, bytes)?;
        self.relayout(false)
    }

    pub fn remove_font(&mut self, hash: &str) -> Res<()> {
        text::remove_font(hash);
        self.register_fonts();
        self.relayout(true)
    }

    pub fn set_today(&mut self, y: u32, m: u32, d: u32) -> Res<()> {
        if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            return Err(Error::NoDate { y, m, d });
        }
        if self.today.replace([y, m, d]) == [y, m, d] {
            return Ok(());
        }
        self.relayout(true)
    }

    fn relayout(&self, sets: bool) -> Res<()> {
        if sets {
            self.sets.take();
        }
        self.changed.lock().unwrap().take();
        self.invalidate();
        self.finish(vec![], true).map(drop)
    }

    pub(super) fn frame_lines(&self, n: TreeID) -> Res<(Rc<Story>, Vec<text::Line>)> {
        let flows = self.flows();
        let f = flows.get(&n).ok_or(Error::NotText)?;
        Ok((f.story.clone(), f.placed.shifted(f.start as isize, 0).geometry))
    }

    pub(super) fn story_spans(&self, head: TreeID) -> Res<Vec<Span>> {
        let v = serde_json::to_value(self.meta(head).get_deep_value())?;
        let (palette, modes) = (self.palette(), self.active_modes(head));
        Ok(self.spans(head, &v, &Scope { palette: &palette, modes: &modes }))
    }

    pub(super) fn flow(&self, head: TreeID) -> Res<(Rc<Story>, Vec<Placing>)> {
        let mut thread = self.thread(head);
        if !self.pending.borrow().is_empty() {
            let upto =
                thread.iter().rposition(|&f| self.laid(self.root(f))).ok_or(Error::NotText)?;
            thread.truncate(upto + 1);
        }
        let whole = self.next_of(*thread.last().ok_or(Error::NotText)?).is_none();
        let text = self.own_text(head)?.to_string();
        let spans = self.story_spans(head)?;
        let frames: Vec<_> = thread
            .into_iter()
            .map(|f| (f, self.bounds(f).map(|v| v as f32), self.text_frame_of(f)))
            .collect();
        let added = [text::fonts_added(), crate::hyph::loaded()];
        let place = |t: &str, spans: &[Span], out: &mut Vec<Placing>, upto: usize| {
            let mut from = out.last().map_or(Some(0), |p| p.2);
            for (f, frame, tf) in &frames[out.len()..upto] {
                let start = from.unwrap_or(t.len());
                let (placed, rest) = set_from(t, spans, *frame, tf, start);
                let next = from.and(rest);
                out.push((*f, start, next, Rc::new(placed)));
                from = next;
            }
        };
        let set = |t: &str, spans: &[Span], old: Option<&Set>, upto: usize| {
            let tail = old
                .filter(|_| whole && upto == frames.len())
                .and_then(|o| Tail::of(o, t, spans, &frames, added));
            let mut out = Vec::new();
            let mut from = Some(0);
            if let Some(tail) = &tail {
                for j in 0..frames.len() {
                    if let Some(p) = from.and_then(|s| tail.head(j, s)) {
                        out.push(p.clone());
                        from = p.2;
                        continue;
                    }
                    if let Some(start) = from
                        && tail.keeps(j, start, t, spans)
                    {
                        out.extend(tail.from(j));
                        return out;
                    }
                    place(t, spans, &mut out, j + 1);
                    from = out[j].2;
                }
                return out;
            }
            place(t, spans, &mut out, upto);
            out
        };
        let kept = self.sets.borrow().get(&head).is_some_and(|s| {
            s.story.text == text
                && s.story.spans == spans
                && s.added == added
                && frames.starts_with(&s.frames)
        });
        if kept {
            let mut sets = self.sets.borrow_mut();
            let s = sets.get_mut(&head).unwrap();
            debug_assert_eq!(
                s.out,
                set(&text, &spans, None, s.out.len()),
                "a story set from the same inputs changed"
            );
            if s.frames.len() < frames.len() {
                place(&text, &spans, &mut s.out, frames.len());
                s.frames = frames;
            }
            return Ok((s.story.clone(), s.out.clone()));
        }
        let out = set(&text, &spans, self.sets.borrow().get(&head), frames.len());
        debug_assert!(
            out == set(&text, &spans, None, frames.len()),
            "a story set on from its last setting differs from one set anew"
        );
        let story = Rc::new(Story { text, spans });
        let s = Set { story: story.clone(), frames, added, out: out.clone() };
        self.sets.borrow_mut().insert(head, s);
        Ok((story, out))
    }

    pub fn frame_range(&self, id: &str) -> Res<[usize; 2]> {
        let flows = self.flows();
        Ok(flows.get(&self.node(id)?).ok_or(Error::NotText)?.units)
    }

    pub(super) fn holding(&self, n: TreeID, at: usize) -> Res<TreeID> {
        let flows = self.flows();
        let mut f = flows.get(&n).ok_or(Error::NotText)?.head;
        let mut holder = f;
        while let Some(flow) = flows.get(&f) {
            let Some(next) = flow.next.filter(|_| flow.rest.is_some()) else {
                break;
            };
            if flows[&next].start <= at {
                holder = next;
            }
            f = next;
        }
        Ok(holder)
    }

    fn byte_at(&self, id: &str, index: usize) -> Res<(TreeID, usize)> {
        let n = self.node(id)?;
        Ok((n, byte_of(&self.text(n)?.to_string(), index)?))
    }

    pub fn text_frame(&self, id: &str, index: usize) -> Res<String> {
        let (n, at) = self.byte_at(id, index)?;
        Ok(self.holding(n, at)?.to_string())
    }

    pub fn caret(&self, id: &str, index: usize) -> Res<[f64; 3]> {
        let (n, at) = self.byte_at(id, index)?;
        let (story, lines) = self.frame_lines(self.holding(n, at)?)?;
        Ok(text::caret(&story.text, &lines, at).map(f64::from))
    }

    pub fn text_index(&self, id: &str, x: f64, y: f64) -> Res<usize> {
        let n = self.node(id)?;
        let (story, lines) = self.frame_lines(n)?;
        let at = if lines.is_empty() {
            self.flows()[&n].start
        } else {
            text::index_at(&lines, x as f32, y as f32)
        };
        Ok(utf16_of(&story.text, at))
    }

    pub fn text_line(&self, id: &str, index: usize) -> Res<[usize; 2]> {
        let (n, at) = self.byte_at(id, index)?;
        let (story, lines) = self.frame_lines(self.holding(n, at)?)?;
        Ok(match lines.get(text::line_of(&lines, at)) {
            Some(l) => [l.start, l.end].map(|b| utf16_of(&story.text, b)),
            None => [index; 2],
        })
    }

    pub fn text_overlay(
        &self,
        id: &str,
        anchor: usize,
        focus: usize,
        caret_width: f32,
        page: &str,
    ) -> Res<Vec<Op>> {
        let n = self.node(id)?;
        let page = self.sheet(page)?;
        let t = self.text(n)?.to_string();
        let [a, b] = [anchor.min(focus), anchor.max(focus)].map(|i| byte_of(&t, i));
        let (a, b) = (a?, b?);
        let solid = |color| Paint::Solid { color, ink: Ink::Rgb, overprint: false };
        if a == b {
            let f = self.holding(n, a)?;
            if self.root(f) != page {
                return Ok(Vec::new());
            }
            let (story, lines) = self.frame_lines(f)?;
            let [x, top, bottom] = text::caret(&story.text, &lines, a);
            return Ok(self.turned(
                f,
                vec![Op::FillPath {
                    paint: solid([0.0, 0.0, 0.0, 1.0]),
                    path: rect(x - caret_width / 2.0, top, caret_width, bottom - top),
                }],
            ));
        }
        let mut ops = Vec::new();
        for f in self.thread(self.story(n)) {
            if self.root(f) != page {
                continue;
            }
            let (story, lines) = self.frame_lines(f)?;
            let t = &story.text;
            ops.extend(
                self.turned(
                    f,
                    lines
                        .iter()
                        .filter(|l| a <= l.end && b > l.start || a == l.start && b >= l.start)
                        .map(|l| {
                            let x0 = text::x_at(t, l, a.max(l.start));
                            let mut x1 = text::x_at(t, l, b.min(l.end));
                            if b > l.end {
                                x1 = x1.max(x0 + (l.bottom - l.top) / 4.0);
                            }
                            Op::FillPath {
                                paint: solid(SELECTION),
                                path: rect(x0, l.top, x1 - x0, l.bottom - l.top),
                            }
                        })
                        .collect(),
                ),
            );
        }
        Ok(ops)
    }

    fn turned(&self, id: TreeID, ops: Vec<Op>) -> Vec<Op> {
        let transform = self.turn(id).map(|v| v as f32);
        if transform == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] {
            return ops;
        }
        [vec![Op::PushTransform { transform }], ops, vec![Op::PopTransform]].concat()
    }

    pub(super) fn own_text(&self, id: TreeID) -> Res<LoroText> {
        container(&self.meta(id), "text").and_then(|c| c.into_text().ok()).ok_or(Error::NotText)
    }

    pub(super) fn next_of(&self, id: TreeID) -> Option<TreeID> {
        self.linked(id).filter(|&n| self.prev_of(n) == Some(id))
    }

    fn linked(&self, id: TreeID) -> Option<TreeID> {
        let v = value(&self.meta(id), NEXT)?.into_string().ok()?;
        let n = self.node(&v).ok()?;
        (n != id && self.kind(n) == Some(NodeKind::Text)).then_some(n)
    }

    pub(super) fn prev_of(&self, id: TreeID) -> Option<TreeID> {
        if let Some(prevs) = &*self.prevs.borrow() {
            return prevs.get(&id).copied();
        }
        let prevs = self.links();
        let prev = prevs.get(&id).copied();
        *self.prevs.borrow_mut() = Some(Rc::new(prevs));
        prev
    }

    pub(super) fn links(&self) -> HashMap<TreeID, TreeID> {
        let mut prevs: HashMap<TreeID, TreeID> = HashMap::new();
        let mut texts = self.texts(&self.tree.roots());
        texts.sort_unstable();
        for &n in &texts {
            if let Some(x) = self.linked(n) {
                prevs.entry(x).or_insert(n);
            }
        }
        let mut seen = HashSet::new();
        for n in texts {
            let mut at = n;
            while seen.insert(at)
                && let Some(&p) = prevs.get(&at)
            {
                at = p;
                if at == n {
                    prevs.remove(&n);
                }
            }
        }
        prevs
    }

    pub(super) fn check_links(&self) {
        let Some(prevs) = self.prevs.borrow().clone() else {
            return;
        };
        let nodes = self.changed.lock().unwrap().clone();
        let kept = nodes.is_some_and(|nodes| {
            nodes.iter().all(|&n| {
                let shown = self.on_sheet(n);
                let next = self.linked(n).filter(|_| shown);
                let was: Vec<_> = prevs.iter().filter(|e| *e.1 == n).map(|e| *e.0).collect();
                was == next.into_iter().collect::<Vec<_>>()
                    && prevs.get(&n).is_none_or(|&p| shown && self.linked(p) == Some(n))
            })
        });
        if !kept {
            self.prevs.take();
        }
    }

    pub(super) fn set_next(&self, id: TreeID, to: Option<TreeID>) -> Res<()> {
        self.prevs.take();
        self.tocs.take();
        match to {
            Some(t) => self.meta(id).insert(NEXT, t.to_string()),
            None => clear(&self.meta(id), NEXT),
        }
        .map_err(err)
    }

    pub(super) fn story(&self, id: TreeID) -> TreeID {
        let mut head = id;
        let mut seen = HashSet::from([id]);
        while let Some(p) = self.prev_of(head).filter(|&p| seen.insert(p)) {
            head = p;
        }
        head
    }

    pub(super) fn thread(&self, head: TreeID) -> Vec<TreeID> {
        let mut out = vec![head];
        while let Some(n) = self.next_of(*out.last().unwrap()).filter(|n| !out.contains(n)) {
            out.push(n);
        }
        out
    }

    pub(super) fn unlink_all(&self, id: TreeID) -> Res<()> {
        let mut all = Vec::new();
        self.walk(id, &mut all);
        for n in all.into_iter().filter(|&n| self.kind(n) == Some(NodeKind::Text)) {
            let next = self.next_of(n);
            match (self.prev_of(n), next) {
                (Some(p), x) => self.set_next(p, x)?,
                (None, Some(x)) => self.move_story(n, x)?,
                (None, None) => {}
            }
            if next.is_some() {
                self.set_next(n, None)?;
            }
        }
        Ok(())
    }

    fn move_story(&self, n: TreeID, x: TreeID) -> Res<()> {
        let delta = self.own_text(n)?.to_delta();
        let t = self.meta(x).insert_container("text", LoroText::new())?;
        t.apply_delta(&delta)?;
        let (from, to) = (self.meta(n), self.meta(x));
        for k in STORY {
            match value(&from, k) {
                Some(v) => to.insert(k, v)?,
                None => clear(&to, k)?,
            }
        }
        let mut b = self.bindings(x);
        let own = b.clone();
        b.extend(self.bindings(n).into_iter().filter(|(k, _)| k == "size" || k == "font"));
        if b != own {
            to.insert(BINDINGS, loro(b)?)?;
        }
        Ok(())
    }

    pub(super) fn text(&self, id: TreeID) -> Res<LoroText> {
        self.own_text(self.story(id))
    }

    pub(super) fn detach(
        &self,
        id: TreeID,
        range: Option<&Range<usize>>,
        only: impl Fn(&str) -> bool,
    ) -> Res<()> {
        let t = self.text(id)?;
        let m = self.meta(id);
        let palette = self.palette();
        let modes = self.active_modes(id);
        let s = Scope { palette: &palette, modes: &modes };
        let find = |id: &str| palette.text_styles.iter().find(|t| t.id == id && only(id));
        let own = value(&m, "textStyle")
            .and_then(|v| v.into_string().ok())
            .map_or_default(|s| s.to_string());
        if range.is_none()
            && let Some(st) = find(&own)
        {
            for (k, v) in st.values(&s) {
                m.insert(&k, loro(v)?)?;
            }
            m.insert("textStyle", "")?;
        }
        let r = range.cloned().unwrap_or(0..t.len_utf16());
        let mut at = 0;
        for d in t.to_delta() {
            let TextDelta::Insert { insert, attributes } = d else {
                continue;
            };
            let (a, b) = (at, at + insert.encode_utf16().count());
            at = b;
            let (lo, hi) = (a.max(r.start), b.min(r.end));
            if lo >= hi {
                continue;
            }
            let marks = attributes.unwrap_or_default();
            let mine = match marks.get("textStyle") {
                Some(LoroValue::String(s)) => s.to_string(),
                _ if range.is_some() => own.clone(),
                _ => continue,
            };
            let Some(st) = find(&mine) else { continue };
            for (k, v) in st.values(&s) {
                if !marks.contains_key(&k) {
                    t.mark_utf16(lo..hi, &k, loro(v)?)?;
                }
            }
            t.mark_utf16(lo..hi, "textStyle", "")?;
        }
        Ok(())
    }

    pub(super) fn put_text_style(&self, i: Option<usize>, s: TextStyle) -> Res<()> {
        let taken =
            self.list::<TextStyle>("textStyles").iter().any(|o| o.id != s.id && o.name == s.name);
        if taken {
            return Err(Error::TextStyleExists { name: s.name });
        }
        self.put("textStyles", i, s)
    }

    pub(super) fn fit(&self, id: TreeID) -> Res<()> {
        let Sizing { horizontal, vertical } = self.layout(id).sizing;
        if vertical != Size::Hug || self.next_of(id).is_some() {
            return Ok(());
        }
        let old = self.bounds(id);
        let [x, y, w, _] = old;
        let auto_width = horizontal == Size::Hug;
        let [nw, nh] = self.measured(id, (!auto_width).then_some(w as f32))?;
        let h = f64::from(nh).max(self.text_frame_of(id).min_height);
        let new = [x, y, if auto_width { nw.into() } else { w }, h];
        if new != old {
            self.set_frame(id, new)?;
        }
        Ok(())
    }

    pub(super) fn natural(&self, id: TreeID, w: f64) -> Res<f64> {
        let h = self.measured(id, Some(w as f32))?[1];
        Ok(f64::from(h).max(self.text_frame_of(id).min_height))
    }

    fn measured(&self, id: TreeID, fw: Option<f32>) -> Res<[f32; 2]> {
        let (story, flows) = self.flow(self.story(id))?;
        let from = flows.iter().find(|f| f.0 == id).map_or(0, |f| f.1);
        let tf = self.text_frame_of(id);
        let kept = self.fits.borrow().get(&id).and_then(|f| {
            (Rc::ptr_eq(&f.story, &story) && f.frame == tf && f.w == fw && f.from == from)
                .then_some(f.size)
        });
        let measure = || text::measure(&story.text, &story.spans, &tf, fw, from);
        Ok(if let Some(size) = kept {
            debug_assert_eq!(size, measure(), "a kept fit differs from one measured again");
            size
        } else {
            let size = measure();
            let fit = Measured { story: story.clone(), frame: tf.clone(), w: fw, from, size };
            self.fits.borrow_mut().insert(id, fit);
            size
        })
    }

    pub(super) fn flows(&self) -> Rc<HashMap<TreeID, Flow>> {
        match &*self.flows.borrow() {
            Some(f) => f.clone(),
            None => Rc::new(self.flow_all(None)),
        }
    }

    pub(super) fn reach(&self) -> Option<Reach> {
        let nodes = self.changed.lock().unwrap().clone()?;
        let (old, _) = &*self.sheets.borrow();
        let mut roots: HashSet<TreeID> = nodes.iter().map(|&n| self.root(n)).collect();
        let mut todo = self.texts(&roots.iter().copied().collect::<Vec<_>>());
        todo.retain(|&t| self.reflows(t, &nodes, old));
        todo.extend(nodes.iter().filter(|n| old.contains_key(n)));
        for &n in nodes.iter().filter(|&&n| value(&self.meta(n), ANCHORED).is_some()) {
            todo.extend(self.texts(&[self.root(n)]));
        }
        for &n in nodes.iter().filter(|&&n| !self.is_sheet(self.root(n))) {
            let mut under = Vec::new();
            self.walk(n, &mut under);
            todo.extend(under.into_iter().filter(|t| old.contains_key(t)));
        }
        let mut texts = HashSet::new();
        let mut heads = HashSet::new();
        let mut walked = HashSet::new();
        let mut head_of = HashMap::new();
        while let Some(n) = todo.pop() {
            if !texts.insert(n) {
                continue;
            }
            let mut f = old.get(&n).map(|f| f.head).filter(|&h| walked.insert(h));
            while let Some(x) = f {
                todo.push(x);
                f = old.get(&x).and_then(|f| f.next);
            }
            let head = head_of.get(&n).copied().unwrap_or_else(|| self.story(n));
            if self.tree.contains(head) && self.on_sheet(head) && heads.insert(head) {
                let thread = self.thread(head);
                head_of.extend(thread.iter().map(|&f| (f, head)));
                roots.insert(self.root(*thread.last().unwrap()));
                todo.extend(thread);
            }
        }
        Some(Reach { roots, texts, heads })
    }

    fn reflows(&self, n: TreeID, nodes: &HashSet<TreeID>, old: &HashMap<TreeID, Flow>) -> bool {
        let mut a = n;
        while !nodes.contains(&a) {
            let Some(TreeParentId::Node(p)) = self.tree.parent(a) else {
                let sets = self.sets.borrow();
                let Some((flow, set)) = old.get(&n).and_then(|f| Some((f, sets.get(&f.head)?)))
                else {
                    return true;
                };
                return set.frames.iter().zip(&set.out).find(|(f, _)| f.0 == n).is_none_or(
                    |((_, b, f), out)| {
                        !Rc::ptr_eq(&out.3, &flow.placed)
                            || *b != self.bounds(n).map(|v| v as f32)
                            || *f != self.text_frame_of(n)
                    },
                );
            };
            a = p;
        }
        true
    }

    pub(super) fn is_sheet(&self, r: TreeID) -> bool {
        matches!(self.kind(r), Some(NodeKind::Page | NodeKind::Master))
    }

    pub(super) fn on_sheet(&self, text: TreeID) -> bool {
        self.kind(text) == Some(NodeKind::Text) && self.is_sheet(self.root(text))
    }

    pub(super) fn heads(&self) -> HashSet<TreeID> {
        (self.texts(&self.tree.roots()).into_iter())
            .filter(|&n| self.prev_of(n).is_none())
            .collect()
    }

    fn texts(&self, roots: &[TreeID]) -> Vec<TreeID> {
        let mut all = Vec::new();
        for &r in roots.iter().filter(|&&r| self.is_sheet(r)) {
            self.walk(r, &mut all);
        }
        all.retain(|&n| self.kind(n) == Some(NodeKind::Text));
        all
    }

    pub(super) fn flow_all(&self, reach: Option<&Reach>) -> HashMap<TreeID, Flow> {
        let mut out = HashMap::new();
        let mut gone = HashMap::new();
        let heads = if let Some(r) = reach {
            self.flows.take();
            let old = std::mem::take(&mut self.sheets.borrow_mut().0);
            out = Rc::try_unwrap(old).unwrap_or_else(|o| (*o).clone());
            gone = (r.texts.iter()).filter_map(|t| Some((*t, out.remove(t)?))).collect();
            self.sets.borrow_mut().retain(|h, _| r.heads.contains(h) || !r.texts.contains(h));
            r.heads.clone()
        } else {
            let heads = self.heads();
            self.sets.borrow_mut().retain(|h, _| heads.contains(h));
            heads
        };
        let sheets = self.sheets.borrow();
        let mut reflowed = HashSet::new();
        for head in heads {
            let Ok((story, frames)) = self.flow(head) else {
                continue;
            };
            let mut at = (0, 0);
            let mut units = |b: usize| {
                at = (b, at.1 + story.text[at.0..b].encode_utf16().count());
                at.1
            };
            for (i, (f, start, next, placed)) in frames.iter().enumerate() {
                let end = next.unwrap_or(story.text.len());
                let units = [units(*start), units(end)];
                let was = gone.get(f).or_else(|| sheets.0.get(f));
                let content = match was {
                    Some(o) if Rc::ptr_eq(&o.placed, placed) => o.content.clone(),
                    _ => Rc::new(part(&story, *start..end, units)),
                };
                debug_assert_eq!(*content, part(&story, *start..end, units));
                let flow = Flow {
                    head,
                    story: story.clone(),
                    content,
                    start: *start,
                    end,
                    units,
                    rest: *next,
                    prev: i.checked_sub(1).map(|j| frames[j].0),
                    next: frames.get(i + 1).map(|n| n.0).or_else(|| self.next_of(*f)),
                    overset: (i + 1 == frames.len() && self.next_of(*f).is_none())
                        .then_some(*next)
                        .flatten()
                        .map(|n| story.text[n..].split_whitespace().count()),
                    placed: placed.clone(),
                };
                if !was.is_some_and(|w| w.shows(&flow)) {
                    reflowed.insert(*f);
                }
                out.insert(*f, flow);
            }
        }
        if reach.is_some() {
            self.reflowed.replace(Some(reflowed));
        }
        out
    }

    pub(super) fn set_text(&self, id: &str, text: &str) -> Res<Vec<String>> {
        let n = self.story(self.node(id)?);
        let t = self.text(n)?;
        if !self.is_toc(n) {
            t.update(text, UpdateOptions::default()).map_err(|e| err(format!("{e:?}")))?;
        }
        Ok(vec![])
    }

    pub(super) fn edit_text(&self, id: &str, range: [usize; 2], text: &str) -> Res<Vec<String>> {
        let [a, b] = range;
        let n = self.story(self.node(id)?);
        let t = self.text(n)?;
        check_range(&t, range)?;
        if self.is_toc(n) {
            return Ok(vec![]);
        }
        if b > a {
            t.delete_utf16(a, b - a)?;
        }
        if !text.is_empty() {
            t.insert_utf16(a, text)?;
        }
        Ok(vec![])
    }

    pub(super) fn replace_all(&self, ranges: &[Caret], text: &str) -> Res<Vec<String>> {
        let mut edits = Vec::new();
        for c in ranges {
            let n = self.story(self.node(&c.id)?);
            let [a, b] = c.range;
            check_range(&self.text(n)?, c.range)?;
            edits.push((n, a, b, &c.id));
        }
        edits.sort_by(|x, y| (x.0, y.1).cmp(&(y.0, x.1)));
        if edits.windows(2).any(|w| w[0].0 == w[1].0 && w[1].2 > w[0].1) {
            return Err(Error::RangeOutsideText);
        }
        for (_, a, b, id) in edits {
            self.edit_text(id, [a, b], text)?;
        }
        Ok(vec![])
    }

    fn scaled(&self, n: TreeID, by: f64) -> Res<Vec<(Option<[usize; 2]>, TextProps)>> {
        let head = self.story(n);
        self.text(head)?;
        if !(by > 0.0 && by.is_finite()) {
            return Err(Error::ScaleNotPositive);
        }
        let snap = self.snapshot();
        let story = snap.stories.get(&head).ok_or(Error::NoStory)?;
        let mut at = 0;
        let spans = story.spans.iter().map(|s| {
            at += s.len;
            let props = TextProps {
                size: Some(s.attrs.size * by),
                line_height: Some(s.attrs.line_height * by),
                paragraph_spacing: Some(s.attrs.paragraph_spacing * by),
                paragraph_indent: Some(s.attrs.paragraph_indent * by),
                indent_left: Some(s.attrs.indent_left * by),
                indent_right: Some(s.attrs.indent_right * by),
                space_before: Some(s.attrs.space_before * by),
                baseline_shift: Some(s.attrs.baseline_shift * by),
                tabs: (!s.attrs.tabs.is_empty()).then(|| {
                    let scaled = |t: &text::Tab| text::Tab { at: t.at * by, ..t.clone() };
                    s.attrs.tabs.iter().map(scaled).collect()
                }),
                ..TextProps::default()
            };
            props.check()?;
            Ok(((!story.text.is_empty()).then_some([at - s.len, at]), props))
        });
        spans.collect()
    }

    pub(super) fn check_scale(&self, n: TreeID, by: f64) -> Res<()> {
        self.scaled(n, by).map(|_| ())
    }

    pub(super) fn scale_text(&self, n: TreeID, by: f64) -> Res<()> {
        for (range, props) in self.scaled(n, by)?.into_iter().filter(|_| by != 1.0) {
            self.format(&self.story(n).to_string(), range, &props)?;
        }
        Ok(())
    }

    pub(super) fn format(
        &self,
        id: &str,
        range: Option<[usize; 2]>,
        props: &TextProps,
    ) -> Res<Vec<String>> {
        let n = self.story(self.node(id)?);
        let t = self.text(n)?;
        props.check()?;
        self.known(&serde_json::to_value(props)?)?;
        let len = t.len_utf16();
        if let Some(r) = range {
            check_range(&t, r)?;
        }
        let range = range.map(|[a, b]| a..b);
        if let Some(s) = props.text_style.as_deref().filter(|s| !s.is_empty()) {
            self.find::<TextStyle>("textStyles", s)?;
        }
        if let Some(c) = props.condition.as_deref().filter(|c| !c.is_empty()) {
            let (_, v) = self.find::<Variable>("variables", c)?;
            if !v.values.values().all(|v| matches!(v, Value::Boolean(_))) {
                return Err(Error::ConditionNotBoolean);
            }
        }
        let set: Vec<_> =
            fields(props)?.into_iter().filter(|(k, v)| !v.is_null() || k == "shading").collect();
        let text = t.to_string();
        let m = self.meta(n);
        let styled = value(&m, "textStyle").is_some_and(|v| v.as_string().is_some_and(|s| !s.is_empty()))
            || t.to_delta().iter().any(|d| {
                matches!(d, TextDelta::Insert { attributes: Some(a), .. } if a.get("textStyle").is_some_and(|v| v.as_string().is_some_and(|s| !s.is_empty())))
            });
        for (k, v) in &set {
            let cleared: &[&str] = if k == "textStyle" { &STYLED } else { &[] };
            let r = match &range {
                Some(r) if PARAGRAPH.contains(&k.as_str()) => Some(paragraphs(&text, r)),
                r => r.clone(),
            };
            match r {
                Some(r) if r.is_empty() => {}
                Some(r) if v.is_null() => {
                    if let Some(own) = value(&m, k).filter(|v| !v.is_null()) {
                        let mut at = 0;
                        for d in t.to_delta() {
                            let TextDelta::Insert { insert, attributes } = d else {
                                continue;
                            };
                            let end = at + insert.encode_utf16().count();
                            if !attributes.is_some_and(|a| a.contains_key(k)) {
                                t.mark_utf16(at..end, k, own.clone())?;
                            }
                            at = end;
                        }
                        m.insert(k, LoroValue::Null)?;
                    }
                    t.unmark_utf16(r, k)?;
                }
                Some(r) => {
                    t.mark_utf16(r.clone(), k, loro(v)?)?;
                    for c in cleared {
                        t.unmark_utf16(r.clone(), c)?;
                    }
                }
                None => {
                    if k == "fill" {
                        let c = props.fill.clone().unwrap();
                        m.insert("fills", loro(vec![Fill::solid(c)])?)?;
                    } else {
                        m.insert(k, loro(v)?)?;
                    }
                    if len > 0 && styled && STYLED.contains(&k.as_str()) {
                        t.mark_utf16(0..len, k, loro(v)?)?;
                        continue;
                    }
                    for c in [k.as_str()].iter().chain(cleared) {
                        if len > 0 {
                            t.unmark_utf16(0..len, c)?;
                        }
                    }
                }
            }
        }
        if range.is_none() {
            self.unbind(n, |p| set.iter().any(|(k, _)| k == p))?;
        }
        Ok(vec![])
    }

    pub(super) fn add_text_style(&self, name: String, props: TextProps) -> Res<Vec<String>> {
        self.known(&serde_json::to_value(&props)?)?;
        let id = self.new_id();
        let mut s = TextStyle {
            id: id.clone(),
            name,
            attrs: Attrs::default(),
            bindings: BTreeMap::new(),
            grep: vec![],
        };
        restyle(&mut s, props)?;
        self.put_text_style(None, s)?;
        Ok(vec![id])
    }

    pub(super) fn set_text_style(
        &self,
        id: &str,
        name: Option<String>,
        grep: Option<Vec<Grep>>,
        props: TextProps,
    ) -> Res<Vec<String>> {
        let (i, mut s) = self.find::<TextStyle>("textStyles", id)?;
        self.known(&serde_json::to_value(&props)?)?;
        for g in grep.iter().flatten() {
            if g.pattern.is_empty() || regex::Regex::new(&g.pattern).is_err() {
                return Err(Error::NotARegex { pattern: g.pattern.clone() });
            }
            if g.style == id {
                return Err(Error::GrepSetsStyle);
            }
            self.find::<TextStyle>("textStyles", &g.style)?;
        }
        s.name = name.unwrap_or(s.name);
        s.grep = grep.unwrap_or(s.grep);
        restyle(&mut s, props)?;
        self.put_text_style(Some(i), s)?;
        Ok(vec![])
    }

    pub(super) fn delete_text_style(&self, id: &str) -> Res<Vec<String>> {
        let (i, _) = self.find::<TextStyle>("textStyles", id)?;
        self.each(|n, _| {
            let mut toc: Vec<String> = self.json(n, TOC);
            if toc.iter().any(|s| s == id) {
                toc.retain(|s| s != id);
                if toc.is_empty() {
                    clear(&self.meta(n), TOC)
                } else {
                    self.meta(n).insert(TOC, loro(&toc)?)
                }?;
            }
            match self.kind(n) {
                Some(NodeKind::Text) if self.story(n) == n => self.detach(n, None, |s| s == id),
                _ if value(&self.meta(n), "textStyle") == Some(id.into()) => {
                    self.meta(n).insert("textStyle", "").map_err(err)
                }
                _ => Ok(()),
            }
        })?;
        for (j, mut s) in self.list::<TextStyle>("textStyles").into_iter().enumerate() {
            if s.grep.iter().any(|g| g.style == id) {
                s.grep.retain(|g| g.style != id);
                self.put("textStyles", Some(j), s)?;
            }
        }
        self.doc.get_list("textStyles").delete(i, 1)?;
        Ok(vec![])
    }

    pub fn threadable(&self, from: &str, to: &str) -> Res<(TreeID, TreeID)> {
        let (a, b) = (self.node(from)?, self.node(to)?);
        if self.kind(a) != Some(NodeKind::Text) || self.kind(b) != Some(NodeKind::Text) {
            return Err(Error::ThreadNotText);
        }
        if a == b || self.next_of(b).is_some() || self.prev_of(b).is_some() {
            return Err(Error::Threaded);
        }
        let (ra, rb) = (self.root(a), self.root(b));
        if ra != rb
            && (self.kind(ra) != Some(NodeKind::Page) || self.kind(rb) != Some(NodeKind::Page))
        {
            return Err(Error::ThreadAcross);
        }
        Ok((a, b))
    }

    pub(super) fn thread_after(&self, from: &str, to: &str) -> Res<Vec<String>> {
        let (a, b) = self.threadable(from, to)?;
        self.link(a, b, false)
    }

    pub(super) fn thread_before(&self, id: &str, to: &str) -> Res<Vec<String>> {
        let (a, b) = self.threadable(id, to)?;
        match self.prev_of(a) {
            Some(p) => self.link(p, b, false),
            None => self.link(a, b, true),
        }
    }

    fn link(&self, a: TreeID, b: TreeID, head: bool) -> Res<Vec<String>> {
        let own = self.own_text(b)?;
        if own.len_utf16() > 0 {
            let story = self.text(a)?;
            let at = if head { 0 } else { story.len_utf16() };
            story.insert_utf16(at, "\n")?;
            let mut delta = if head {
                vec![]
            } else {
                vec![TextDelta::Retain { retain: story.len_unicode(), attributes: None }]
            };
            delta.extend(own.to_delta());
            story.apply_delta(&delta)?;
            own.delete_utf16(0, own.len_utf16())?;
        }
        let fills = value(&self.meta(self.story(a)), "fills");
        if head {
            self.move_story(a, b)?;
            let t = self.own_text(a)?;
            t.delete_utf16(0, t.len_utf16())?;
            self.set_next(b, Some(a))?;
        } else {
            if let Some(c) = self.next_of(a) {
                self.set_next(b, Some(c))?;
            }
            self.set_next(a, Some(b))?;
        }
        if let Some(f) = fills {
            self.meta(b).insert("fills", f)?;
        }
        clear(&self.meta(if head { a } else { b }), TOC)?;
        for f in [a, b] {
            let old = self.layout(f).sizing;
            let last = self.next_of(f).is_none();
            let sizing = Sizing {
                horizontal: match old.horizontal {
                    Size::Hug => Size::Fixed,
                    s => s,
                },
                vertical: match old.vertical {
                    Size::Hug if !last || old.horizontal == Size::Hug => Size::Fixed,
                    s => s,
                },
            };
            if sizing != old {
                self.meta(f).insert(SIZING, loro(sizing)?)?;
            }
        }
        Ok(vec![])
    }

    pub(super) fn unthread(&self, id: &str) -> Res<Vec<String>> {
        let a = self.node(id)?;
        if self.next_of(a).is_some() {
            self.set_next(a, None)?;
        }
        Ok(vec![])
    }
}

fn restyle(s: &mut TextStyle, props: TextProps) -> Res<()> {
    props.check()?;
    let mut attrs = serde_json::to_value(&s.attrs)?;
    for (k, v) in fields(props)?.into_iter().filter(|(_, v)| !v.is_null()) {
        if !STYLED.contains(&k.as_str()) {
            return Err(Error::NotInTextStyle { key: k });
        }
        s.bindings.remove(&k);
        attrs[&k] = v;
    }
    s.attrs = serde_json::from_value(attrs)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::tests::*;

    #[test]
    fn the_kept_flows_are_those_set_afresh() {
        random_commands(2, 300, |d| {
            let kept = d.sets.take();
            let fresh = d.flow_all(None);
            d.sets.replace(kept);
            assert_eq!(*d.flows(), fresh);
        });
    }

    #[test]
    fn patterns_that_arrive_late_set_the_text_again() {
        crate::hyph::forget(Lang::De);
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 60.0, 300.0]);
        let words = "Donaudampfschifffahrtsgesellschaft Eingabeaufforderung";
        d.apply(Command::SetText { id: t.clone(), text: words.into() }).unwrap();
        let narrow =
            Command::SetFrame { id: t.clone(), x: 0.0, y: 0.0, w: 80.0, h: 300.0, crop: false };
        d.apply(narrow).unwrap();
        let german =
            TextProps { hyphenate: Some(true), lang: Some(Lang::De), ..TextProps::default() };
        format(&mut d, &t, None, german).unwrap();
        let before = d.render(&p);
        assert_eq!(crate::hyph::wanted(), ["de"]);
        d.add_patterns("de", include_bytes!("../../../web/src/hyph/de.bin")).unwrap();
        assert_eq!(crate::hyph::wanted(), [] as [&str; 0]);
        assert_ne!(d.render(&p), before);
        assert_eq!(d.render(&p), Doc::load(&d.save()).unwrap().render(&p));
        set_text(&mut d, &t, "x");
        d.apply(Command::Undo).unwrap();
        assert_eq!(d.own_text(d.node(&t).unwrap()).unwrap().to_string(), words);
    }

    #[test]
    fn deleting_a_frame_drops_the_flows_of_the_text_in_it() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 90.0, 90.0]);
        let t = create(&mut d, &f, NewKind::Text, [1.0, 1.0, 50.0, 50.0]);
        d.apply(Command::SetText { id: t.clone(), text: "Hi".into() }).unwrap();
        d.snapshot();
        d.apply(Command::Delete { ids: vec![f] }).unwrap();
        d.snapshot();
        assert!(!d.flows().keys().any(|k| k.to_string() == t));
    }

    #[test]
    fn set_text_changes_text() {
        let mut d = Doc::sample();
        let id = page(&d).children[1].id.clone();
        d.apply(Command::SetText { id: id.clone(), text: "Hallo".into() }).unwrap();
        assert!(
            matches!(&page(&d).children[1].kind, Kind::Text { content, .. } if content.text == "Hallo")
        );
        assert_eq!(
            d.apply(Command::SetText { id: page(&d).children[0].id.clone(), text: String::new() })
                .err(),
            Some(Error::NotText)
        );
    }

    #[test]
    fn format_marks_a_range_and_formatting_the_whole_text_replaces_the_marks() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        format(&mut d, &t, Some([0, 5]), sized(20.0)).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(5, 20.0), (6, 12.0)]);
        d.apply(Command::SetText { id: t.clone(), text: "Hello, world".into() }).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(6, 20.0), (6, 12.0)]);
        format(&mut d, &t, None, sized(9.0)).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(12, 9.0)]);
        d.apply(Command::Undo).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(6, 20.0), (6, 12.0)]);
        assert_eq!(
            format(&mut d, &t, None, sized(0.0)).err(),
            Some(Error::OutOfRange { what: "text size", lo: 0.1, hi: MAX_TEXT })
        );
        assert_eq!(
            format(&mut d, &t, Some([3, 99]), sized(9.0)).err(),
            Some(Error::RangeOutsideText)
        );
    }

    #[test]
    fn paragraph_attributes_cover_the_whole_paragraphs_of_a_range() {
        let (mut d, _) = empty();
        let t = text(&mut d, "ab\ncd\nef");
        let centred = TextProps {
            text_align: Some(TextAlign::Center),
            paragraph_spacing: Some(6.0),
            hyphenate: Some(true),
            lang: Some(Lang::De),
            tabs: Some(vec![text::Tab {
                at: 40.0,
                align: text::TabAlign::Decimal,
                leader: ".".into(),
            }]),
            ..TextProps::default()
        };
        format(&mut d, &t, Some([4, 4]), centred).unwrap();
        let s = spans(&d);
        let aligns: Vec<_> = s.iter().map(|s| (s.len, s.attrs.text_align)).collect();
        assert_eq!(aligns, [(3, TextAlign::Left), (3, TextAlign::Center), (2, TextAlign::Left)]);
        assert_eq!(s[1].attrs.paragraph_spacing, 6.0);
        assert_eq!((s[1].attrs.hyphenate, s[1].attrs.lang), (true, Lang::De));
        assert_eq!((s[2].attrs.hyphenate, s[2].attrs.lang), (false, Lang::En));
        assert_eq!(s[1].attrs.tabs[0].leader, ".");
    }

    #[test]
    fn shading_set_on_all_text_comes_off_one_paragraph() {
        let (mut d, _) = empty();
        let t = text(&mut d, "ab\ncd");
        let shade = |c| TextProps { shading: Some(c), ..TextProps::default() };
        let red = Color::Rgb(0xff0000ff);
        format(&mut d, &t, None, shade(Some(red.clone()))).unwrap();
        format(&mut d, &t, Some([4, 4]), shade(None)).unwrap();
        let s: Vec<_> = spans(&d).into_iter().map(|s| (s.len, s.attrs.shading)).collect();
        assert_eq!(s, [(3, Some(red)), (2, None)]);
        format(&mut d, &t, None, shade(None)).unwrap();
        assert_eq!(spans(&d)[0].attrs.shading, None);
    }

    #[test]
    fn a_range_color_draws_its_glyphs_in_that_color_and_the_rest_in_the_fills() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hi there");
        let red = TextProps { fill: Some(Color::Rgb(0xff0000ff)), ..TextProps::default() };
        format(&mut d, &t, Some([0, 2]), red).unwrap();
        let colors: Vec<_> = page_ops(&d)
            .into_iter()
            .filter_map(|op| match op {
                Op::GlyphRun { paint: Paint::Solid { color, .. }, glyphs, .. } => {
                    Some((glyphs.len(), color))
                }
                _ => None,
            })
            .collect();
        assert_eq!(colors, [(2, [1.0, 0.0, 0.0, 1.0]), (5, [0.0, 0.0, 0.0, 1.0])]);
    }

    #[test]
    fn a_grep_style_sets_its_matches_in_the_paragraphs_of_its_text_style() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Chapter 12 ends\nNo 3");
        let body = style(&mut d, "Body", 10.0);
        let num = style(&mut d, "Number", 20.0);
        let styled = TextProps { text_style: Some(body.clone()), ..TextProps::default() };
        format(&mut d, &t, None, styled).unwrap();
        let grep = |pattern: &str, style: &str| Command::SetTextStyle {
            id: body.clone(),
            name: None,
            grep: Some(vec![Grep { pattern: pattern.into(), style: style.into() }]),
            props: TextProps::default(),
        };
        assert_eq!(d.apply(grep("(", &num)).err(), Some(Error::NotARegex { pattern: "(".into() }));
        assert_eq!(
            d.apply(grep("", &num)).err(),
            Some(Error::NotARegex { pattern: String::new() })
        );
        assert_eq!(d.apply(grep(r"\d+", &body)).err(), Some(Error::GrepSetsStyle));
        assert_eq!(
            d.apply(grep(r"\d+", "nothing")).err(),
            Some(Error::NotFound { what: "textStyle", id: "nothing".into() })
        );
        d.apply(grep(r"\d+", &num)).unwrap();
        let sizes = [(8, 10.0), (2, 20.0), (9, 10.0), (1, 20.0)];
        assert_eq!(lens_and(&d, |a| a.size), sizes);
        assert!(spans(&d).iter().all(|s| s.attrs.text_style == body));
        format(&mut d, &t, Some([8, 9]), sized(5.0)).unwrap();
        assert_eq!(lens_and(&d, |a| a.size)[1..3], [(1, 5.0), (1, 20.0)]);

        d.apply(Command::DeleteTextStyle { id: num }).unwrap();
        assert_eq!(d.snapshot().palette.text_styles[0].grep, [] as [text::Grep; 0]);
        assert_eq!(lens_and(&d, |a| a.size)[1], (1, 5.0));
        assert_eq!(lens_and(&d, |a| a.size)[2], (11, 10.0));
    }

    #[test]
    fn a_text_style_sets_its_values_where_applied_and_follows_changes_and_variables() {
        let (mut d, p) = empty();
        let t = text(&mut d, "Hello world");
        let body = style(&mut d, "Body", 10.0);
        let styled = |id: &str| TextProps { text_style: Some(id.into()), ..TextProps::default() };
        format(&mut d, &t, Some([0, 5]), styled(&body)).unwrap();
        let s = spans(&d);
        assert_eq!((s[0].len, s[0].attrs.size, s[0].attrs.line_height), (5, 10.0, 14.0));
        assert_eq!(s[0].attrs.text_style, body);
        assert_eq!(s[1].attrs.text_style, "");

        d.apply(Command::SetTextStyle {
            id: body.clone(),
            name: None,
            grep: None,
            props: TextProps { size: Some(11.0), ..TextProps::default() },
        })
        .unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(5, 11.0), (6, 12.0)]);

        let (c, _) = collection(&mut d, "Type");
        let big = d
            .apply(Command::AddMode { collection: c.clone(), name: "Big".into() })
            .unwrap()
            .remove(0);
        let v = variable(&mut d, &c, "Body size", Value::Number(8.0)).unwrap();
        set_value(&mut d, &v, &big, Value::Number(16.0)).unwrap();
        bind(&mut d, &body, "size", Some(&v)).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(5, 8.0), (6, 12.0)]);
        use_mode(&mut d, &p, &c, Some(&big));
        assert_eq!(lens_and(&d, |a| a.size), [(5, 16.0), (6, 12.0)]);
        assert_eq!(
            bind(&mut d, &body, "w", Some(&v)).err(),
            Some(Error::NotBindable { prop: "w".into() })
        );
        assert_eq!(
            bind(&mut d, &body, "dropLines", Some(&v)).err(),
            Some(Error::NotBindable { prop: "dropLines".into() })
        );

        format(&mut d, &t, Some([0, 2]), sized(30.0)).unwrap();
        let s = spans(&d);
        let got: Vec<_> = s
            .iter()
            .map(|s| (s.len, s.attrs.size, s.attrs.line_height, s.attrs.text_style.clone()))
            .collect();
        assert_eq!(
            got,
            [
                (2, 30.0, 14.0, body.clone()),
                (3, 16.0, 14.0, body.clone()),
                (6, 12.0, 0.0, String::new())
            ]
        );

        d.apply(Command::DeleteTextStyle { id: body.clone() }).unwrap();
        let got: Vec<_> =
            spans(&d).iter().map(|s| (s.len, s.attrs.size, s.attrs.text_style.clone())).collect();
        assert_eq!(
            got,
            [(2, 30.0, String::new()), (3, 16.0, String::new()), (6, 12.0, String::new())]
        );
        assert_eq!(d.snapshot().palette.text_styles, [] as [text::TextStyle; 0]);
    }

    #[test]
    fn a_whole_text_style_holds_for_typed_text_and_keeps_overrides_until_reapplied() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hi");
        let head = style(&mut d, "Head", 24.0);
        format(
            &mut d,
            &t,
            None,
            TextProps { text_style: Some(head.clone()), ..TextProps::default() },
        )
        .unwrap();
        d.apply(Command::SetText { id: t.clone(), text: String::new() }).unwrap();
        d.apply(Command::SetText { id: t.clone(), text: "New".into() }).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(3, 24.0)]);
        format(&mut d, &t, None, sized(9.0)).unwrap();
        let s = spans(&d);
        assert_eq!((s[0].attrs.size, s[0].attrs.line_height), (9.0, 14.0));
        assert_eq!(s[0].attrs.text_style, head);
        format(
            &mut d,
            &t,
            None,
            TextProps { text_style: Some(head.clone()), ..TextProps::default() },
        )
        .unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(3, 24.0)]);
    }

    #[test]
    fn text_size_binds_to_a_number_variable_in_pt() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hi there");
        format(&mut d, &t, Some([0, 2]), sized(20.0)).unwrap();
        let (c, _) = collection(&mut d, "Type");
        let v = variable(&mut d, &c, "Size", Value::Number(18.0)).unwrap();
        bind(&mut d, &t, "size", Some(&v)).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(8, 18.0)]);
        format(&mut d, &t, None, sized(9.0)).unwrap();
        assert!(page(&d).children[0].bindings.is_empty());
    }

    #[test]
    fn a_font_variable_binds_to_a_story_and_follows_its_modes() {
        let (mut d, p) = empty();
        let mono = d.add_font(MONO).unwrap();
        let r = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let t = text(&mut d, "Hi there");
        format(
            &mut d,
            &t,
            Some([0, 2]),
            TextProps { font: Some(mono.clone()), ..TextProps::default() },
        )
        .unwrap();
        let (c, _) = collection(&mut d, "Type");
        let alt = d
            .apply(Command::AddMode { collection: c.clone(), name: "Alt".into() })
            .unwrap()
            .remove(0);
        let v = variable(&mut d, &c, "Face", Value::Font(None)).unwrap();
        set_value(&mut d, &v, &alt, Value::Font(Some(mono.clone()))).unwrap();
        let n = variable(&mut d, &c, "Size", Value::Number(9.0)).unwrap();
        assert_eq!(bind(&mut d, &t, "font", Some(&n)).err(), Some(Error::BindType));
        assert_eq!(bind(&mut d, &t, "size", Some(&v)).err(), Some(Error::BindType));
        assert_eq!(bind(&mut d, &r, "font", Some(&v)).err(), Some(Error::NotText));
        bind(&mut d, &t, "font", Some(&v)).unwrap();
        assert_eq!(lens_and(&d, |a| a.font.clone()), [(8, None)]);
        use_mode(&mut d, &p, &c, Some(&alt));
        assert_eq!(lens_and(&d, |a| a.font.clone()), [(8, Some(mono.clone()))]);
        format(&mut d, &t, None, TextProps { font: Some(mono), ..TextProps::default() }).unwrap();
        assert!(page(&d).children[1].bindings.is_empty());
    }

    #[test]
    fn conditional_text_is_set_only_in_the_modes_where_its_variable_is_true() {
        let (mut d, p) = empty();
        let t = text(&mut d, "Hi there you");
        let (c, _) = collection(&mut d, "Edition");
        let short = d
            .apply(Command::AddMode { collection: c.clone(), name: "Short".into() })
            .unwrap()
            .remove(0);
        let long = variable(&mut d, &c, "Long", Value::Boolean(true)).unwrap();
        set_value(&mut d, &long, &short, Value::Boolean(false)).unwrap();
        let n = variable(&mut d, &c, "Size", Value::Number(9.0)).unwrap();
        let when = |v: &str| TextProps { condition: Some(v.into()), ..TextProps::default() };
        assert_eq!(
            format(&mut d, &t, Some([3, 9]), when(&n)).err(),
            Some(Error::ConditionNotBoolean)
        );
        assert_eq!(
            format(&mut d, &t, Some([3, 9]), when("nope")).err(),
            Some(Error::NotFound { what: "variable", id: "nope".into() })
        );
        format(&mut d, &t, Some([3, 9]), when(&long)).unwrap();
        let x = |d: &Doc, i| d.caret(&t, i).unwrap()[0];
        let full = x(&d, 12);
        assert!(x(&d, 9) > x(&d, 3));
        use_mode(&mut d, &p, &c, Some(&short));
        assert!(x(&d, 12) < full);
        assert!(close(x(&d, 9), x(&d, 3)));
        assert_eq!(d.text_index(&t, x(&d, 12) + 1.0, 25.0).unwrap(), 12);
        assert_eq!(page(&d).children[0].name, "Hi there you");
        format(&mut d, &t, None, when("")).unwrap();
        assert!(close(x(&d, 12), full));
    }

    #[test]
    fn a_character_is_replaced_by_one_with_the_same_first_byte() {
        for (from, to) in [
            ("Grüße", "Größe"),
            ("a – b", "a — b"),
            ("„a“", "‚a‘"),
            ("а", "б"),
            ("a\nü\nb", "a\nö\nb"),
            ("aé", "a©"),
            ("\u{FFFC}", "\u{FB01}"),
        ] {
            let (mut d, _) = empty();
            let t = text(&mut d, from);
            d.apply(Command::SetText { id: t.clone(), text: to.into() }).unwrap();
            assert_eq!(d.text(d.node(&t).unwrap()).unwrap().to_string(), to);
        }
    }

    #[test]
    fn an_empty_text_with_a_list_is_drawn() {
        for list in [text::List::Bullet, text::List::Number] {
            let (mut d, p) = empty();
            let t = text(&mut d, "Milk");
            format(&mut d, &t, None, TextProps { list: Some(list), ..TextProps::default() })
                .unwrap();
            d.apply(Command::SetText { id: t, text: String::new() }).unwrap();
            assert!(d.render(&p).iter().any(|o| matches!(o, Op::GlyphRun { .. })));
        }
    }

    #[test]
    fn a_condition_hides_a_whole_text_that_grows_with_its_bullet() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0; 4]);
        d.apply(Command::SetText { id: t.clone(), text: "Draft".into() }).unwrap();
        let (c, _) = collection(&mut d, "Edition");
        let off = variable(&mut d, &c, "Draft", Value::Boolean(false)).unwrap();
        let list = Some(text::List::Bullet);
        format(&mut d, &t, None, TextProps { condition: Some(off), list, ..TextProps::default() })
            .unwrap();
        assert!(!d.render(&p).iter().any(|o| matches!(o, Op::GlyphRun { .. })));
    }

    #[test]
    fn copies_keep_their_character_attributes() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hi there");
        format(&mut d, &t, Some([0, 2]), sized(20.0)).unwrap();
        d.apply(Command::Duplicate { ids: vec![t], by: None }).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(2, 20.0), (6, 12.0)]);
    }

    #[test]
    fn a_text_layer_sets_its_text_inside_its_insets_and_rejects_bad_frames() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hi");
        let [x0, y0] = first_glyph(&d);
        set(
            &mut d,
            &t,
            Props {
                inset_left: Some(4.0),
                inset_top: Some(6.0),
                columns: Some(3),
                vertical_align: Some(VerticalAlign::Top),
                ..Props::default()
            },
        );
        let [x1, y1] = first_glyph(&d);
        assert!((x1 - x0 - 4.0).abs() < 1e-4 && (y1 - y0 - 6.0).abs() < 1e-4);
        let p = page(&d);
        let Kind::Text { frame, .. } = &p.children.last().unwrap().kind else {
            panic!("not text");
        };
        assert_eq!(frame.columns, 3);
        for (bad, e) in [
            (
                Props { columns: Some(0), ..Props::default() },
                Error::OutOfRange { what: "columns", lo: 1.0, hi: 20.0 },
            ),
            (
                Props { inset_right: Some(-1.0), ..Props::default() },
                Error::OutOfRange { what: "inset", lo: 0.0, hi: MAX_LENGTH },
            ),
            (
                Props { baseline_grid: Some(-2.0), ..Props::default() },
                Error::OutOfRange { what: "baseline grid", lo: 1.0, hi: MAX_LENGTH },
            ),
        ] {
            assert_eq!(d.apply(Command::Set { id: t.clone(), props: bad }).err(), Some(e));
        }
    }

    #[test]
    fn a_new_text_layer_is_auto_width_and_grows_with_its_text_and_size() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [10.0, 20.0, 0.0, 0.0]);
        assert_eq!(node_sizing(&d, &t), sizing(Size::Hug, Size::Hug).unwrap());
        assert!(
            matches!(&page(&d).children[0].kind, Kind::Text { content, .. } if content.text.is_empty())
        );
        assert_eq!(page(&d).children[0].name, "Text");
        assert_eq!(frames(&d, &t)[0][..3], [10.0, 20.0, 0.0]);
        assert!(close(frames(&d, &t)[0][3], LEADING));
        set_text(&mut d, &t, "Text");
        let w1 = frames(&d, &t)[0][2];
        set_text(&mut d, &t, "Text\nText text");
        let [_, _, w2, h2] = frames(&d, &t)[0];
        assert!(w2 > w1 * 1.5 && close(h2, 2.0 * LEADING), "{w2} {h2}");
        set_text(&mut d, &t, "Satz sets type in the browser. The engine shapes it.");
        assert_eq!(page(&d).children[0].name, "Satz sets type in the browser. The…");
        set_text(&mut d, &t, "\t\u{200b}");
        assert_eq!(page(&d).children[0].name, "Text");
        set_text(&mut d, &t, "Text\nText text");
        let (c, m) = collection(&mut d, "Type");
        let v = variable(&mut d, &c, "Size", Value::Number(24.0)).unwrap();
        bind(&mut d, &t, "size", Some(&v)).unwrap();
        let [_, _, w3, h3] = frames(&d, &t)[0];
        assert!(close(w3, 2.0 * w2) && close(h3, 2.0 * h2), "{w3} {h3}");
        set_value(&mut d, &v, &m, Value::Number(6.0)).unwrap();
        let [_, _, w4, h4] = frames(&d, &t)[0];
        assert!(close(w4, w2 / 2.0) && close(h4, h2 / 2.0), "{w4} {h4}");
    }

    #[test]
    fn auto_height_text_is_at_least_its_min_height() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 100.0, 0.0]);
        set_text(&mut d, &t, "Hi");
        set(
            &mut d,
            &t,
            Props {
                sizing: sizing(Size::Fixed, Size::Hug),
                min_height: Some(80.0),
                ..Props::default()
            },
        );
        assert_eq!(frames(&d, &t)[0][3], 80.0);
    }

    #[test]
    fn resizing_the_width_makes_text_auto_height_and_the_height_makes_it_fixed() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        set_text(&mut d, &t, "Hi there Hi there");
        let auto_width = frames(&d, &t)[0];
        set_frame(&mut d, &t, [0.0, 0.0, auto_width[2] / 2.0, auto_width[3]]);
        assert_eq!(node_sizing(&d, &t), sizing(Size::Fixed, Size::Hug).unwrap());
        let [.., w, h] = frames(&d, &t)[0];
        assert!(close(w, auto_width[2] / 2.0) && close(h, 2.0 * LEADING), "{w} {h}");
        set_frame(&mut d, &t, [0.0, 0.0, w, 100.0]);
        assert_eq!(node_sizing(&d, &t), sizing(Size::Fixed, Size::Fixed).unwrap());
        assert_eq!(frames(&d, &t)[0], [0.0, 0.0, w, 100.0]);
        set(&mut d, &t, Props { sizing: sizing(Size::Hug, Size::Fixed), ..Props::default() });
        assert_eq!(node_sizing(&d, &t), sizing(Size::Hug, Size::Hug).unwrap());
        assert_eq!(frames(&d, &t)[0], auto_width);
        set_frame(&mut d, &t, [0.0, 0.0, 50.0, 50.0]);
        assert_eq!(node_sizing(&d, &t), sizing(Size::Fixed, Size::Fixed).unwrap());
        set(&mut d, &t, Props { sizing: sizing(Size::Hug, Size::Hug), ..Props::default() });
        set_frame(&mut d, &t, [0.0, 0.0, auto_width[2], 50.0]);
        assert_eq!(node_sizing(&d, &t), sizing(Size::Fixed, Size::Fixed).unwrap());
    }

    #[test]
    fn text_filling_an_auto_layout_frame_rewraps_and_the_frame_hugs_it() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 100.0, 10.0]);
        let t = create(&mut d, &f, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        set(
            &mut d,
            &f,
            Props {
                direction: Some(Direction::Vertical),
                padding_top: Some(5.0),
                padding_right: Some(5.0),
                padding_bottom: Some(5.0),
                padding_left: Some(5.0),
                sizing: sizing(Size::Fixed, Size::Hug),
                ..Props::default()
            },
        );
        set(&mut d, &t, Props { sizing: sizing(Size::Fill, Size::Hug), ..Props::default() });
        set_text(&mut d, &t, "Hi there Hi there Hi there Hi there Hi there");
        let [outer, text] = frames(&d, &f)[..] else {
            panic!("one child");
        };
        assert_eq!(text[2], 90.0);
        assert!(text[3] > 2.5 * LEADING, "{text:?}");
        assert!(close(outer[3], text[3] + 10.0), "{outer:?} {text:?}");
        set_frame(&mut d, &f, [0.0, 0.0, 400.0, outer[3]]);
        let [outer, text] = frames(&d, &f)[..] else {
            panic!("one child");
        };
        assert_eq!(text[2], 390.0);
        assert!(close(text[3], LEADING), "{text:?}");
        assert!(close(outer[3], LEADING + 10.0), "{outer:?}");
    }

    #[test]
    fn replace_all_edits_back_to_front_in_one_step_and_checks_every_range_first() {
        let (mut d, _) = empty();
        let t = text(&mut d, "a cat and a cat");
        let content = |d: &Doc| match &page(d).children[0].kind {
            Kind::Text { content, .. } => content.text.clone(),
            _ => String::new(),
        };
        let all = |ranges: &[[usize; 2]]| Command::ReplaceAll {
            ranges: ranges.iter().map(|&range| Caret { id: t.clone(), range }).collect(),
            text: "dog".into(),
        };
        assert!(d.apply(all(&[[2, 5], [12, 99]])).is_err());
        assert!(d.apply(all(&[[2, 5], [4, 6]])).is_err());
        assert_eq!(content(&d), "a cat and a cat");
        d.apply(all(&[[2, 5], [12, 15]])).unwrap();
        assert_eq!(content(&d), "a dog and a dog");
        d.apply(Command::Undo).unwrap();
        assert_eq!(content(&d), "a cat and a cat");
    }

    #[test]
    fn replace_all_checks_ranges_of_one_story_named_by_different_frames() {
        let (mut d, p) = empty();
        let [a, b] = [0.0, 100.0].map(|x| fixed_text(&mut d, &p, [x, 0.0, 50.0, 50.0]));
        set_text(&mut d, &a, "a cat");
        thread(&mut d, &a, &b).unwrap();
        let all = |[a, b]: [(&String, [usize; 2]); 2]| Command::ReplaceAll {
            ranges: [a, b].map(|(id, range)| Caret { id: id.clone(), range }).to_vec(),
            text: String::new(),
        };
        let overlap = d.apply(all([(&a, [0, 5]), (&b, [2, 5])])).err();
        assert_eq!(overlap, Some(Error::RangeOutsideText));
        d.apply(all([(&b, [0, 1]), (&a, [2, 5])])).unwrap();
        assert_eq!(d.text(d.node(&a).unwrap()).unwrap().to_string(), " ");
    }

    #[test]
    fn edit_text_replaces_a_range_and_typed_text_takes_the_attributes_before_it() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        format(&mut d, &t, Some([0, 5]), sized(20.0)).unwrap();
        edit(&mut d, &t, [5, 5], "!").unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(6, 20.0), (6, 12.0)]);
        edit(&mut d, &t, [0, 1], "J").unwrap();
        edit(&mut d, &t, [6, 12], "").unwrap();
        assert!(
            matches!(&page(&d).children[0].kind, Kind::Text { content, .. } if content.text == "Jello!")
        );
        assert_eq!(edit(&mut d, &t, [3, 9], "x").err(), Some(Error::RangeOutsideText));
        assert_eq!(edit(&mut d, &t, [4, 3], "x").err(), Some(Error::RangeOutsideText));

        set_text(&mut d, &t, "a😀b");
        let inside = Some(Error::RangeOutsideText);
        let ranges = [[0, 1], [2, 3]].map(|range| Caret { id: t.clone(), range }).to_vec();
        assert_eq!(d.apply(Command::ReplaceAll { ranges, text: "x".into() }).err(), inside);
        assert_eq!(format(&mut d, &t, Some([1, 2]), sized(9.0)).err(), inside);
        edit(&mut d, &t, [1, 3], "").unwrap();
    }

    #[test]
    fn the_engine_finds_and_draws_the_caret_and_the_selection_of_a_text() {
        let (mut d, p) = empty();
        let t = create(&mut d, &p, NewKind::Text, [10.0, 20.0, 0.0, 0.0]);
        set_text(&mut d, &t, "Hi\nHi");
        let [x0, top, bottom] = d.caret(&t, 0).unwrap();
        assert!(close(x0, 10.0) && close(top, 20.0) && close(bottom, 20.0 + LEADING));
        let [x2, ..] = d.caret(&t, 2).unwrap();
        assert!(x2 > x0);
        assert_eq!(d.text_index(&t, x2 + 0.5, 25.0).unwrap(), 2);
        assert_eq!(d.text_index(&t, 11.0, 20.0 + LEADING + 3.0).unwrap(), 3);
        assert_eq!(d.text_line(&t, 4).unwrap(), [3, 5]);
        let fills = |ops: Vec<Op>| -> Vec<Vec<f32>> {
            ops.into_iter()
                .map(|op| match op {
                    Op::FillPath { path, .. } => path,
                    op => panic!("unexpected {op:?}"),
                })
                .collect()
        };
        let caret = fills(d.text_overlay(&t, 2, 2, 0.5, &p).unwrap());
        assert_eq!(caret.len(), 1);
        assert!((caret[0][1] - x2 as f32 + 0.25).abs() < 0.01, "{caret:?}");
        assert_eq!(fills(d.text_overlay(&t, 1, 4, 0.5, &p).unwrap()).len(), 2);
        assert_eq!(d.caret(&t, 9).err(), Some(Error::IndexOutsideText));
    }

    #[test]
    fn a_hugging_frame_whose_last_child_is_deleted_keeps_its_size_as_fixed() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 1.0, 1.0]);
        let r = create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 30.0, 20.0]);
        auto(
            &mut d,
            &f,
            Props {
                padding_left: Some(5.0),
                sizing: sizing(Size::Hug, Size::Hug),
                ..Props::default()
            },
        );
        assert_eq!(frames(&d, &f)[0], [0.0, 0.0, 35.0, 20.0]);
        d.apply(Command::Delete { ids: vec![r] }).unwrap();
        assert_eq!(frames(&d, &f), [[0.0, 0.0, 35.0, 20.0]]);
        assert_eq!(node_sizing(&d, &f), sizing(Size::Fixed, Size::Fixed).unwrap());
        d.apply(Command::Undo).unwrap();
        assert_eq!(node_sizing(&d, &f), sizing(Size::Hug, Size::Hug).unwrap());
    }

    #[test]
    fn a_hugging_frame_whose_layers_all_fill_it_turns_fixed_with_a_note() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [0.0, 0.0, 1.0, 1.0]);
        let r = create(&mut d, &f, NewKind::Rect, [0.0, 0.0, 30.0, 20.0]);
        auto(&mut d, &f, Props { sizing: sizing(Size::Hug, Size::Hug), ..Props::default() });
        assert_eq!(d.notes(), [] as [std::string::String; 0]);
        set(&mut d, &r, Props { sizing: sizing(Size::Fixed, Size::Fill), ..Props::default() });
        assert_eq!(frames(&d, &f), [[0.0, 0.0, 30.0, 20.0]; 2]);
        assert_eq!(node_sizing(&d, &f), sizing(Size::Hug, Size::Fixed).unwrap());
        let name = d.snapshot().pages[0].children[0].name.clone();
        assert_eq!(d.notes(), [format!("Height of {name} set to fixed: its layers fill it")]);
        assert_eq!(d.notes(), [] as [std::string::String; 0]);
    }

    #[test]
    fn a_frame_with_more_text_than_fits_is_overset() {
        let (mut d, p1) = empty();
        let a = fixed_text(&mut d, &p1, [0.0, 0.0, 100.0, 2.0 * LEADING + 1.0]);
        set_text(&mut d, &a, "Hi\nHi\nHi\nHi");
        assert!(flow(&d, &a).5);
    }

    #[test]
    fn an_empty_line_that_shrinks_until_it_fits_is_no_longer_overset() {
        let (mut d, p1) = empty();
        let a = fixed_text(&mut d, &p1, [0.0, 0.0, 100.0, 2.0]);
        set_text(&mut d, &a, "\n");
        assert!(flow(&d, &a).5);
        format(&mut d, &a, None, sized(0.5)).unwrap();
        assert!(!flow(&d, &a).5);
    }

    #[test]
    fn a_frame_that_sets_none_of_its_text_is_named_after_it() {
        let (mut d, p1) = empty();
        let a = fixed_text(&mut d, &p1, [0.0, 0.0, 100.0, 1.0]);
        set_text(&mut d, &a, "Hi");
        assert_eq!(d.frame_range(&a).unwrap(), [0, 0]);
        assert_eq!(page(&d).children[0].name, "Hi");
        set_text(&mut d, &a, "\u{FFFC} Hi\u{FFFC}!");
        assert_eq!(page(&d).children[0].name, "Hi!");
    }

    #[test]
    fn text_flattens_into_the_outlines_of_its_glyphs_unless_threaded() {
        let (mut d, _, _, a, _) = two_pages();
        assert_eq!(d.apply(Command::Flatten { id: a }).err(), Some(Error::FlattenThreaded));
        let t = text(&mut d, "Hi");
        d.apply(Command::Flatten { id: t.clone() }).unwrap();
        let p = page(&d);
        let n = p.children.iter().find(|n| n.id == t).unwrap();
        let Kind::Shape(Shape::Path { path, .. }) = &n.kind else {
            panic!("{:?}", n.kind);
        };
        assert!(geom::closed(path));
        assert!(n.w > 10.0 && n.w < 14.0 && n.h > 6.0 && n.h < 9.0, "{} {}", n.w, n.h);
    }

    #[test]
    fn threaded_frames_share_one_story_and_each_sets_its_part() {
        let (d, _, _, a, b) = two_pages();
        let story = "Hi\nHi\nHi\nHi".to_string();
        assert_eq!(flow(&d, &a), (story.clone(), 0, 6, None, Some(b.clone()), false));
        assert_eq!(flow(&d, &b), (story, 6, 11, Some(a), None, false));
    }

    #[test]
    fn each_page_draws_the_lines_of_its_frames_of_a_thread() {
        let (d, p1, p2, _, _) = two_pages();
        let runs = |p: &str| {
            d.render(p)
                .into_iter()
                .filter_map(|o| match o {
                    Op::GlyphRun { positions, .. } => Some(positions[1]),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(runs(&p1).len(), 2);
        let on2 = runs(&p2);
        assert_eq!(on2.len(), 2);
        assert!(on2[0] > 10.0 && on2[0] < 10.0 + LEADING as f32, "{on2:?}");
    }

    #[test]
    fn text_typed_into_a_later_frame_goes_into_the_story_and_the_caret_finds_its_frame() {
        let (mut d, _, _, a, b) = two_pages();
        edit(&mut d, &b, [7, 7], "X").unwrap();
        assert_eq!(flow(&d, &a).0, "Hi\nHi\nHXi\nHi");
        assert_eq!(d.text_frame(&a, 8).unwrap(), b);
        assert_eq!(d.text_frame(&b, 2).unwrap(), a);
        assert_eq!(d.text_frame(&a, 6).unwrap(), b);
        let [_, top, _] = d.caret(&a, 8).unwrap();
        assert!(close(top, 10.0), "{top}");
        assert_eq!(d.text_index(&b, 11.0, 11.0).unwrap(), 6);
        assert_eq!(d.text_line(&a, 7).unwrap(), [6, 9]);
    }

    #[test]
    fn a_change_in_one_frame_moves_the_text_of_the_frames_after_it_on() {
        let (mut d, _, _, a, b) = two_pages();
        let at = |d: &Doc| (flow(d, &b).1, flow(d, &b).2);
        edit(&mut d, &a, [1, 1], "XY").unwrap();
        assert_eq!(at(&d), (8, 13));
        edit(&mut d, &a, [0, 1], "").unwrap();
        assert_eq!(at(&d), (7, 12));
        edit(&mut d, &a, [2, 4], "").unwrap();
        assert_eq!((at(&d), flow(&d, &a).0), ((8, 10), "XYHi\nHi\nHi".into()));
        format(&mut d, &a, Some([0, 1]), sized(20.0)).unwrap();
        assert_eq!(at(&d), (5, 10));
        edit(&mut d, &b, [9, 9], "Z").unwrap();
        assert_eq!((at(&d), flow(&d, &a).2), ((5, 11), 5));
    }

    #[test]
    fn a_layer_that_starts_to_wrap_a_frame_grows_the_auto_height_frame_its_story_ends_in() {
        let (mut d, p1, _, _, b) = two_pages();
        let auto = Props { sizing: sizing(Size::Fixed, Size::Hug), ..Props::default() };
        set(&mut d, &b, auto);
        let r = create(&mut d, &p1, NewKind::Rect, [0.0, 0.0, 100.0, LEADING]);
        let height = |d: &Doc| frame(&d.snapshot().pages[1].children[0])[3];
        let h = height(&d);
        set_frame(&mut d, &r, [0.0, 1.0, 100.0, LEADING]);
        assert_eq!((flow(&d, &b).1, height(&d)), (6, h));
        let jump = Props { wrap: Some(Wrap::Jump), ..Props::default() };
        set(&mut d, &r, jump);
        assert_eq!(flow(&d, &b).1, 3);
        assert!(height(&d) > h);
    }

    #[test]
    fn a_selection_across_threaded_frames_shows_on_each_page() {
        let (d, p1, p2, a, _) = two_pages();
        let overlay = |page: &str| d.text_overlay(&a, 1, 8, 0.5, page).unwrap().len();
        assert_eq!((overlay(&p1), overlay(&p2)), (2, 1));
    }

    #[test]
    fn the_last_frame_of_a_thread_is_overset_when_the_story_does_not_fit() {
        let (mut d, _, _, a, b) = two_pages();
        set_frame(&mut d, &b, [10.0, 10.0, 100.0, LEADING + 1.0]);
        assert!(flow(&d, &b).5);
        assert!(!flow(&d, &a).5);
    }

    #[test]
    fn unthreading_takes_the_story_back_into_the_first_frame_and_undo_threads_again() {
        let (mut d, _, _, a, b) = two_pages();
        d.apply(Command::Unthread { id: a.clone() }).unwrap();
        assert_eq!(flow(&d, &a).4, None);
        assert!(flow(&d, &a).5);
        assert_eq!(flow(&d, &b).0, "");
        assert_eq!(flow(&d, &b).3, None);
        d.apply(Command::Undo).unwrap();
        assert_eq!(flow(&d, &b).3, Some(a));
    }

    #[test]
    fn only_fixed_frames_thread_and_the_last_may_be_auto_height() {
        let (mut d, p) = empty();
        let a = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        set_text(&mut d, &a, "Hi Hi Hi Hi");
        set_frame(&mut d, &a, [0.0, 0.0, 30.0, LEADING]);
        set(&mut d, &a, Props { sizing: sizing(Size::Fixed, Size::Hug), ..Props::default() });
        let b = create(&mut d, &p, NewKind::Text, [0.0, 100.0, 0.0, 0.0]);
        set_text(&mut d, &b, "Yo");
        let c = fixed_text(&mut d, &p, [0.0, 200.0, 30.0, 30.0]);
        set(&mut d, &c, Props { sizing: sizing(Size::Fixed, Size::Hug), ..Props::default() });
        thread(&mut d, &a, &b).unwrap();
        assert_eq!(node_sizing(&d, &a), sizing(Size::Fixed, Size::Fixed).unwrap());
        assert_eq!(node_sizing(&d, &b), sizing(Size::Fixed, Size::Fixed).unwrap());
        assert_eq!(flow(&d, &a).0, "Hi Hi Hi Hi\nYo");
        assert!(close(frames(&d, &a)[0][3], 2.0 * LEADING));
        thread(&mut d, &b, &c).unwrap();
        assert_eq!(flow(&d, &c).1, 14);
        assert!(close(frames(&d, &c)[0][3], LEADING));
        assert_eq!(node_sizing(&d, &c), sizing(Size::Fixed, Size::Hug).unwrap());
        set_frame(&mut d, &b, [0.0, 100.0, 30.0, 1.0]);
        assert_eq!(flow(&d, &c).1, 12);
        assert!(close(frames(&d, &c)[0][3], LEADING));
        for ((id, s), e) in [
            ((&a, sizing(Size::Fixed, Size::Hug)), Error::ThreadedAutoHeight),
            ((&c, sizing(Size::Hug, Size::Hug)), Error::ThreadedAutoWidth),
        ] {
            let bad =
                Command::Set { id: id.clone(), props: Props { sizing: s, ..Props::default() } };
            assert_eq!(d.apply(bad).err(), Some(e), "{id:?}");
        }
        assert_eq!(thread(&mut d, &a, &a).err(), Some(Error::Threaded));
        assert_eq!(thread(&mut d, &c, &a).err(), Some(Error::Threaded));
        let r = create(&mut d, &p, NewKind::Rect, [0.0; 4]);
        assert_eq!(thread(&mut d, &c, &r).err(), Some(Error::ThreadNotText));
    }

    #[test]
    fn a_frame_threaded_after_one_with_a_next_goes_in_between() {
        let (mut d, p) = empty();
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 50.0, 20.0]);
        let c = fixed_text(&mut d, &p, [0.0, 100.0, 50.0, 20.0]);
        let b = fixed_text(&mut d, &p, [0.0, 50.0, 50.0, 20.0]);
        thread(&mut d, &a, &c).unwrap();
        thread(&mut d, &a, &b).unwrap();
        assert_eq!(flow(&d, &a).4, Some(b.clone()));
        assert_eq!(flow(&d, &b).4, Some(c.clone()));
        assert_eq!(flow(&d, &c).3, Some(b));
    }

    #[test]
    fn a_story_is_joined_behind_emoji() {
        let (mut d, p) = empty();
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 50.0, 200.0]);
        let b = fixed_text(&mut d, &p, [0.0, 300.0, 50.0, 200.0]);
        set_text(&mut d, &a, "😀😁");
        set_text(&mut d, &b, "b");
        thread(&mut d, &a, &b).unwrap();
        assert_eq!(flow(&d, &a).0, "😀😁\nb");
    }

    #[test]
    fn a_frame_threaded_before_one_goes_between_it_and_the_frame_before() {
        let (mut d, p) = empty();
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 50.0, 20.0]);
        let c = fixed_text(&mut d, &p, [0.0, 100.0, 50.0, 20.0]);
        let b = fixed_text(&mut d, &p, [0.0, 50.0, 50.0, 20.0]);
        thread(&mut d, &a, &c).unwrap();
        d.apply(Command::ThreadBefore { id: c.clone(), to: b.clone() }).unwrap();
        assert_eq!(flow(&d, &a).4, Some(b.clone()));
        assert_eq!(flow(&d, &b).4, Some(c.clone()));
    }

    #[test]
    fn a_frame_threaded_before_the_first_takes_the_story_and_undo_gives_it_back() {
        let (mut d, _, p2, a, b) = two_pages();
        let n = fixed_text(&mut d, &p2, [10.0, 0.0, 100.0, 2.0 * LEADING + 1.0]);
        set_text(&mut d, &n, "Yo");
        d.apply(Command::ThreadBefore { id: a.clone(), to: n.clone() }).unwrap();
        let (text, start, _, prev, next, _) = flow(&d, &n);
        assert_eq!((text.as_str(), start, prev), ("Yo\nHi\nHi\nHi\nHi", 0, None));
        assert_eq!(next, Some(a.clone()));
        assert_eq!(flow(&d, &a).3, Some(n.clone()));
        assert_eq!(flow(&d, &b).3, Some(a.clone()));
        d.apply(Command::Undo).unwrap();
        assert_eq!(flow(&d, &a).3, None);
        assert_eq!(flow(&d, &a).0, "Hi\nHi\nHi\nHi");
        assert_eq!(flow(&d, &n).0, "Yo");
    }

    #[test]
    fn deleting_a_threaded_frame_keeps_its_story_in_the_rest_of_the_thread() {
        let (mut d, p) = empty();
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 100.0, LEADING + 1.0]);
        let b = fixed_text(&mut d, &p, [0.0, 50.0, 100.0, LEADING + 1.0]);
        let c = fixed_text(&mut d, &p, [0.0, 100.0, 100.0, 100.0]);
        set_text(&mut d, &a, "Hi\nHo\nHu");
        thread(&mut d, &a, &b).unwrap();
        thread(&mut d, &b, &c).unwrap();
        format(&mut d, &a, None, sized(10.0)).unwrap();
        d.apply(Command::Delete { ids: vec![b.clone()] }).unwrap();
        assert_eq!(flow(&d, &a).4, Some(c.clone()));
        assert_eq!(flow(&d, &c).1, 3);
        d.apply(Command::Delete { ids: vec![a.clone()] }).unwrap();
        let (text, start, _, prev, ..) = flow(&d, &c);
        assert_eq!((text.as_str(), start, prev), ("Hi\nHo\nHu", 0, None));
        assert!(spans(&d).iter().all(|s| s.attrs.size == 10.0));
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        assert_eq!(flow(&d, &b).3, Some(a));
    }

    #[test]
    fn a_copy_of_a_threaded_frame_holds_its_whole_story_and_no_thread() {
        let (mut d, p) = empty();
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 100.0, LEADING + 1.0]);
        let b = fixed_text(&mut d, &p, [0.0, 50.0, 100.0, 100.0]);
        set_text(&mut d, &a, "Hi\nHo");
        thread(&mut d, &a, &b).unwrap();
        let copy =
            d.apply(Command::Duplicate { ids: vec![b.clone()], by: None }).unwrap().remove(0);
        let (text, start, _, prev, next, _) = flow(&d, &copy);
        assert_eq!((text.as_str(), start, prev, next), ("Hi\nHo", 0, None, None));
        assert_eq!(flow(&d, &a).4, Some(b));
    }

    #[test]
    fn boxes_keep_a_least_size_and_paths_may_be_flat() {
        let (mut d, p) = empty();
        let least = 0.01 * MM;
        let size = |d: &Doc, id: &str| {
            let [.., w, h] = d.bounds(d.node(id).unwrap());
            [w, h]
        };
        for kind in [NewKind::Rect, NewKind::Ellipse, NewKind::Frame] {
            let r = create(&mut d, &p, kind, [0.0, 0.0, 40.0, 0.0]);
            assert_eq!(size(&d, &r), [40.0, least]);
            set_frame(&mut d, &r, [0.0, 0.0, 0.0, 20.0]);
            assert_eq!(size(&d, &r), [least, 20.0]);
        }
        let t = fixed_text(&mut d, &p, [0.0, 0.0, 40.0, 0.0]);
        assert_eq!(size(&d, &t), [40.0, least]);
        let hug = create(&mut d, &p, NewKind::Text, [0.0, 0.0, 0.0, 0.0]);
        assert_eq!(size(&d, &hug)[0], 0.0);
        let l = create(&mut d, &p, NewKind::Line, [0.0, 0.0, 40.0, 0.0]);
        assert_eq!(size(&d, &l), [40.0, 0.0]);
    }

    #[test]
    fn frames_thread_within_the_pages_or_within_one_master() {
        let (mut d, p) = empty();
        let (m1, m2) = (add_master(&mut d), add_master(&mut d));
        let on_page = fixed_text(&mut d, &p, [0.0, 0.0, 100.0, 100.0]);
        let [a, b, c] = [&m1, &m1, &m2].map(|m| fixed_text(&mut d, m, [0.0, 0.0, 100.0, 100.0]));
        assert_eq!(thread(&mut d, &a, &on_page).err(), Some(Error::ThreadAcross));
        assert_eq!(thread(&mut d, &on_page, &a).err(), Some(Error::ThreadAcross));
        assert_eq!(thread(&mut d, &a, &c).err(), Some(Error::ThreadAcross));
        thread(&mut d, &a, &b).unwrap();
    }

    #[test]
    fn threaded_master_frames_thread_on_the_left_page_when_facing_pages_go_on() {
        let (mut d, _) = empty();
        facing(&mut d, false);
        let m = add_master(&mut d);
        let a = fixed_text(&mut d, &m, [0.0, 0.0, 100.0, LEADING + 1.0]);
        let b = fixed_text(&mut d, &m, [0.0, 50.0, 100.0, 100.0]);
        set_text(&mut d, &a, "Hi\nHo");
        thread(&mut d, &a, &b).unwrap();
        facing(&mut d, true);
        let copies: Vec<String> = d.snapshot().masters[0]
            .children
            .iter()
            .filter(|n| n.x < 0.0)
            .map(|n| n.id.clone())
            .collect();
        assert_eq!(flow(&d, &copies[0]).4, Some(copies[1].clone()));
        assert_eq!(flow(&d, &copies[1]).1, 3);
    }

    #[test]
    fn a_thread_from_the_left_master_page_keeps_its_story_when_facing_pages_go_off() {
        let (mut d, _) = empty();
        let m2 = add_master(&mut d);
        let left = fixed_text(&mut d, &m2, [-100.0, 0.0, 50.0, LEADING + 1.0]);
        let right = fixed_text(&mut d, &m2, [10.0, 0.0, 100.0, 100.0]);
        set_text(&mut d, &left, "Hi\nHo");
        thread(&mut d, &left, &right).unwrap();
        facing(&mut d, false);
        assert_eq!(flow(&d, &right).0, "Hi\nHo");
    }

    #[test]
    fn grouping_layers_across_the_spine_keeps_them_in_place() {
        let (mut d, _) = empty();
        let left = add_page(&mut d, None);
        let right = add_page(&mut d, None);
        let a = create(&mut d, &left, NewKind::Rect, [10.0, 0.0, 10.0, 10.0]);
        let b = create(&mut d, &right, NewKind::Rect, [10.0, 0.0, 10.0, 10.0]);
        let shift = d.snapshot().pages[1].x;
        for frame in [false, true] {
            let g = d
                .apply(Command::Group { ids: vec![a.clone(), b.clone()], frame })
                .unwrap()
                .remove(0);
            let [x, ..] = d.bounds(d.node(&a).unwrap());
            assert_eq!(x, 10.0 + shift, "{frame}");
            assert_eq!(d.bounds(d.node(&g).unwrap())[0], 10.0 + shift);
            d.apply(Command::Undo).unwrap();
        }
    }

    #[test]
    fn copies_of_threaded_frames_thread_among_themselves() {
        let (mut d, p) = empty();
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 100.0, LEADING + 1.0]);
        let b = fixed_text(&mut d, &p, [0.0, 50.0, 100.0, LEADING + 1.0]);
        let c = fixed_text(&mut d, &p, [0.0, 100.0, 100.0, 100.0]);
        set_text(&mut d, &a, "Hi\nHo\nHu");
        thread(&mut d, &a, &b).unwrap();
        thread(&mut d, &b, &c).unwrap();

        let page = d.apply(Command::DuplicatePage { id: p.clone() }).unwrap().remove(0);
        let [a2, b2, c2] = d.snapshot().pages[1]
            .children
            .iter()
            .map(|n| n.id.clone())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        assert_eq!(flow(&d, &a2).4, Some(b2.clone()));
        assert_eq!(flow(&d, &b2).4, Some(c2.clone()));
        assert_eq!(flow(&d, &c2).1, 6);
        assert_eq!(flow(&d, &a).4, Some(b.clone()));
        d.apply(Command::DeletePages { ids: vec![page] }).unwrap();

        let copies =
            d.apply(Command::Duplicate { ids: vec![b.clone(), c.clone()], by: None }).unwrap();
        let (text, start, _, prev, next, _) = flow(&d, &copies[0]);
        assert_eq!(
            (text.as_str(), start, prev, next),
            ("Hi\nHo\nHu", 0, None, Some(copies[1].clone()))
        );
        assert_eq!(flow(&d, &copies[1]).1, 3);
        assert_eq!(flow(&d, &c).3, Some(b.clone()));

        d.apply(Command::Copy { ids: vec![a.clone(), b.clone()] }).unwrap();
        let pasted =
            d.apply(Command::Paste { above: vec![], page: None, at: None, into: None }).unwrap();
        assert_eq!(flow(&d, &pasted[0]).4, Some(pasted[1].clone()));
        assert_eq!(flow(&d, &pasted[1]).1, 3);
    }

    #[test]
    fn a_font_is_added_once_by_its_name_and_hash() {
        let face = text::add_font(MONO).unwrap();
        assert_eq!(face.name, "DM Mono Regular");
        assert_eq!(face.hash.len(), 16);
        assert_eq!(text::add_font(MONO).unwrap(), face);
        assert_eq!(text::add_font(b"not a font").err(), Some(Error::NotAFont));
        assert_eq!(text::add_font(b"wOF2 compressed").err(), Some(Error::FontDamaged));
        let woff2 = text::add_font(include_bytes!("../../fonts/DMMono-Regular.woff2")).unwrap();
        assert_eq!(woff2.name, face.name);
        let id = text::font_id(Some(&woff2));
        assert!(text::typeface(&text::font_bytes(id)).is_ok());
    }

    #[test]
    fn text_in_an_added_font_is_shaped_and_drawn_in_it() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let plain = runs(&d);
        let face = text::add_font(MONO).unwrap();
        format(&mut d, &t, Some([0, 5]), in_font(face)).unwrap();
        let r = runs(&d);
        assert_eq!(r.len(), 2);
        let (font, glyphs, xy) = &r[0];
        assert!(*font > 0 && font & text::MISSING == 0);
        assert_ne!(glyphs, &plain[0].1[..5]);
        let steps: Vec<f32> = xy.chunks(2).map(|p| p[0]).collect();
        let steps: Vec<f32> = steps.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(steps.iter().all(|s| (s - steps[0]).abs() < 0.01), "{steps:?}");
        assert_eq!(r[1].0, 0);
        assert_eq!(d.snapshot().missing_fonts, [] as [crate::doc::draw::MissingFont; 0]);
        assert!(String::from_utf8_lossy(&pdf(&d)).matches("/FontFile").count() >= 2);
    }

    #[test]
    fn a_variable_font_is_set_at_its_axes_on_the_canvas_and_in_the_pdf() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let face =
            text::add_font(include_bytes!("../../../web/src/fonts/hanken-grotesk-latin.woff2"))
                .unwrap();
        format(&mut d, &t, None, in_font(face.clone())).unwrap();
        let axes = &d.snapshot().axes[&face.hash];
        assert_eq!(axes[0].tag, "wght");
        assert_eq!(axes[0].name, "Weight");
        let (regular, _, plain) = runs(&d).remove(0);
        let ink = |d: &Doc| text::outline(runs(d)[0].0, 12.0, &runs(d)[0].1, &runs(d)[0].2);
        let before = ink(&d);
        let printed = pdf(&d);
        let bold = TextProps {
            axes: Some(BTreeMap::from([("wght".into(), 2000.0), ("wdth".into(), 50.0)])),
            ..TextProps::default()
        };
        format(&mut d, &t, None, bold).unwrap();
        let (font, _, xy) = runs(&d).remove(0);
        assert!(font & text::VARIED != 0 && font & text::MISSING == 0);
        assert_eq!(text::located(font), (regular, vec![("wght".into(), 900.0)]));
        assert!(xy[xy.len() - 2] > plain[plain.len() - 2]);
        assert_ne!(ink(&d), before);
        assert_ne!(pdf(&d), printed);
        let wrong = TextProps {
            axes: Some(BTreeMap::from([("weight".into(), 700.0)])),
            ..TextProps::default()
        };
        assert_eq!(format(&mut d, &t, None, wrong).err(), Some(Error::Axis));
    }

    #[test]
    fn a_removed_font_is_reported_missing_until_it_is_added_again() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let face = text::add_font(MONO).unwrap();
        format(&mut d, &t, Some([0, 5]), in_font(face.clone())).unwrap();
        d.remove_font(&face.hash).unwrap();
        assert_eq!(d.snapshot().missing_fonts[0].font, face);
        assert_eq!(d.snapshot().fonts.len(), 4);
        d.add_font(MONO).unwrap();
        assert_eq!(d.snapshot().missing_fonts, [] as [crate::doc::draw::MissingFont; 0]);
        assert_eq!(text::fonts_added(), 6);
    }

    #[test]
    fn a_missing_font_falls_back_to_the_bundled_one_and_is_reported() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let plain = runs(&d);
        let gone = Typeface {
            name: "Gone Sans Bold".into(),
            family: "Gone Sans".into(),
            style: "Bold".into(),
            hash: "0123456789abcdef".into(),
        };
        format(&mut d, &t, None, in_font(gone.clone())).unwrap();
        let r = runs(&d);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0, text::MISSING);
        assert_eq!((&r[0].1, &r[0].2), (&plain[0].1, &plain[0].2));
        assert_eq!(d.snapshot().missing_fonts, [MissingFont { font: gone, stories: vec![t] }]);
        assert!(pdf(&d).starts_with(b"%PDF"));
    }

    #[test]
    fn a_text_style_sets_its_font_but_not_what_it_does_not_style() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let mono = d.add_font(MONO).unwrap();
        let mut style = |props| d.apply(Command::AddTextStyle { name: "Mono".into(), props });
        let centred = TextProps { text_align: Some(TextAlign::Center), ..TextProps::default() };
        assert_eq!(style(centred).err(), Some(Error::NotInTextStyle { key: "textAlign".into() }));
        let id = style(in_font(mono.clone())).unwrap().remove(0);
        let styled = TextProps { text_style: Some(id), ..TextProps::default() };
        format(&mut d, &t, None, styled).unwrap();
        assert_eq!(spans(&d)[0].attrs.font, Some(mono));
    }

    #[test]
    fn a_missing_font_once_added_sets_its_text() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let mono = Typeface {
            name: "DM Mono Regular".into(),
            family: "DM Mono".into(),
            style: "Regular".into(),
            hash: "c7ad9b42c84d5685".into(),
        };
        format(&mut d, &t, None, in_font(mono.clone())).unwrap();
        assert_eq!(runs(&d)[0].0, text::MISSING);
        assert_eq!(d.add_font(MONO).unwrap(), mono);
        assert_eq!(runs(&d)[0].0 & text::MISSING, 0);
        assert_eq!(d.snapshot().missing_fonts, [] as [crate::doc::draw::MissingFont; 0]);
    }

    #[test]
    fn text_set_again_in_an_added_font_is_no_change_and_no_undo_step() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let mono = Typeface {
            name: "DM Mono Regular".into(),
            family: "DM Mono".into(),
            style: "Regular".into(),
            hash: "c7ad9b42c84d5685".into(),
        };
        format(&mut d, &t, None, in_font(mono)).unwrap();
        let fallback = page(&d).children[0].w;
        let version = d.version();
        d.add_font(MONO).unwrap();
        assert_ne!(page(&d).children[0].w, fallback);
        assert_eq!(d.version(), version);
        d.apply(Command::Undo).unwrap();
        assert_eq!(spans(&d)[0].attrs.font, None);
    }

    #[test]
    fn a_frame_flattened_while_someone_threads_it_leads_nowhere() {
        let (mut d, p) = empty();
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 100.0, 100.0]);
        set_text(&mut d, &a, "word");
        let b = fixed_text(&mut d, &p, [0.0, 200.0, 100.0, 100.0]);
        let mut other = Doc::open(&d.updates(&[]), &[]).unwrap();
        other.apply(Command::Flatten { id: a.clone() }).unwrap();
        thread(&mut d, &a, &b).unwrap();
        d.merge(&other.updates(&[]), &[]).unwrap();
        assert_eq!(d.prev_of(d.node(&b).unwrap()), None);
    }
}
