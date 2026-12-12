use super::{Doc, Res};
use crate::text::TextStyle;
use crate::variable::{Collection, Variable};
use serde::Deserialize;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Name {
    Exact(String),
    Next { next: String },
}

impl From<&str> for Name {
    fn from(s: &str) -> Self {
        Name::Exact(s.into())
    }
}

impl From<String> for Name {
    fn from(s: String) -> Self {
        Name::Exact(s)
    }
}

pub(super) fn next_name(prefix: &str, names: impl IntoIterator<Item = String>) -> String {
    let start = format!("{prefix} ");
    let last = names
        .into_iter()
        .filter_map(|n| {
            let rest = n.strip_prefix(&start)?;
            let v = if rest.trim().is_empty() {
                0.0
            } else {
                rest.trim().parse::<f64>().ok()?
            };
            v.is_finite().then_some(v)
        })
        .fold(0.0, f64::max);
    format!("{prefix} {}", last + 1.0)
}

impl Name {
    fn pick(self, names: impl IntoIterator<Item = String>) -> String {
        match self {
            Name::Exact(name) => name,
            Name::Next { next } => next_name(&next, names),
        }
    }
}

impl Doc {
    pub(super) fn swatch_name(&self, name: Name) -> String {
        name.pick(self.swatches().into_iter().map(|s| s.name))
    }

    pub(super) fn variable_name(&self, name: Name) -> String {
        name.pick(
            self.list::<Variable>("variables")
                .into_iter()
                .map(|v| v.name),
        )
    }

    pub(super) fn text_style_name(&self, name: Name) -> String {
        name.pick(
            self.list::<TextStyle>("textStyles")
                .into_iter()
                .map(|s| s.name),
        )
    }

    pub(super) fn mode_name(&self, collection: &str, name: Name) -> Res<String> {
        let (_, c) = self.find::<Collection>("collections", collection)?;
        Ok(name.pick(c.modes.into_iter().map(|m| m.name)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::empty;
    use super::super::{Color, ColorMode, Command};
    use super::{Name, next_name};

    #[test]
    fn the_next_name_counts_on_from_the_highest_number_of_the_prefix() {
        let names = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        assert_eq!(next_name("Swatch", names(&[])), "Swatch 1");
        assert_eq!(
            next_name(
                "Swatch",
                names(&["Swatch 2", "Swatch 7", "Swatches 9", "Red"])
            ),
            "Swatch 8"
        );
        assert_eq!(next_name("Mode", names(&["Mode x", "Mode 1"])), "Mode 2");
    }

    #[test]
    fn an_added_swatch_takes_the_next_free_name() {
        let (mut d, _) = empty();
        let add = |d: &mut super::Doc, name: Name| {
            d.apply(Command::AddSwatch {
                name,
                color: Color::black(ColorMode::Rgb),
                spot: false,
            })
            .unwrap();
            d.swatches().last().unwrap().name.clone()
        };
        let next = || Name::Next {
            next: "Swatch".into(),
        };
        let first = add(&mut d, next());
        assert_eq!(add(&mut d, "Swatch 9".into()), "Swatch 9");
        assert_eq!(add(&mut d, next()), "Swatch 10");
        assert!(first.starts_with("Swatch "));
    }
}
