use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::{DeflateEncoder, ZlibEncoder};
use std::io::{Read, Write};

pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut e = DeflateEncoder::new(Vec::new(), Compression::new(6));
    e.write_all(data).expect("writing into a Vec");
    e.finish().expect("writing into a Vec")
}

pub fn zlib(data: &[u8]) -> Vec<u8> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::new(6));
    e.write_all(data).expect("writing into a Vec");
    e.finish().expect("writing into a Vec")
}

pub fn inflate(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    DeflateDecoder::new(data).read_to_end(&mut out)?;
    Ok(out)
}
