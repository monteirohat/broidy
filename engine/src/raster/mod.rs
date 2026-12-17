//! Pictures: an image file read into pixels, and the pixels as stitches
//! read them (how dark, and which of them is the picture's subject).
//!
//! Nothing here knows about thread. It stands beside [`crate::geom`],
//! under everything else.

mod adjust;
mod bmp;
mod edges;
mod gif;
mod matte;
mod picture;
mod recent;
pub(crate) mod strands;

pub(crate) use edges::edges;
pub use matte::{Matte, model_input};
pub use picture::{Mask, Picture, Tone, Toned};
pub(crate) use recent::Recent;

/// A picture as pixels: red, green, blue and how solid, a byte each, row
/// by row from the top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Why an image file couldn't be read.
#[derive(Clone, Debug, PartialEq)]
pub enum RasterError {
    /// Not a PNG, a JPEG, a BMP or a GIF.
    NotAPicture,
    /// More pixels than [`MOST_PIXELS`].
    TooBig,
    /// Damaged, in the decoder's words.
    Malformed(String),
}

impl std::fmt::Display for RasterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RasterError::NotAPicture => write!(f, "it's not a PNG, a JPEG, a BMP or a GIF"),
            RasterError::TooBig => write!(f, "it has more than {} million pixels", MOST_PIXELS / 1_000_000),
            RasterError::Malformed(why) => write!(f, "the file is damaged ({why})"),
        }
    }
}

impl std::error::Error for RasterError {}

/// The most pixels a picture may have: far more than stitches can show.
pub const MOST_PIXELS: u64 = 120_000_000;

/// What the names of the picture files that are read end in (see
/// [`Raster::decode`], which tells them by how they start).
pub const FILE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "bmp", "gif"];

impl Raster {
    /// Pixels the app has decoded itself. None unless there are
    /// `width` × `height` of them, four bytes each, and at least one.
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Option<Raster> {
        let pixels = u64::from(width) * u64::from(height);
        (pixels > 0 && pixels * 4 == rgba.len() as u64).then_some(Raster { width, height, rgba })
    }

    /// A picture of `width` × `height` pixels, each as `at` gives it
    /// (across, down).
    pub fn from_fn(width: u32, height: u32, at: impl Fn(u32, u32) -> [u8; 4]) -> Raster {
        let (width, height) = (width.max(1), height.max(1));
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&at(x, y));
            }
        }
        Raster { width, height, rgba }
    }

    /// Reads a PNG, JPEG, BMP or GIF file (of a GIF that moves, where
    /// it starts). A photo turned in the camera comes out the way up it
    /// was taken.
    pub fn decode(bytes: &[u8]) -> Result<Raster, RasterError> {
        if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            decode_png(bytes)
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            decode_jpeg(bytes)
        } else if bytes.starts_with(b"BM") {
            bmp::decode(bytes)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            gif::decode(bytes)
        } else {
            Err(RasterError::NotAPicture)
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    /// The picture as a PNG file's bytes, to keep (a part cut out of a
    /// photo, say, as the photo's own picture). Nothing is written
    /// anywhere.
    pub fn png(&self) -> Vec<u8> {
        fn written(raster: &Raster, out: &mut Vec<u8>) -> Result<(), png::EncodingError> {
            let mut encoder = png::Encoder::new(out, raster.width, raster.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            // (Quick to write, and small enough: a photo's part is
            // written again each time its frame is moved.)
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(&raster.rgba)?;
            writer.finish()
        }
        let mut out = Vec::new();
        // (Into memory, where nothing goes wrong but running out of it.)
        match written(self, &mut out) {
            Ok(()) => out,
            Err(_) => Vec::new(),
        }
    }

    /// The picture turned the way a camera's note (EXIF orientation, 1
    /// to 8) says it was taken.
    fn oriented(self, orientation: u16) -> Raster {
        if !(2..=8).contains(&orientation) {
            return self;
        }
        let (w, h) = (self.width, self.height);
        let turned = orientation >= 5;
        let (ow, oh) = if turned { (h, w) } else { (w, h) };
        Raster::from_fn(ow, oh, |x, y| {
            let (sx, sy) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            self.pixel(sx, sy)
        })
    }
}

fn sized(width: u32, height: u32) -> Result<(), RasterError> {
    match u64::from(width) * u64::from(height) {
        0 => Err(RasterError::Malformed("no pixels".into())),
        n if n > MOST_PIXELS => Err(RasterError::TooBig),
        _ => Ok(()),
    }
}

fn decode_png(bytes: &[u8]) -> Result<Raster, RasterError> {
    let bad = |e: png::DecodingError| RasterError::Malformed(e.to_string());
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // Palettes, 16 bits and odd depths all to 8 bits a channel.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_limits(png::Limits {
        bytes: MOST_PIXELS as usize * 4,
    });
    let mut reader = decoder.read_info().map_err(bad)?;
    let (width, height) = (reader.info().width, reader.info().height);
    sized(width, height)?;
    let mut buffer = vec![0; reader.output_buffer_size().ok_or(RasterError::TooBig)?];
    let frame = reader.next_frame(&mut buffer).map_err(bad)?;
    let data = &buffer[..frame.buffer_size()];
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Indexed => return Err(RasterError::Malformed("a palette left unread".into())),
    };
    Raster::from_rgba(width, height, rgba).ok_or_else(|| RasterError::Malformed("pixels missing".into()))
}

fn decode_jpeg(bytes: &[u8]) -> Result<Raster, RasterError> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let bad = |e: zune_jpeg::errors::DecodeErrors| RasterError::Malformed(e.to_string());
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(bad)?;
    let info = decoder
        .info()
        .ok_or_else(|| RasterError::Malformed("no header".into()))?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    sized(width, height)?;
    let orientation = decoder.exif().and_then(|e| exif_orientation(e)).unwrap_or(1);
    let rgba = decoder.decode().map_err(bad)?;
    let raster =
        Raster::from_rgba(width, height, rgba).ok_or_else(|| RasterError::Malformed("pixels missing".into()))?;
    Ok(raster.oriented(orientation))
}

/// The orientation a camera noted (EXIF tag 0x0112), from the note's
/// bytes as a JPEG keeps them: a TIFF header and its first directory.
fn exif_orientation(tiff: &[u8]) -> Option<u16> {
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |at: usize| {
        let b = tiff.get(at..at + 2)?;
        Some(if little {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |at: usize| {
        let b = tiff.get(at..at + 4)?;
        let b = [b[0], b[1], b[2], b[3]];
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let directory = u32_at(4)? as usize;
    let entries = u16_at(directory)? as usize;
    (0..entries.min(512))
        .map(|k| directory + 2 + k * 12)
        .find(|&at| u16_at(at) == Some(0x0112))
        .and_then(|at| u16_at(at + 8))
        .filter(|o| (1..=8).contains(o))
}

#[cfg(test)]
pub(crate) mod testing {
    use super::Raster;

    /// A picture of seven by five, in five colors striped aslant.
    pub fn striped() -> Raster {
        const COLORS: [[u8; 4]; 5] = [
            [200, 30, 40, 255],
            [20, 120, 220, 255],
            [250, 250, 250, 255],
            [10, 10, 10, 255],
            [240, 200, 0, 255],
        ];
        Raster::from_fn(7, 5, |x, y| COLORS[((x + 2 * y) % 5) as usize])
    }

    /// A file's bytes, from how they're written out (two letters a
    /// byte, and room between let pass).
    pub fn bytes(written: &str) -> Vec<u8> {
        let digits: Vec<u8> = written.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
        digits
            .chunks(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    /// A raster as a PNG file's bytes.
    pub fn png(raster: &Raster) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, raster.width(), raster.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(raster.rgba()).unwrap();
        writer.finish().unwrap();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_png_reads_back_as_the_pixels_it_was_written_from() {
        let drawn = Raster::from_fn(5, 3, |x, y| {
            [x as u8 * 40, y as u8 * 80, 7, if x == 0 { 0 } else { 255 }]
        });
        let read = Raster::decode(&testing::png(&drawn)).unwrap();
        assert_eq!(read, drawn);
        assert_eq!(read.pixel(4, 2), [160, 160, 7, 255]);
    }

    #[test]
    fn a_picture_kept_as_a_png_reads_back_as_itself() {
        let drawn = Raster::from_fn(37, 21, |x, y| {
            [
                (x * 7) as u8,
                (y * 12) as u8,
                (x * y) as u8,
                if (x + y) % 5 == 0 { 0 } else { 255 },
            ]
        });
        let file = drawn.png();
        assert!(
            file.starts_with(&[0x89, b'P', b'N', b'G']),
            "{:?}",
            &file[..file.len().min(8)]
        );
        assert_eq!(Raster::decode(&file).unwrap(), drawn);
    }

    #[test]
    fn a_png_without_color_or_without_alpha_is_filled_in() {
        for (color, bytes, want) in [
            (
                png::ColorType::Grayscale,
                vec![10u8, 200],
                [[10, 10, 10, 255], [200, 200, 200, 255]],
            ),
            (
                png::ColorType::GrayscaleAlpha,
                vec![10, 128, 200, 0],
                [[10, 10, 10, 128], [200, 200, 200, 0]],
            ),
            (
                png::ColorType::Rgb,
                vec![1, 2, 3, 4, 5, 6],
                [[1, 2, 3, 255], [4, 5, 6, 255]],
            ),
        ] {
            let mut file = Vec::new();
            let mut encoder = png::Encoder::new(&mut file, 2, 1);
            encoder.set_color(color);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&bytes).unwrap();
            writer.finish().unwrap();
            let read = Raster::decode(&file).unwrap();
            assert_eq!([read.pixel(0, 0), read.pixel(1, 0)], want, "{color:?}");
        }
    }

    #[test]
    fn a_jpeg_reads_as_its_pixels() {
        // 16 by 8, its left half dark and its right half light.
        let read = Raster::decode(include_bytes!("testdata/halves.jpg")).unwrap();
        assert_eq!((read.width(), read.height()), (16, 8));
        let (dark, light) = (read.pixel(2, 4), read.pixel(13, 4));
        assert!(dark[0] < 60 && light[0] > 200 && dark[3] == 255, "{dark:?} {light:?}");
    }

    #[test]
    fn what_isnt_a_picture_is_refused_not_guessed_at() {
        assert_eq!(Raster::decode(b"not a picture"), Err(RasterError::NotAPicture));
        assert_eq!(Raster::decode(&[]), Err(RasterError::NotAPicture));
        assert!(matches!(
            Raster::decode(&[0x89, b'P', b'N', b'G', 1, 2, 3]),
            Err(RasterError::Malformed(_))
        ));
        assert!(matches!(
            Raster::decode(&[0xFF, 0xD8, 0xFF, 0xD9]),
            Err(RasterError::Malformed(_))
        ));
        assert_eq!(Raster::from_rgba(2, 2, vec![0; 15]), None);
        assert_eq!(Raster::from_rgba(0, 2, vec![]), None);
    }

    #[test]
    fn a_photo_is_turned_the_way_the_camera_says() {
        // Two pixels across: red on the left, blue on the right.
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let taken = || Raster::from_fn(2, 1, |x, _| if x == 0 { red } else { blue });
        assert_eq!(taken().oriented(1), taken());
        let mirrored = taken().oriented(2);
        assert_eq!((mirrored.pixel(0, 0), mirrored.pixel(1, 0)), (blue, red));
        assert_eq!(taken().oriented(3), mirrored);
        // A quarter turn clockwise: what was on the left is at the top.
        let turned = taken().oriented(6);
        assert_eq!((turned.width(), turned.height()), (1, 2));
        assert_eq!((turned.pixel(0, 0), turned.pixel(0, 1)), (red, blue));
        let other = taken().oriented(8);
        assert_eq!((other.pixel(0, 0), other.pixel(0, 1)), (blue, red));
        // Every way has all the pixels.
        for o in 1..=8 {
            assert_eq!(taken().oriented(o).rgba().len(), 8);
        }
    }

    #[test]
    fn the_cameras_note_is_read_in_either_byte_order() {
        // A header, one directory at 8, with one entry: orientation 6.
        let little = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0,
        ];
        let big = [
            b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0,
        ];
        assert_eq!(exif_orientation(&little), Some(6));
        assert_eq!(exif_orientation(&big), Some(6));
        assert_eq!(exif_orientation(&little[..12]), None);
        assert_eq!(exif_orientation(b"nonsense"), None);
    }
}
