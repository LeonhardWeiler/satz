#![deny(
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use crate::error::{Error, Res};
use serde_json::{Map, Value};

pub type Files = Vec<(String, Vec<u8>)>;

fn unzip(z: &[u8]) -> Res<Files> {
    let le = |i: usize, n: usize| {
        z.get(i..i + n)
            .map(|b| b.iter().rev().fold(0, |v, &x| v << 8 | usize::from(x)))
            .ok_or(Error::NotFigma)
    };
    let u16_at = |i| le(i, 2);
    let u32_at = |i| le(i, 4);
    let end = (0..z.len().saturating_sub(21))
        .rev()
        .find(|&i| z.get(i..i + 4) == Some(b"PK\x05\x06"))
        .ok_or(Error::NotFigma)?;
    let mut at = u32_at(end + 16)?;
    let mut out = Vec::new();
    for _ in 0..u16_at(end + 10)? {
        let (method, size, name_len) = (u16_at(at + 10)?, u32_at(at + 20)?, u16_at(at + 28)?);
        let name =
            String::from_utf8_lossy(z.get(at + 46..at + 46 + name_len).ok_or(Error::NotFigma)?)
                .into_owned();
        let local = u32_at(at + 42)?;
        let start = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
        let data = z.get(start..start + size).ok_or(Error::NotFigma)?;
        out.push((
            name,
            match method {
                0 => data.to_vec(),
                8 => crate::deflate::inflate(data).map_err(|_| Error::NotFigma)?,
                _ => return Err(Error::NotFigma),
            },
        ));
        at += 46 + name_len + u16_at(at + 30)? + u16_at(at + 32)?;
    }
    Ok(out)
}

struct Kiwi<'a> {
    b: &'a [u8],
    at: usize,
}

impl Kiwi<'_> {
    fn byte(&mut self) -> Res<u8> {
        let b = *self.b.get(self.at).ok_or(Error::NotFigma)?;
        self.at += 1;
        Ok(b)
    }

    fn uint(&mut self) -> Res<u64> {
        let mut v = 0;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            v |= u64::from(b & 127) << shift;
            if b < 128 {
                break;
            }
        }
        Ok(v)
    }

    fn int(&mut self) -> Res<i64> {
        let v = self.uint()?;
        Ok(if v & 1 == 1 { !(v >> 1) as i64 } else { (v >> 1) as i64 })
    }

    fn float(&mut self) -> Res<f32> {
        let b = self.byte()?;
        if b == 0 {
            return Ok(0.0);
        }
        let bits = u32::from_le_bytes([b, self.byte()?, self.byte()?, self.byte()?]);
        Ok(f32::from_bits(bits.rotate_left(23)))
    }

    fn string(&mut self) -> Res<String> {
        let rest = self.b.get(self.at..).unwrap_or_default();
        let end = rest.iter().position(|&c| c == 0).ok_or(Error::NotFigma)?;
        let s = String::from_utf8_lossy(rest.split_at(end).0).into_owned();
        self.at += end + 1;
        Ok(s)
    }
}

struct Field {
    name: String,
    ty: i64,
    array: bool,
    id: u64,
}

struct Type {
    name: String,
    kind: u8,
    fields: Vec<Field>,
}

fn schema(b: &[u8]) -> Res<Vec<Type>> {
    let mut k = Kiwi { b, at: 0 };
    (0..k.uint()?)
        .map(|_| {
            let (name, kind) = (k.string()?, k.byte()?);
            let fields = (0..k.uint()?)
                .map(|_| {
                    Ok(Field {
                        name: k.string()?,
                        ty: k.int()?,
                        array: k.byte()? > 0,
                        id: k.uint()?,
                    })
                })
                .collect::<Res<_>>()?;
            Ok(Type { name, kind, fields })
        })
        .collect()
}

fn value(k: &mut Kiwi, types: &[Type], ty: i64, array: bool) -> Res<Value> {
    if array {
        let n = k.uint()?;
        if n > k.b.len().saturating_sub(k.at) as u64 {
            return Err(Error::NotFigma);
        }
        if ty == -2 {
            let end = k.at.checked_add(n as usize).ok_or(Error::NotFigma)?;
            let bytes = k.b.get(k.at..end).ok_or(Error::NotFigma)?;
            k.at = end;
            return Ok(Value::Array(bytes.iter().map(|&b| b.into()).collect()));
        }
        return (0..n).map(|_| value(k, types, ty, false)).collect();
    }
    Ok(match ty {
        -1 => Value::Bool(k.byte()? > 0),
        -2 => k.byte()?.into(),
        -3 | -7 => k.int()?.into(),
        -4 | -8 => k.uint()?.into(),
        -5 => serde_json::Number::from_f64(k.float()?.into()).map_or(Value::Null, Value::Number),
        -6 => k.string()?.into(),
        _ => {
            let t = types
                .get(usize::try_from(ty).map_err(|_| Error::NotFigma)?)
                .ok_or(Error::NotFigma)?;
            match t.kind {
                0 => {
                    let v = k.uint()?;
                    t.fields
                        .iter()
                        .find(|f| f.id == v)
                        .map_or(Value::Null, |f| f.name.clone().into())
                }
                1 => {
                    let mut m = Map::new();
                    for f in &t.fields {
                        m.insert(f.name.clone(), value(k, types, f.ty, f.array)?);
                    }
                    Value::Object(m)
                }
                _ => {
                    let mut m = Map::new();
                    loop {
                        let id = k.uint()?;
                        if id == 0 {
                            break;
                        }
                        let f = t.fields.iter().find(|f| f.id == id).ok_or(Error::NotFigma)?;
                        m.insert(f.name.clone(), value(k, types, f.ty, f.array)?);
                    }
                    Value::Object(m)
                }
            }
        }
    })
}

fn segments(b: &[u8]) -> Res<Vec<Vec<u8>>> {
    let mut at = 12;
    let mut out = Vec::new();
    while let Some(len) = b.get(at..at + 4) {
        let n = len.iter().rev().fold(0, |v, &x| v << 8 | usize::from(x));
        let data = b.get(at + 4..at + 4 + n).ok_or(Error::NotFigma)?;
        out.push(if data.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
            let mut d =
                ruzstd::decoding::StreamingDecoder::new(data).map_err(|_| Error::NotFigma)?;
            let mut v = Vec::new();
            std::io::Read::read_to_end(&mut d, &mut v).map_err(|_| Error::NotFigma)?;
            v
        } else {
            crate::deflate::inflate(data).map_err(|_| Error::NotFigma)?
        });
        at += 4 + n;
    }
    Ok(out)
}

pub fn read(bytes: &[u8]) -> Res<(Value, Files)> {
    let (canvas, images) = if bytes.starts_with(b"PK") {
        let mut files = unzip(bytes)?;
        let i = files.iter().position(|f| f.0 == "canvas.fig").ok_or(Error::NotFigma)?;
        let canvas = files.swap_remove(i).1;
        let images = files
            .into_iter()
            .filter_map(|(n, b)| Some((n.strip_prefix("images/")?.to_string(), b)))
            .collect();
        (canvas, images)
    } else {
        (bytes.to_vec(), vec![])
    };
    if !canvas.starts_with(b"fig-kiwi") {
        return Err(Error::NotFigma);
    }
    let [schema_bytes, data, ..] = &segments(&canvas)?[..] else {
        return Err(Error::NotFigma);
    };
    let types = schema(schema_bytes)?;
    let root = types.iter().position(|t| t.name == "Message").ok_or(Error::NotFigma)?;
    Ok((value(&mut Kiwi { b: data, at: 0 }, &types, root as i64, false)?, images))
}

#[cfg(test)]
#[expect(clippy::indexing_slicing, clippy::unwrap_used, reason = "a test fails by panicking")]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn renamed(fig: &[u8], from: &str, to: &str) -> Vec<u8> {
        let files = unzip(fig).unwrap();
        let canvas = &files.iter().find(|f| f.0 == "canvas.fig").unwrap().1;
        let n = u32::from_le_bytes(canvas[12..16].try_into().unwrap()) as usize;
        let mut schema = crate::deflate::inflate(&canvas[16..16 + n]).unwrap();
        let at = schema.windows(from.len()).position(|w| w == from.as_bytes()).unwrap();
        schema[at..at + to.len()].copy_from_slice(to.as_bytes());
        let packed = crate::deflate::deflate(&schema);
        [&canvas[..12], &(packed.len() as u32).to_le_bytes(), &packed, &canvas[16 + n..]].concat()
    }
}
