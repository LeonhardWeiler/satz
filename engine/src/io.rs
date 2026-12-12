use crate::display_list::Op;
use crate::error::Res;
use crate::image::{self, FLAGS, NONE};
use crate::inks::Inks;
use crate::pdf::Export;
use crate::text;
use crate::wire::{Job, Output};

fn local(bytes: &[u8]) -> Res<(Output, Vec<Vec<Op>>)> {
    let Job { meta, mut pages } = Job::unpack(bytes)?;
    text::set_instances(meta.instances);
    let ids: Vec<u32> = meta
        .images
        .iter()
        .map(|(hash, adjust)| image::adjusted(hash, *adjust).unwrap_or(NONE))
        .collect();
    for op in pages.iter_mut().flatten() {
        if let Op::Image { image, .. } = op {
            let flags = *image & FLAGS;
            *image = flags | ids.get((*image & !flags) as usize).copied().unwrap_or(NONE);
        }
    }
    Ok((meta.settings, pages))
}

pub fn pdf(job: &[u8], title: &str, date: &str) -> Res<Vec<u8>> {
    let (s, pages) = local(job)?;
    crate::pdf::pdf(
        &pages,
        &Export {
            preset: s.preset,
            crop_marks: s.crop_marks,
            bleed: s.bleed,
            ppi: s.ppi,
            image_ppi: s.image_ppi,
            jpeg_quality: s.jpeg_quality,
            mode: s.mode,
            title,
            date,
        },
    )
}

pub fn package(
    job: &[u8],
    title: &str,
    date: &str,
    names: Vec<String>,
    mut data: Vec<Vec<u8>>,
) -> Res<Vec<u8>> {
    if let Some(slot) = data.get_mut(1) {
        *slot = pdf(job, title, date)?;
    }
    let files: Vec<_> = names.into_iter().zip(data).collect();
    Ok(crate::zip::zip(&files, date))
}

pub fn png(job: &[u8], ppi: f32) -> Res<Option<Vec<u8>>> {
    Ok(local(job)?.1.first().and_then(|ops| crate::raster::png(ops, ppi)))
}

pub fn inks(job: &[u8], ppi: f32) -> Res<Option<Inks>> {
    Ok(local(job)?.1.first().and_then(|ops| Inks::new(ops, ppi)))
}
