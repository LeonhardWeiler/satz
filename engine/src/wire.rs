use crate::color::{ColorMode, Ink};
use crate::display_list::{Op, Paint, Shadow, Stop};
use crate::doc::Preset;
use crate::error::{Error, Res};
use crate::style::Blend;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub preset: Preset,
    pub crop_marks: bool,
    pub bleed: bool,
    pub ppi: f32,
    pub image_ppi: f32,
    pub jpeg_quality: u8,
    pub mode: ColorMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub settings: Output,
    pub instances: Vec<(u32, Vec<(String, f32)>)>,
    pub images: Vec<(String, [f32; 3])>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub meta: Meta,
    pub pages: Vec<Vec<Op>>,
}

impl Job {
    pub fn pack(&self) -> Vec<u8> {
        let mut w = Writer(Vec::new());
        w.bytes(serde_json::to_string(&self.meta).unwrap().as_bytes());
        w.u32(self.pages.len() as u32);
        for ops in &self.pages {
            w.u32(ops.len() as u32);
            for op in ops {
                w.op(op);
            }
        }
        w.0
    }

    pub fn unpack(bytes: &[u8]) -> Res<Job> {
        let mut r = Reader(bytes);
        let job = (|| {
            let meta = serde_json::from_slice(r.bytes()?).ok()?;
            let pages = (0..r.u32()?)
                .map(|_| (0..r.u32()?).map(|_| r.op()).collect())
                .collect::<Option<_>>()?;
            r.0.is_empty().then_some(Job { meta, pages })
        })();
        job.ok_or_else(|| Error::Internal { message: "a damaged print job".into() })
    }
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }

    fn bytes(&mut self, v: &[u8]) {
        self.u32(v.len() as u32);
        self.0.extend(v);
    }

    fn floats(&mut self, v: &[f32]) {
        for &f in v {
            self.f32(f);
        }
    }

    fn f32s(&mut self, v: &[f32]) {
        self.u32(v.len() as u32);
        self.floats(v);
    }

    fn color(&mut self, c: &[f32; 4]) {
        self.floats(c);
    }

    fn ink(&mut self, ink: &Ink) {
        match ink {
            Ink::Rgb => self.u8(0),
            Ink::Cmyk(c) => {
                self.u8(1);
                self.color(c);
            }
            Ink::Spot { name, cmyk, tint } => {
                self.u8(2);
                self.bytes(name.as_bytes());
                self.color(cmyk);
                self.f32(*tint);
            }
        }
    }

    fn stops(&mut self, stops: &[Stop]) {
        self.u32(stops.len() as u32);
        for s in stops {
            self.f32(s.at);
            self.color(&s.color);
            self.ink(&s.ink);
        }
    }

    fn paint(&mut self, p: &Paint) {
        match p {
            Paint::Solid { color, ink, overprint } => {
                self.u8(0);
                self.color(color);
                self.ink(ink);
                self.u8(u8::from(*overprint));
            }
            Paint::Linear { transform, stops, overprint }
            | Paint::Radial { transform, stops, overprint } => {
                self.u8(if matches!(p, Paint::Linear { .. }) { 1 } else { 2 });
                self.floats(transform);
                self.stops(stops);
                self.u8(u8::from(*overprint));
            }
        }
    }

    fn op(&mut self, op: &Op) {
        match op {
            Op::Page { width, height, bleed } => {
                self.u8(0);
                self.floats(&[*width, *height, *bleed]);
            }
            Op::BeginItem { item } => {
                self.u8(1);
                self.u32(*item);
            }
            Op::EndItem => self.u8(2),
            Op::FillPath { paint, path } => {
                self.u8(3);
                self.paint(paint);
                self.f32s(path);
            }
            Op::GlyphRun { font, size, paint, glyphs, positions, text, ranges } => {
                self.u8(4);
                self.u32(*font);
                self.f32(*size);
                self.paint(paint);
                self.u32(glyphs.len() as u32);
                for g in glyphs {
                    self.0.extend(g.to_le_bytes());
                }
                self.f32s(positions);
                self.bytes(text.as_bytes());
                self.u32(ranges.len() as u32);
                for r in ranges {
                    self.u32(r.start as u32);
                    self.u32(r.end as u32);
                }
            }
            Op::Image { image, transform } => {
                self.u8(5);
                self.u32(*image);
                self.floats(transform);
            }
            Op::PushClip { path, invert } => {
                self.u8(6);
                self.f32s(path);
                self.u8(u8::from(*invert));
            }
            Op::PopClip => self.u8(7),
            Op::StrokePath { paint, width, cap, join, path } => {
                self.u8(8);
                self.paint(paint);
                self.f32(*width);
                self.u32(*cap);
                self.u32(*join);
                self.f32s(path);
            }
            Op::PushLayer { opacity, blend, blur, shadows } => {
                self.u8(9);
                self.f32(*opacity);
                self.u8(*blend as u8);
                self.f32(*blur);
                self.u32(shadows.len() as u32);
                for s in shadows {
                    self.floats(&s.offset);
                    self.f32(s.blur);
                    self.color(&s.color);
                    self.ink(&s.ink);
                }
            }
            Op::PopLayer => self.u8(10),
            Op::PushTransform { transform } => {
                self.u8(11);
                self.floats(transform);
            }
            Op::PopTransform => self.u8(12),
            Op::BeginMask => self.u8(13),
            Op::EndMask => self.u8(14),
            Op::PopMask => self.u8(15),
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn bool(&mut self) -> Option<bool> {
        Some(self.u8()? != 0)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn array<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Some(out)
    }

    fn bytes(&mut self) -> Option<&[u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }

    fn string(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }

    fn many<T>(&mut self, mut f: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = self.u32()? as usize;
        if n > self.0.len() {
            return None;
        }
        (0..n).map(|_| f(self)).collect()
    }

    fn ink(&mut self) -> Option<Ink> {
        Some(match self.u8()? {
            0 => Ink::Rgb,
            1 => Ink::Cmyk(self.array()?),
            2 => Ink::Spot { name: self.string()?, cmyk: self.array()?, tint: self.f32()? },
            _ => return None,
        })
    }

    fn paint(&mut self) -> Option<Paint> {
        Some(match self.u8()? {
            0 => Paint::Solid { color: self.array()?, ink: self.ink()?, overprint: self.bool()? },
            k @ (1 | 2) => {
                let transform = self.array()?;
                let stops =
                    self.many(|r| Some(Stop { at: r.f32()?, color: r.array()?, ink: r.ink()? }))?;
                let overprint = self.bool()?;
                if k == 1 {
                    Paint::Linear { transform, stops, overprint }
                } else {
                    Paint::Radial { transform, stops, overprint }
                }
            }
            _ => return None,
        })
    }

    fn op(&mut self) -> Option<Op> {
        Some(match self.u8()? {
            0 => {
                let [width, height, bleed] = self.array()?;
                Op::Page { width, height, bleed }
            }
            1 => Op::BeginItem { item: self.u32()? },
            2 => Op::EndItem,
            3 => Op::FillPath { paint: self.paint()?, path: self.many(Self::f32)? },
            4 => Op::GlyphRun {
                font: self.u32()?,
                size: self.f32()?,
                paint: self.paint()?,
                glyphs: self.many(|r| Some(u16::from_le_bytes(r.take(2)?.try_into().ok()?)))?,
                positions: self.many(Self::f32)?,
                text: self.string()?,
                ranges: self.many(|r| Some(r.u32()? as usize..r.u32()? as usize))?,
            },
            5 => Op::Image { image: self.u32()?, transform: self.array()? },
            6 => Op::PushClip { path: self.many(Self::f32)?, invert: self.bool()? },
            7 => Op::PopClip,
            8 => Op::StrokePath {
                paint: self.paint()?,
                width: self.f32()?,
                cap: self.u32()?,
                join: self.u32()?,
                path: self.many(Self::f32)?,
            },
            9 => Op::PushLayer {
                opacity: self.f32()?,
                blend: *Blend::ALL.get(usize::from(self.u8()?))?,
                blur: self.f32()?,
                shadows: self.many(|r| {
                    Some(Shadow {
                        offset: r.array()?,
                        blur: r.f32()?,
                        color: r.array()?,
                        ink: r.ink()?,
                    })
                })?,
            },
            10 => Op::PopLayer,
            11 => Op::PushTransform { transform: self.array()? },
            12 => Op::PopTransform,
            13 => Op::BeginMask,
            14 => Op::EndMask,
            15 => Op::PopMask,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Doc;

    #[test]
    fn a_print_job_reads_back_as_it_was_written() {
        for d in [Doc::sample(), crate::examples::poster(), crate::examples::booklet()] {
            let ids: Vec<String> = d.snapshot().pages.iter().map(|p| p.id.clone()).collect();
            let job = d.job(&ids);
            assert_eq!(Job::unpack(&job.pack()), Ok(job));
        }
        let d = Doc::sample();
        let job = d.job(&[d.snapshot().pages[0].id.clone()]);
        let text = |op: &Op| matches!(op, Op::GlyphRun { text, .. } if !text.is_empty());
        assert!(job.pages.iter().flatten().any(text));
        let bytes = job.pack();
        assert!(Job::unpack(&bytes[..bytes.len() - 1]).is_err());
        assert!(Job::unpack(&[bytes.clone(), vec![0]].concat()).is_err());
    }

    #[test]
    fn every_blend_mode_has_its_number() {
        for (i, b) in Blend::ALL.into_iter().enumerate() {
            assert_eq!(b as usize, i);
        }
    }
}
