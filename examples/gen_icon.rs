//! Regenerates `assets/icon.ico` (embedded in the exe) and `assets/logo.png`
//! (used by the README) from the icon code in `src/icon.rs`.
//!
//! ```text
//! cargo run --example gen_icon
//! ```

use std::path::Path;

use valorant_resolution_changer::icon;

const LOGO_SIZE: u32 = 256;

fn main() -> std::io::Result<()> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    std::fs::create_dir_all(&assets)?;

    let ico = icon::encode_ico(&[16, 20, 24, 32, 40, 48, 64, 128, 256]);
    std::fs::write(assets.join("icon.ico"), ico)?;
    println!("wrote {}", assets.join("icon.ico").display());

    let png = encode_png(LOGO_SIZE, &icon::render(LOGO_SIZE));
    std::fs::write(assets.join("logo.png"), png)?;
    println!("wrote {}", assets.join("logo.png").display());
    Ok(())
}

/// Minimal PNG encoder: 8-bit RGBA, zlib with uncompressed (stored) blocks.
fn encode_png(size: u32, rgba: &[u8]) -> Vec<u8> {
    let row_len = size as usize * 4;
    let mut raw = Vec::with_capacity((row_len + 1) * size as usize);
    for row in rgba.chunks(row_len) {
        raw.push(0); // filter: none
        raw.extend_from_slice(row);
    }

    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit, RGBA, deflate, no filter, no interlace

    let mut png = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    for (kind, data) in [(*b"IHDR", ihdr), (*b"IDAT", zlib), (*b"IEND", Vec::new())] {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut chunk = kind.to_vec();
        chunk.extend_from_slice(&data);
        png.extend_from_slice(&chunk);
        png.extend_from_slice(&crc32(&chunk).to_be_bytes());
    }
    png
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
