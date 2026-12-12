use super::{Doc, Error, Res, TextProps};
use crate::text::{Attrs, TextDecoration, TextStyle};
use serde::Deserialize;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Restyle {
    Size { by: f64 },
    Decoration { to: TextDecoration },
    Features { drop: Vec<String>, add: Vec<String> },
    Axis { tag: String, value: f64 },
}

impl Restyle {
    fn props(&self, a: &Attrs) -> TextProps {
        match self {
            Restyle::Size { by } => {
                TextProps { size: Some((a.size + by).clamp(1.0, 5000.0)), ..TextProps::default() }
            }
            Restyle::Decoration { to } => {
                TextProps { text_decoration: Some(*to), ..TextProps::default() }
            }
            Restyle::Features { drop, add } => {
                let mut f: Vec<String> = a
                    .features
                    .iter()
                    .filter(|f| !drop.iter().any(|t| *f == t || **f == format!("{t}=0")))
                    .chain(add)
                    .cloned()
                    .collect();
                f.sort();
                TextProps { features: Some(f), ..TextProps::default() }
            }
            Restyle::Axis { tag, value } => {
                let mut axes = a.axes.clone();
                axes.insert(tag.clone(), *value);
                TextProps { axes: Some(axes), ..TextProps::default() }
            }
        }
    }
}

type Run = (Option<[usize; 2]>, Attrs);

impl Doc {
    fn runs(&self, id: &str, range: Option<[usize; 2]>) -> Res<(Vec<Run>, Option<Attrs>)> {
        let head = self.story(self.node(id)?);
        let len = self.text(head)?.len_utf16();
        let [a, b] = range.unwrap_or([0, usize::MAX]);
        if range.is_some() && !(a <= b && b <= len) {
            return Err(Error::RangeOutsideText);
        }
        let snap = self.snapshot();
        let story = snap.stories.get(&head).ok_or(Error::NoStory)?;
        let mut at = 0;
        let mut runs = Vec::new();
        for s in &story.spans {
            let from = at.max(a);
            at += s.len;
            if from < at.min(b) {
                runs.push((Some([from, at.min(b)]), s.attrs.clone()));
            }
        }
        Ok((runs, story.spans.first().map(|s| s.attrs.clone())))
    }

    pub(super) fn restyle(
        &self,
        ids: &[String],
        range: Option<[usize; 2]>,
        change: &Restyle,
    ) -> Res<Vec<String>> {
        let mut found = Vec::new();
        for id in ids {
            if let Ok((_, style)) = self.find::<TextStyle>("textStyles", id) {
                found.push((id, true, (vec![(None, style.attrs)], None)));
            } else {
                found.push((id, false, self.runs(id, range)?));
            }
        }
        let change = match change {
            Restyle::Decoration { to } => {
                let mut all = found.iter().flat_map(|(_, _, (runs, _))| runs);
                let off = all.all(|r| r.1.text_decoration == *to);
                &Restyle::Decoration { to: if off { TextDecoration::None } else { *to } }
            }
            c => c,
        };
        let mut edits = Vec::new();
        for (id, style, (runs, first)) in &found {
            let Some(a) = runs.first().map(|r| &r.1).or(first.as_ref()) else {
                continue;
            };
            let all = change.props(a);
            all.check()?;
            if *style {
                edits.push((*id, true, None, all));
                continue;
            }
            let same = serde_json::to_value(&all)?;
            let mut differ = Vec::new();
            for (r, attrs) in runs {
                let p = change.props(attrs);
                p.check()?;
                if serde_json::to_value(&p)? != same {
                    differ.push((*id, false, *r, p));
                }
            }
            edits.push((*id, false, range, all));
            edits.extend(differ);
        }
        for (id, style, r, p) in edits {
            if style {
                self.set_text_style(id, None, None, p)?;
            } else {
                self.format(id, r, &p)?;
            }
        }
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{empty, format, lens_and, sized, text};
    use super::super::{Command, Doc, Error};
    use super::{Restyle, TextDecoration, TextStyle};

    fn restyle(
        d: &mut Doc,
        id: &str,
        range: Option<[usize; 2]>,
        change: Restyle,
    ) -> Result<(), Error> {
        d.apply(Command::Restyle { ids: vec![id.into()], range, change }).map(|_| ())
    }

    #[test]
    fn stepping_the_size_keeps_each_run_its_own_and_stays_within_bounds() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        format(&mut d, &t, Some([0, 5]), sized(20.0)).unwrap();
        restyle(&mut d, &t, None, Restyle::Size { by: 2.0 }).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(5, 22.0), (6, 14.0)]);
        restyle(&mut d, &t, Some([0, 3]), Restyle::Size { by: -100.0 }).unwrap();
        assert_eq!(lens_and(&d, |a| a.size), [(3, 1.0), (2, 22.0), (6, 14.0)]);
        assert_eq!(
            restyle(&mut d, &t, Some([3, 99]), Restyle::Size { by: 1.0 }).err(),
            Some(Error::RangeOutsideText)
        );
    }

    #[test]
    fn a_decoration_toggles_off_only_where_every_run_has_it() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let under = || Restyle::Decoration { to: TextDecoration::Underline };
        restyle(&mut d, &t, Some([0, 5]), under()).unwrap();
        restyle(&mut d, &t, None, under()).unwrap();
        assert_eq!(lens_and(&d, |a| a.text_decoration), [(11, TextDecoration::Underline)]);
        restyle(&mut d, &t, None, under()).unwrap();
        assert_eq!(lens_and(&d, |a| a.text_decoration), [(11, TextDecoration::None)]);
    }

    #[test]
    fn features_and_axes_change_per_run() {
        let (mut d, _) = empty();
        let t = text(&mut d, "Hello world");
        let features = |drop: &[&str], add: &[&str]| Restyle::Features {
            drop: drop.iter().map(|s| (*s).into()).collect(),
            add: add.iter().map(|s| (*s).into()).collect(),
        };
        restyle(&mut d, &t, Some([0, 5]), features(&[], &["smcp", "liga=0"])).unwrap();
        restyle(&mut d, &t, None, features(&["liga"], &["onum"])).unwrap();
        let f = lens_and(&d, |a| a.features.clone());
        assert_eq!(f, [(5, vec!["onum".into(), "smcp".into()]), (6, vec!["onum".to_string()])]);
        restyle(&mut d, &t, None, Restyle::Axis { tag: "wght".into(), value: 700.0 }).unwrap();
        assert!(lens_and(&d, |a| a.axes.get("wght").copied()).iter().all(|r| r.1 == Some(700.0)));
    }

    #[test]
    fn a_text_style_restyles_like_its_text() {
        let (mut d, _) = empty();
        let id = d
            .apply(Command::AddTextStyle { name: "Body".into(), props: sized(10.0) })
            .unwrap()
            .remove(0);
        restyle(&mut d, &id, None, Restyle::Size { by: 3.0 }).unwrap();
        let s = d.find::<TextStyle>("textStyles", &id).unwrap().1.attrs.size;
        assert_eq!(s, 13.0);
    }
}
