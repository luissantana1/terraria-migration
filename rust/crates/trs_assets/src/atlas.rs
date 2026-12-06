//! Edge extrusion for the texture atlas (PLATFORM_ARCHITECTURE.md §6.4), done on the asset thread: nearest or linear
//! sampling at a sprite's border never picks up its neighbour. The packer itself is `trs_render::atlas`.

use crate::Texture;

/// Pixels of extruded border around each texture in the atlas.
pub const PAD: u32 = 2;

/// The texture with `pad` pixels of border, each border pixel copying the nearest edge pixel.
pub fn extrude(t: &Texture, pad: u32) -> Texture {
    let (w, h) = (t.width as usize, t.height as usize);
    let p = pad as usize;
    let (ow, oh) = (w + 2 * p, h + 2 * p);
    let mut out = vec![0u8; ow * oh * 4];
    for oy in 0..oh {
        let sy = oy.saturating_sub(p).min(h - 1);
        let src_row = &t.rgba[sy * w * 4..(sy + 1) * w * 4];
        let dst_row = &mut out[oy * ow * 4..(oy + 1) * ow * 4];
        let (left, rest) = dst_row.split_at_mut(p * 4);
        let (middle, right) = rest.split_at_mut(w * 4);
        middle.copy_from_slice(src_row);
        for px in left.chunks_exact_mut(4) {
            px.copy_from_slice(&src_row[..4]);
        }
        for px in right.chunks_exact_mut(4) {
            px.copy_from_slice(&src_row[(w - 1) * 4..]);
        }
    }
    Texture { width: ow as u32, height: oh as u32, rgba: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrusion_copies_edges() {
        // 2×1: red, blue.
        let t = Texture { width: 2, height: 1, rgba: vec![255, 0, 0, 255, 0, 0, 255, 255] };
        let e = extrude(&t, 2);
        assert_eq!((e.width, e.height), (6, 5));
        let px = |x: usize, y: usize| &e.rgba[(y * 6 + x) * 4..][..4];
        for y in 0..5 {
            assert_eq!(px(0, y), [255, 0, 0, 255]);
            assert_eq!(px(2, y), [255, 0, 0, 255]);
            assert_eq!(px(3, y), [0, 0, 255, 255]);
            assert_eq!(px(5, y), [0, 0, 255, 255]);
        }
    }
}
