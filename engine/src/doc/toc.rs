use super::*;

const LEVEL: f64 = 12.0;

impl Doc {
    pub(super) fn toc(&self, id: &str, styles: &[String]) -> Res<Vec<String>> {
        let n = self.story(self.node(id)?);
        self.own_text(n)?;
        let m = self.meta(n);
        if styles.is_empty() {
            clear(&m, TOC)?;
            return Ok(vec![]);
        }
        for s in styles {
            self.find::<TextStyle>("textStyles", s)?;
        }
        m.insert(TOC, loro(styles)?)?;
        let fit = Sizing { horizontal: Size::Fixed, vertical: Size::Hug };
        if self.next_of(n).is_none() && self.layout(n).sizing != fit {
            m.insert(SIZING, loro(fit)?)?;
        }
        self.fill(n, styles, true)?;
        Ok(vec![])
    }

    pub(super) fn refresh_tocs(&self) -> Res<bool> {
        let tocs: Vec<_> = (self.tocs().into_iter())
            .map(|n| (n, self.text_frame_of(n).toc))
            .filter(|(_, s)| !s.is_empty())
            .collect();
        if tocs.is_empty() {
            return Ok(false);
        }
        self.flows.replace(Some(Rc::new(self.flow_all(None))));
        let mut changed = false;
        for (n, styles) in tocs {
            changed |= self.fill(n, &styles, false)?;
        }
        self.flows.take();
        Ok(changed)
    }

    fn tocs(&self) -> HashSet<TreeID> {
        let nodes = self.changed.lock().unwrap().clone();
        let tocs: HashSet<_> = match (self.tocs.take(), nodes) {
            (Some(kept), Some(nodes)) => {
                let mut all: Vec<_> = kept.into_iter().collect();
                for n in nodes {
                    self.walk(n, &mut all);
                    all.extend(self.next_of(n));
                }
                all.into_iter().filter(|&n| self.is_toc(n)).collect()
            }
            _ => self.heads().into_iter().filter(|&n| self.is_toc(n)).collect(),
        };
        debug_assert!(
            tocs == self.heads().into_iter().filter(|&n| self.is_toc(n)).collect(),
            "a kept table of contents differs from the document's"
        );
        self.tocs.replace(Some(tocs.clone()));
        tocs
    }

    pub(super) fn is_toc(&self, n: TreeID) -> bool {
        self.on_sheet(n) && self.prev_of(n).is_none() && value(&self.meta(n), TOC).is_some()
    }

    fn fill(&self, n: TreeID, styles: &[String], force: bool) -> Res<bool> {
        let t = self.own_text(n)?;
        let entries = self.entries(styles);
        let tf = self.text_frame_of(n);
        let at = (self.bounds(n)[2] - tf.inset_left - tf.inset_right).max(0.0);
        let text: Vec<_> = entries.iter().map(|(_, e, page)| format!("{e}\t{page}")).collect();
        let joined = text.join("\n");
        let flows = self.flows();
        let kept = flows.get(&n).is_some_and(|f| {
            f.story.text == joined
                && (joined.is_empty()
                    || f.story
                        .spans
                        .iter()
                        .all(|s| s.attrs.tabs.first().is_some_and(|t| t.at == at)))
        });
        if kept && !force {
            return Ok(false);
        }
        t.update(&joined, UpdateOptions::default()).map_err(|e| err(format!("{e:?}")))?;
        let mut start = 0;
        for ((level, ..), line) in entries.iter().zip(&text) {
            let end = start + line.encode_utf16().count();
            self.format(
                &n.to_string(),
                Some([start, end]),
                &TextProps {
                    indent_left: Some(*level as f64 * LEVEL),
                    tabs: Some(vec![text::Tab {
                        at,
                        align: text::TabAlign::Right,
                        leader: ".".into(),
                    }]),
                    ..TextProps::default()
                },
            )?;
            start = end + 1;
        }
        Ok(true)
    }

    fn entries(&self, styles: &[String]) -> Vec<(usize, String, String)> {
        let flows = self.flows();
        let mut out = Vec::new();
        for page in self.pages() {
            let mut frames = Vec::new();
            self.shown_texts(page, &mut frames);
            frames.retain(|f| flows.get(f).is_some_and(|f| !self.is_toc(f.head)));
            frames.sort_by(|a, b| {
                let ([ax, ay, ..], [bx, by, ..]) = (self.bounds(*a), self.bounds(*b));
                ay.total_cmp(&by).then(ax.total_cmp(&bx))
            });
            for f in frames {
                let f = &flows[&f];
                let s = &f.story;
                let end = f.next.map_or(usize::MAX, |_| f.end);
                for (b, _) in std::iter::once((0, '\n'))
                    .chain(s.text.char_indices().map(|(i, c)| (i + 1, c)))
                    .filter(|&(_, c)| c == '\n')
                    .filter(|&(b, _)| (f.start..end).contains(&b))
                {
                    let style = &s.spans[span_at(&s.spans, utf16_of(&s.text, b))].attrs.text_style;
                    let Some(level) = styles.iter().position(|x| x == style) else {
                        continue;
                    };
                    let para = s.text[b..].split('\n').next().unwrap_or_default();
                    let entry: String = para
                        .chars()
                        .filter(|c| ![text::PAGE_NUMBER, text::DATE, text::ANCHOR].contains(c))
                        .map(|c| if c == '\t' { ' ' } else { c })
                        .collect();
                    if !entry.trim().is_empty() {
                        out.push((level, entry.trim().into(), self.number(page)));
                    }
                }
            }
        }
        out
    }

    fn shown_texts(&self, n: TreeID, out: &mut Vec<TreeID>) {
        for c in self.children(n) {
            if value(&self.meta(c), "hidden") == Some(true.into()) {
                continue;
            }
            if self.kind(c) == Some(NodeKind::Text) {
                out.push(c);
            }
            self.shown_texts(c, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn a_table_of_contents_lists_the_styled_paragraphs_with_their_pages_and_updates() {
        let (mut d, p1) = empty();
        let p2 = add_page(&mut d, None);
        let h1 = style(&mut d, "Heading", 18.0);
        let h2 = style(&mut d, "Sub", 14.0);
        let styled = |id: &str| TextProps { text_style: Some(id.into()), ..TextProps::default() };
        let toc = create(&mut d, &p1, NewKind::Text, [0.0, 0.0, 200.0, 100.0]);
        set_frame(&mut d, &toc, [0.0, 0.0, 200.0, 100.0]);
        let a = create(&mut d, &p1, NewKind::Text, [0.0, 200.0, 200.0, 100.0]);
        set_text(&mut d, &a, "Intro\nbody\nDetail");
        format(&mut d, &a, Some([0, 5]), styled(&h1)).unwrap();
        format(&mut d, &a, Some([11, 17]), styled(&h2)).unwrap();
        let b = create(&mut d, &p2, NewKind::Text, [0.0, 0.0, 200.0, 100.0]);
        set_text(&mut d, &b, "Second");
        format(&mut d, &b, None, styled(&h1)).unwrap();
        let run = |d: &mut Doc, styles: &[&String]| {
            d.apply(Command::Toc {
                id: toc.clone(),
                styles: styles.iter().map(|s| (*s).clone()).collect(),
            })
        };
        run(&mut d, &[&h1, &h2]).unwrap();
        let toc_of = |d: &Doc| {
            let n = d.node(&toc).unwrap();
            (d.own_text(n).unwrap().to_string(), d.text_frame_of(n).toc)
        };
        assert_eq!(
            toc_of(&d),
            ("Intro\t1\nDetail\t1\nSecond\t2".into(), vec![h1.clone(), h2.clone()])
        );
        let was = (d.undo.undo_count(), toc_of(&d));
        set_text(&mut d, &toc, "a");
        d.apply(Command::EditText { id: toc.clone(), range: [0, 2], text: "a".into() }).unwrap();
        let runs = d.copy_text(&a, [0, 5]).unwrap();
        d.apply(Command::PasteText { id: toc.clone(), range: [0, 2], runs }).unwrap();
        assert_eq!((d.undo.undo_count(), toc_of(&d)), was);
        let s = d.flows()[&d.node(&toc).unwrap()].story.spans.clone();
        let t = s.iter().find(|s| s.attrs.indent_left == LEVEL).unwrap();
        assert_eq!((t.len, t.attrs.tabs[0].at), (9, 200.0));
        let [.., w, h] = frames(&d, &toc)[0];
        assert!(w == 200.0 && close(h, 3.0 * LEADING), "{w} {h}");

        d.apply(Command::MovePages { ids: vec![p2], index: 0 }).unwrap();
        assert_eq!(toc_of(&d).0, "Second\t1\nIntro\t2\nDetail\t2");
        run(&mut d, &[&h1]).unwrap();
        assert_eq!(toc_of(&d).0, "Second\t1\nIntro\t2");
        set_text(&mut d, &b, "First");
        assert_eq!(toc_of(&d).0, "First\t1\nIntro\t2");
        d.apply(Command::Undo).unwrap();
        let fixed = Some(Sizing { horizontal: Size::Fixed, vertical: Size::Fixed });
        set(&mut d, &a, Props { sizing: fixed, ..Props::default() });
        set_frame(&mut d, &a, [0.0, 200.0, 200.0, 2.0]);
        assert_eq!(toc_of(&d).0, "Second\t1\nIntro\t2");
        d.apply(Command::Undo).unwrap();
        d.apply(Command::Undo).unwrap();
        assert_eq!(toc_of(&d).0, "Second\t1\nIntro\t2");
        d.apply(Command::DeletePages { ids: vec![p1.clone()] }).unwrap();
        d.apply(Command::Undo).unwrap();
        set_text(&mut d, &b, "Last");
        assert_eq!(toc_of(&d).0, "Last\t1\nIntro\t2");
        d.apply(Command::Undo).unwrap();
        set_frame(&mut d, &toc, [0.0, 0.0, 150.0, h]);
        let s = d.flows()[&d.node(&toc).unwrap()].story.spans.clone();
        assert!(s.iter().all(|s| s.attrs.tabs[0].at == 150.0));
        assert_eq!(d.bounds(d.node(&toc).unwrap())[3], h);
        assert_eq!(
            run(&mut d, &[&"x".to_string()]).err(),
            Some(Error::NotFound { what: "textStyle", id: "x".into() })
        );
        run(&mut d, &[]).unwrap();
        assert_eq!(toc_of(&d), ("Second\t1\nIntro\t2".into(), vec![]));

        run(&mut d, &[&h1, &h2]).unwrap();
        d.apply(Command::DeleteTextStyle { id: h2 }).unwrap();
        assert_eq!(toc_of(&d), ("Second\t1\nIntro\t2".into(), vec![h1.clone()]));
        d.apply(Command::DeleteTextStyle { id: h1 }).unwrap();
        assert_eq!(toc_of(&d).1, Vec::<String>::new());
    }

    #[test]
    fn tables_of_contents_leave_each_other_out_and_a_flattened_one_forgets_its_styles() {
        let (mut d, p) = empty();
        let h = style(&mut d, "Heading", 18.0);
        let styled = || TextProps { text_style: Some(h.clone()), ..TextProps::default() };
        let [a, b, c] = [0.0, 200.0, 400.0].map(|y| {
            let t = fixed_text(&mut d, &p, [0.0, y, 200.0, 100.0]);
            set_text(&mut d, &t, "Intro");
            format(&mut d, &t, None, styled()).unwrap();
            t
        });
        for id in [&a, &b] {
            d.apply(Command::Toc { id: id.clone(), styles: vec![h.clone()] }).unwrap();
            format(&mut d, id, None, styled()).unwrap();
        }
        let text = |d: &Doc, id: &str| d.own_text(d.node(id).unwrap()).unwrap().to_string();
        set_text(&mut d, &c, "First");
        assert_eq!([&a, &b].map(|id| text(&d, id)), ["First\t1", "First\t1"]);
        d.apply(Command::Flatten { id: a.clone() }).unwrap();
        let flat = d.meta(d.node(&a).unwrap());
        assert!(STORY.iter().all(|&k| (k == "fills") == value(&flat, k).is_some()));
    }

    #[test]
    fn only_the_first_text_of_a_copied_thread_stays_a_table_of_contents() {
        let (mut d, p) = empty();
        let h = style(&mut d, "Heading", 18.0);
        let a = fixed_text(&mut d, &p, [0.0, 0.0, 100.0, 100.0]);
        let b = fixed_text(&mut d, &p, [0.0, 200.0, 100.0, 100.0]);
        for id in [&a, &b] {
            d.apply(Command::Toc { id: id.clone(), styles: vec![h.clone()] }).unwrap();
        }
        thread(&mut d, &a, &b).unwrap();
        d.apply(Command::DuplicatePage { id: p }).unwrap();
        d.apply(Command::DeleteTextStyle { id: h }).unwrap();
        Doc::load(&d.save()).unwrap();
    }
}
