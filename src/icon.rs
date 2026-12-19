//! The app icon, drawn in code so it stays sharp at every size.
//!
//! A blue rounded tile with a monitor and a horizontal "stretch" arrow.
//! [`render`] gives RGBA pixels for the window icon and the header logo;
//! [`encode_ico`] packs several sizes into the `.ico` embedded in the exe
//! (regenerate it with `cargo run --example gen_icon`).

type V2 = (f32, f32);

const TOP: [f32; 3] = [59.0, 130.0, 246.0]; // #3B82F6
const BOTTOM: [f32; 3] = [29.0, 78.0, 216.0]; // #1D4ED8

fn sd_round_box(p: V2, center: V2, half: V2, radius: f32) -> f32 {
    let qx = (p.0 - center.0).abs() - half.0 + radius;
    let qy = (p.1 - center.1).abs() - half.1 + radius;
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - radius
}

fn sd_segment(p: V2, a: V2, b: V2) -> f32 {
    let (pax, pay) = (p.0 - a.0, p.1 - a.1);
    let (bax, bay) = (b.0 - a.0, b.1 - a.1);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

/// Coverage of a shape at signed distance `d`, anti-aliased over `aa`.
fn coverage(d: f32, aa: f32) -> f32 {
    (0.5 - d / aa).clamp(0.0, 1.0)
}

/// Renders the icon as `size` × `size` straight (non-premultiplied) RGBA.
pub fn render(size: u32) -> Vec<u8> {
    let dim = size.max(1);
    let scale = dim as f32;
    let aa = 1.0 / scale;
    // Keep strokes at least ~1.3 px wide so the 16 px icon stays legible.
    let stroke = 0.058_f32.max(1.3 / scale);
    let half = stroke / 2.0;

    let mut out = Vec::with_capacity((dim * dim * 4) as usize);
    for row in 0..dim {
        for col in 0..dim {
            let p = ((col as f32 + 0.5) / scale, (row as f32 + 0.5) / scale);

            let tile = coverage(sd_round_box(p, (0.5, 0.5), (0.48, 0.48), 0.22), aa);

            let screen = sd_round_box(p, (0.5, 0.43), (0.30, 0.20), 0.05).abs() - half;
            let neck = sd_round_box(p, (0.5, 0.705), (0.032, 0.05), 0.0);
            let base = sd_segment(p, (0.37, 0.765), (0.63, 0.765)) - half;
            let shaft = sd_segment(p, (0.31, 0.43), (0.69, 0.43)) - half;
            let heads = [
                sd_segment(p, (0.31, 0.43), (0.375, 0.365)),
                sd_segment(p, (0.31, 0.43), (0.375, 0.495)),
                sd_segment(p, (0.69, 0.43), (0.625, 0.365)),
                sd_segment(p, (0.69, 0.43), (0.625, 0.495)),
            ]
            .into_iter()
            .fold(f32::MAX, f32::min)
                - half;
            let glyph_d = screen.min(neck).min(base).min(shaft).min(heads);
            let glyph = coverage(glyph_d, aa);

            for (top, bottom) in TOP.iter().zip(BOTTOM) {
                let bg = top + (bottom - top) * p.1;
                let channel = bg + (255.0 - bg) * glyph;
                out.push(channel.round().clamp(0.0, 255.0) as u8);
            }
            out.push((tile * 255.0).round() as u8);
        }
    }
    out
}

/// Packs the icon at each of `sizes` (1 to 256) into a Windows `.ico` file,
/// using uncompressed 32-bit DIB images.
pub fn encode_ico(sizes: &[u32]) -> Vec<u8> {
    let sizes: Vec<u32> = sizes.iter().map(|s| (*s).clamp(1, 256)).collect();
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| dib(s, &render(s))).collect();

    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());

    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&size, image) in sizes.iter().zip(&images) {
        let dim = if size >= 256 { 0 } else { size as u8 };
        ico.extend_from_slice(&[dim, dim, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes()); // color planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        ico.extend_from_slice(&(image.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += image.len() as u32;
    }
    for image in images {
        ico.extend_from_slice(&image);
    }
    ico
}

/// BITMAPINFOHEADER + bottom-up BGRA pixels + empty AND mask.
fn dib(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mask_row = size.div_ceil(32) * 4;
    let mut out = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // XOR + AND
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(size * size * 4 + mask_row * size).to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolution and palette fields
    for y in (0..size).rev() {
        let row = &rgba[(y * size * 4) as usize..((y + 1) * size * 4) as usize];
        for &[r, g, b, a] in row.as_chunks::<4>().0 {
            out.extend_from_slice(&[b, g, r, a]);
        }
    }
    out.resize(out.len() + (mask_row * size) as usize, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_expected_pixels() {
        let px = render(64);
        assert_eq!(px.len(), 64 * 64 * 4);
        // Corner is outside the rounded tile.
        assert_eq!(px[3], 0);
        // Centre of the tile is opaque.
        let mid = (32 * 64 + 20) * 4;
        assert_eq!(px[mid + 3], 255);
    }

    #[test]
    fn ico_header_and_directory() {
        let ico = encode_ico(&[16, 256]);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(ico[6], 16);
        assert_eq!(ico[22], 0, "256 px is stored as 0");
        let first_offset = u32::from_le_bytes([ico[18], ico[19], ico[20], ico[21]]);
        assert_eq!(first_offset, 6 + 32);
        let first_len = u32::from_le_bytes([ico[14], ico[15], ico[16], ico[17]]);
        assert_eq!(first_len, 40 + 16 * 16 * 4 + 4 * 16);
    }
}
