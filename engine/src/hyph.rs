use crate::content_hash;
use crate::error::{Error, Res};
use crate::text::Lang;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

thread_local! {
    static TRIES: RefCell<HashMap<Lang, Rc<[u8]>>> = RefCell::new(if cfg!(test) {
        LANGS.iter().map(|&(lang, ..)| (lang, Rc::from(bundled(lang)))).collect()
    } else {
        HashMap::new()
    });
    static WANTED: RefCell<HashSet<Lang>> = RefCell::default();
}

const LANGS: [(Lang, &str, &str, usize, usize); 6] = [
    (Lang::En, "en", "aa30564c6e493306", 2, 3),
    (Lang::De, "de", "79ceedcec17b22db", 2, 2),
    (Lang::Fr, "fr", "3a9b5c6cbd3a4891", 2, 2),
    (Lang::It, "it", "31da48395e9a489b", 2, 2),
    (Lang::Es, "es", "b584e0afb5db50d2", 2, 2),
    (Lang::Nl, "nl", "3ea860651f848852", 2, 2),
];

#[cfg(test)]
fn bundled(lang: Lang) -> &'static [u8] {
    match lang {
        Lang::En => include_bytes!("../../web/src/hyph/en.bin"),
        Lang::De => include_bytes!("../../web/src/hyph/de.bin"),
        Lang::Fr => include_bytes!("../../web/src/hyph/fr.bin"),
        Lang::It => include_bytes!("../../web/src/hyph/it.bin"),
        Lang::Es => include_bytes!("../../web/src/hyph/es.bin"),
        Lang::Nl => include_bytes!("../../web/src/hyph/nl.bin"),
    }
}

#[cfg(not(test))]
fn bundled(_: Lang) -> &'static [u8] {
    &[]
}

fn entry(lang: Lang) -> (Lang, &'static str, &'static str, usize, usize) {
    LANGS.into_iter().find(|e| e.0 == lang).unwrap()
}

pub fn add(code: &str, bytes: &[u8]) -> Res<()> {
    let (lang, ..) = LANGS
        .into_iter()
        .find(|&(_, c, hash, ..)| c == code && hash == content_hash(bytes))
        .ok_or_else(|| Error::NotFound { what: "hyphenation patterns", id: code.into() })?;
    TRIES.with_borrow_mut(|t| t.insert(lang, bytes.into()));
    WANTED.with_borrow_mut(|w| w.remove(&lang));
    Ok(())
}

pub fn loaded() -> usize {
    TRIES.with_borrow(HashMap::len)
}

#[cfg(test)]
pub fn forget(lang: Lang) {
    TRIES.with_borrow_mut(|t| t.remove(&lang));
}

pub fn wanted() -> Vec<&'static str> {
    let mut out: Vec<_> = WANTED.with_borrow(|w| w.iter().map(|&l| entry(l).1).collect());
    out.sort_unstable();
    out
}

pub fn trie(lang: Lang) -> Option<Rc<[u8]>> {
    let got = TRIES.with_borrow(|t| t.get(&lang).cloned());
    if got.is_none() {
        WANTED.with_borrow_mut(|w| w.insert(lang));
    }
    got
}

pub fn splits(word: &str, lang: Lang, data: &[u8]) -> Vec<usize> {
    let (.., left, right) = entry(lang);
    let mut dotted = Vec::with_capacity(word.len() + 2);
    dotted.push(b'.');
    let mut buf = [0; 4];
    for c in word.chars() {
        let mut lower = c.to_lowercase();
        let c = match (lower.next(), lower.next()) {
            (Some(l), None) if l.len_utf8() == c.len_utf8() => l,
            _ => c,
        };
        dotted.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
    }
    dotted.push(b'.');
    let min = 1 + word.chars().take(left).map(char::len_utf8).sum::<usize>();
    let max = 1 + word.len() - word.chars().rev().take(right).map(char::len_utf8).sum::<usize>();
    let mut levels = vec![0u8; word.len().saturating_sub(1)];
    let root = State::at(data, u32::from_be_bytes(data[..4].try_into().unwrap()) as usize);
    for start in (0..dotted.len()).filter(|&i| (dotted[i] as i8) >= -0x40) {
        let mut state = root;
        for &b in &dotted[start..] {
            let Some(next) = state.next(b) else { break };
            state = next;
            let mut at = start;
            for &packed in state.levels {
                at += usize::from(packed / 10);
                if (min..=max).contains(&at) {
                    levels[at - 2] = levels[at - 2].max(packed % 10);
                }
            }
        }
    }
    levels.iter().enumerate().filter(|(_, l)| *l % 2 == 1).map(|(i, _)| i + 1).collect()
}

#[derive(Clone, Copy)]
struct State<'a> {
    data: &'a [u8],
    addr: usize,
    stride: usize,
    levels: &'a [u8],
    trans: &'a [u8],
    targets: &'a [u8],
}

impl<'a> State<'a> {
    fn at(data: &'a [u8], addr: usize) -> Self {
        let node = &data[addr..];
        let stride = usize::from((node[0] >> 5) & 3);
        let (mut count, mut pos) = (usize::from(node[0] & 31), 1);
        if count == 31 {
            count = usize::from(node[1]);
            pos = 2;
        }
        let mut levels: &[u8] = &[];
        if node[0] >> 7 != 0 {
            let offset = (usize::from(node[pos]) << 4) | (usize::from(node[pos + 1]) >> 4);
            levels = &data[offset..offset + usize::from(node[pos + 1] & 15)];
            pos += 2;
        }
        let trans = &node[pos..pos + count];
        let targets = &node[pos + count..pos + count + stride * count];
        Self { data, addr, stride, levels, trans, targets }
    }

    fn next(self, b: u8) -> Option<Self> {
        let i = self.trans.iter().position(|&x| x == b)?;
        let t = &self.targets[self.stride * i..self.stride * (i + 1)];
        let delta = match *t {
            [a] => isize::from(a as i8),
            [a, b] => isize::from(i16::from_be_bytes([a, b])),
            [a, b, c] => {
                ((usize::from(a) << 16 | usize::from(b) << 8 | usize::from(c)) as isize) - (1 << 23)
            }
            _ => unreachable!(),
        };
        Some(Self::at(self.data, self.addr.checked_add_signed(delta)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_as_hypher_does() {
        let mut seed = 7u64;
        let letters: Vec<char> = "abcdefghijklmnopqrstuvwxyzäöüßéèàçñíóúABCÄÖ".chars().collect();
        for (lang, _, _, _, _) in LANGS {
            let theirs = match lang {
                Lang::En => hypher::Lang::English,
                Lang::De => hypher::Lang::German,
                Lang::Fr => hypher::Lang::French,
                Lang::It => hypher::Lang::Italian,
                Lang::Es => hypher::Lang::Spanish,
                Lang::Nl => hypher::Lang::Dutch,
            };
            let trie = trie(lang).unwrap();
            let fixed = [
                "",
                "a",
                "extensive",
                "Eingabeaufforderung",
                "überzeugender",
                "Fortpflanzungslemma",
                "recognize",
                "WHATEVER",
            ];
            let random = (0..3000).map(|_| {
                (0..(seed % 60) as usize)
                    .map(|_| {
                        seed = seed
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        letters[(seed >> 33) as usize % letters.len()]
                    })
                    .collect::<String>()
            });
            for word in fixed.into_iter().map(String::from).chain(random) {
                let mut at = 0;
                let want: Vec<usize> = hypher::hyphenate(&word, theirs)
                    .map(|s| {
                        at += s.len();
                        at
                    })
                    .filter(|&a| a < word.len())
                    .collect();
                assert_eq!(splits(&word, lang, &trie), want, "{word} in {lang:?}");
            }
        }
    }

    #[test]
    fn patterns_must_match_their_language() {
        let de = bundled(Lang::De);
        assert!(add("en", de).is_err());
        assert!(add("de", &de[1..]).is_err());
        assert_eq!(add("de", de), Ok(()));
        assert!(!wanted().contains(&"de"));
    }
}
