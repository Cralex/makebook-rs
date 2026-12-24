//! Pictures for books: PNG, BMP and JPEG files decoded to RGB.

use std::path::Path;

use crate::Error;

/// A decoded picture, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<(u8, u8, u8)>,
}

impl Image {
    /// Decode a PNG, BMP (uncompressed) or JPEG file. Transparent pixels
    /// are drawn over black.
    pub fn decode(data: &[u8]) -> Result<Image, Error> {
        if data.starts_with(b"\x89PNG") {
            decode_png(data)
        } else if data.starts_with(b"BM") {
            let (width, height, rgb) = decode_bmp(data).ok_or_else(|| Error::Unsupported("this kind of BMP file".into()))?;
            Ok(Image { width, height, rgb })
        } else if data.starts_with(&[0xFF, 0xD8]) {
            decode_jpeg(data)
        } else {
            Err(Error::Unsupported("picture format (PNG, BMP and JPEG only)".into()))
        }
    }

    pub fn open(path: &Path) -> Result<Image, Error> {
        let data = std::fs::read(path).map_err(|e| Error::Format(format!("can't read {}: {e}", path.display())))?;
        Image::decode(&data).map_err(|e| Error::Format(format!("{}: {e}", path.display())))
    }

    /// The pixels as the GBA's BGR555, rounding each channel to 5 bits.
    pub fn bgr555(&self) -> Vec<u16> {
        let c = |v: u8| (u16::from(v) * 31 + 127) / 255;
        self.rgb.iter().map(|&(r, g, b)| c(b) << 10 | c(g) << 5 | c(r)).collect()
    }
}

fn decode_png(data: &[u8]) -> Result<Image, Error> {
    let bad = |e: png::DecodingError| Error::Format(format!("PNG: {e}"));
    let mut d = png::Decoder::new(std::io::Cursor::new(data));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().map_err(bad)?;
    let mut buf = vec![0; r.output_buffer_size().ok_or_else(|| Error::Format("PNG too large".into()))?];
    let info = r.next_frame(&mut buf).map_err(bad)?;
    let (w, h) = (info.width, info.height);
    let px = &buf[..info.buffer_size()];
    let over_black = |v: u8, a: u8| (u16::from(v) * u16::from(a) / 255) as u8;
    let rgb = match info.color_type {
        png::ColorType::Rgb => px.chunks_exact(3).map(|p| (p[0], p[1], p[2])).collect(),
        png::ColorType::Rgba => px.chunks_exact(4).map(|p| (over_black(p[0], p[3]), over_black(p[1], p[3]), over_black(p[2], p[3]))).collect(),
        png::ColorType::Grayscale => px.iter().map(|&v| (v, v, v)).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks_exact(2).map(|p| { let v = over_black(p[0], p[1]); (v, v, v) }).collect(),
        png::ColorType::Indexed => return Err(Error::Unsupported("indexed PNG".into())),
    };
    Ok(Image { width: w, height: h, rgb })
}

fn decode_jpeg(data: &[u8]) -> Result<Image, Error> {
    let mut d = jpeg_decoder::Decoder::new(data);
    let px = d.decode().map_err(|e| Error::Format(format!("JPEG: {e}")))?;
    let info = d.info().ok_or_else(|| Error::Format("JPEG has no picture".into()))?;
    let rgb = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => px.chunks_exact(3).map(|p| (p[0], p[1], p[2])).collect(),
        jpeg_decoder::PixelFormat::L8 => px.iter().map(|&v| (v, v, v)).collect(),
        jpeg_decoder::PixelFormat::L16 => px.chunks_exact(2).map(|p| (p[0], p[0], p[0])).collect(),
        jpeg_decoder::PixelFormat::CMYK32 => px
            .chunks_exact(4)
            .map(|p| {
                let k = u16::from(255 - p[3]);
                let ch = |c: u8| (u16::from(255 - c) * k / 255) as u8;
                (ch(p[0]), ch(p[1]), ch(p[2]))
            })
            .collect(),
    };
    Ok(Image { width: u32::from(info.width), height: u32::from(info.height), rgb })
}

/// Width, height and RGB pixels, top row first.
pub(crate) type Bitmap = (u32, u32, Vec<(u8, u8, u8)>);

/// Decode an uncompressed BMP (1, 4, 8 or 24 bits per pixel) to RGB
/// pixels, top row first.
pub(crate) fn decode_bmp(d: &[u8]) -> Option<Bitmap> {
    let u16_at = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let data_at = u32_at(10)? as usize;
    let header_len = u32_at(14)? as usize;
    let width = i32::from_le_bytes(d.get(18..22)?.try_into().ok()?);
    let height = i32::from_le_bytes(d.get(22..26)?.try_into().ok()?);
    let bpp = u16_at(28)?;
    if u32_at(30)? != 0 || width <= 0 || height == 0 {
        return None; // compressed or invalid
    }
    let (w, h) = (width as usize, height.unsigned_abs() as usize);
    let palette: Vec<(u8, u8, u8)> = if bpp <= 8 {
        let n = match u32_at(46)? { 0 => 1usize << bpp, n => n as usize };
        (0..n)
            .map(|i| {
                let o = 14 + header_len + 4 * i;
                Some((*d.get(o + 2)?, *d.get(o + 1)?, *d.get(o)?))
            })
            .collect::<Option<_>>()?
    } else {
        Vec::new()
    };
    let row_len = (w * usize::from(bpp)).div_ceil(32) * 4;
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let src_row = if height > 0 { h - 1 - y } else { y };
        let row = d.get(data_at + src_row * row_len..data_at + (src_row + 1) * row_len)?;
        for x in 0..w {
            let px = match bpp {
                24 => (row[3 * x + 2], row[3 * x + 1], row[3 * x]),
                8 => *palette.get(usize::from(row[x]))?,
                4 => *palette.get(usize::from(row[x / 2] >> (4 * (1 - x % 2)) & 0xF))?,
                1 => *palette.get(usize::from(row[x / 8] >> (7 - x % 8) & 1))?,
                _ => return None,
            };
            out.push(px);
        }
    }
    Some((w as u32, h as u32, out))
}

