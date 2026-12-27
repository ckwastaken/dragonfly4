use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// Decoded premultiplied RGBA8888 tile image ready for tiling into output backgrounds.
#[derive(Debug, Clone)]
pub struct TileImage {
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
}

impl TileImage {
    /// Locate the default `resources/tiledbackground.png` relative to the working
    /// directory or the executable directory.
    pub fn find_default_path() -> Option<PathBuf> {
        let cwd_candidate = PathBuf::from("resources/tiledbackground.png");
        if cwd_candidate.is_file() {
            return Some(cwd_candidate);
        }

        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().skip(1).take(4) {
                let candidate = ancestor.join("resources/tiledbackground.png");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    /// Load and decode a PNG file into premultiplied RGBA8888 bytes (`[R, G, B, A]`),
    /// matching `wlr`'s `DRM_FORMAT_ABGR8888` pixel buffer layout.
    pub fn load_png(path: &Path) -> Result<Self, String> {
        let file = File::open(path)
            .map_err(|e| format!("failed to open background '{}': {e}", path.display()))?;
        let mut decoder = png::Decoder::new(BufReader::new(file));
        decoder.set_transformations(
            png::Transformations::EXPAND
                | png::Transformations::STRIP_16
                | png::Transformations::ALPHA,
        );

        let mut reader = decoder
            .read_info()
            .map_err(|e| format!("failed to read PNG header '{}': {e}", path.display()))?;

        let buf_size = reader
            .output_buffer_size()
            .ok_or_else(|| format!("PNG output buffer size overflow for '{}'", path.display()))?;
        let mut raw = vec![0u8; buf_size];
        let info = reader
            .next_frame(&mut raw)
            .map_err(|e| format!("failed to decode PNG frame '{}': {e}", path.display()))?;

        let width = i32::try_from(info.width)
            .map_err(|_| format!("PNG width {} exceeds i32", info.width))?;
        let height = i32::try_from(info.height)
            .map_err(|_| format!("PNG height {} exceeds i32", info.height))?;
        if width <= 0 || height <= 0 {
            return Err(format!(
                "PNG '{}' has invalid dimensions {}x{}",
                path.display(),
                width,
                height
            ));
        }

        let bytes = &raw[..info.buffer_size()];
        let pixel_count = (width as usize) * (height as usize);
        let mut rgba = Vec::with_capacity(pixel_count * 4);

        match info.color_type {
            png::ColorType::Rgba => {
                for px in bytes.as_chunks::<4>().0 {
                    rgba.extend_from_slice(&premultiply_rgba(px[0], px[1], px[2], px[3]));
                }
            }
            png::ColorType::Rgb => {
                for px in bytes.as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for px in bytes.as_chunks::<2>().0 {
                    rgba.extend_from_slice(&premultiply_rgba(px[0], px[0], px[0], px[1]));
                }
            }
            png::ColorType::Grayscale => {
                for &g in bytes {
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
            }
            other => {
                return Err(format!(
                    "unsupported PNG color type {other:?} in '{}'",
                    path.display()
                ));
            }
        }

        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    /// Tile this image seamlessly across an output of `(out_w, out_h)` pixels,
    /// starting at `(origin_x, origin_y)` so adjacent monitors stay phase-aligned.
    pub fn tile_for_rect(
        &self,
        origin_x: i32,
        origin_y: i32,
        out_w: i32,
        out_h: i32,
    ) -> Vec<u8> {
        let tw = self.width as usize;
        let th = self.height as usize;
        let ow = out_w.max(1) as usize;
        let oh = out_h.max(1) as usize;

        let mut out = vec![0u8; ow * oh * 4];
        let tile_stride = tw * 4;
        let out_stride = ow * 4;

        let start_x = origin_x.rem_euclid(self.width) as usize;
        let start_y = origin_y.rem_euclid(self.height) as usize;

        for y in 0..oh {
            let sy = (start_y + y) % th;
            let src_row = &self.rgba[sy * tile_stride..(sy + 1) * tile_stride];
            let dst_row = &mut out[y * out_stride..(y + 1) * out_stride];

            let mut dst_x = 0usize;
            let mut src_x = start_x;
            while dst_x < ow {
                let copy_px = (tw - src_x).min(ow - dst_x);
                let dst_byte = dst_x * 4;
                let src_byte = src_x * 4;
                let nbytes = copy_px * 4;
                dst_row[dst_byte..dst_byte + nbytes]
                    .copy_from_slice(&src_row[src_byte..src_byte + nbytes]);
                dst_x += copy_px;
                src_x = 0;
            }
        }

        out
    }
}

#[inline]
fn premultiply_rgba(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
    if a == 255 {
        return [r, g, b, 255];
    }
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let a16 = a as u16;
    [
        ((r as u16 * a16 + 127) / 255) as u8,
        ((g as u16 * a16 + 127) / 255) as u8,
        ((b as u16 * a16 + 127) / 255) as u8,
        a,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_seamlessly_across_arbitrary_dimensions() {
        let tile = TileImage {
            width: 2,
            height: 2,
            rgba: vec![
                10, 0, 0, 255, 20, 0, 0, 255, // row 0
                30, 0, 0, 255, 40, 0, 0, 255, // row 1
            ],
        };
        let tiled = tile.tile_for_rect(1, 0, 3, 3);
        // Row 0 starting at x=1: [20, 10, 20]
        assert_eq!(tiled[0], 20);
        assert_eq!(tiled[4], 10);
        assert_eq!(tiled[8], 20);
        // Row 1 starting at x=1: [40, 30, 40]
        assert_eq!(tiled[12], 40);
        assert_eq!(tiled[16], 30);
        assert_eq!(tiled[20], 40);
        // Row 2 wraps back to row 0: [20, 10, 20]
        assert_eq!(tiled[24], 20);
    }

    #[test]
    fn loads_bundled_tiledbackground_png() {
        let path = Path::new("resources/tiledbackground.png");
        if path.is_file() {
            let img = TileImage::load_png(path).expect("decode resources/tiledbackground.png");
            assert!(img.width > 0 && img.height > 0);
            assert_eq!(img.rgba.len(), (img.width as usize) * (img.height as usize) * 4);
        }
    }
}
