//! The pictures a design keeps: the image files its photos are sewn
//! from, and those laid on the page to draw over.

use crate::geom::Point;
use crate::raster::{Picture, Raster, RasterError, Recent};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

/// A picture's name within its design.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ImageId(pub u64);

/// A picture kept in a design: the image file itself, as it was brought
/// in. It's read once, however often its photo is planned, and a copy of
/// the design shares what was read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Image {
    /// Given by the design when the picture is added (see
    /// [`crate::model::Design::add_image`]).
    pub id: ImageId,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// A PNG, JPEG, BMP or GIF file's bytes (in a design file, as
    /// base64).
    #[serde(with = "base64")]
    data: Arc<Vec<u8>>,
    #[serde(skip)]
    kept: Kept,
}

/// Lines of sewing over a picture, mm from its top left.
pub(crate) type Lines = Vec<Vec<Point>>;

/// What's been made from a picture's file, to make once.
#[derive(Clone, Default)]
struct Kept(Arc<Made>);

struct Made {
    picture: OnceLock<Result<Arc<Picture>, RasterError>>,
    /// The last lines sewn from it that are slow to make, each by the
    /// size and settings it was made for.
    lines: Recent<Vec<u64>, Arc<Lines>>,
}

impl Default for Made {
    fn default() -> Self {
        Made {
            picture: OnceLock::new(),
            lines: Recent::new(2),
        }
    }
}

/// (Two pictures are the same when their files are, whatever has been
/// made from them.)
impl PartialEq for Kept {
    fn eq(&self, _: &Kept) -> bool {
        true
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.picture.get().is_some() {
            "read"
        } else {
            "unread"
        })
    }
}

impl Image {
    /// A picture not yet in a design.
    pub fn new(name: impl Into<String>, file: Vec<u8>) -> Image {
        Image {
            id: ImageId(0),
            name: name.into(),
            data: Arc::new(file),
            kept: Kept::default(),
        }
    }

    /// The image file's bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The picture as stitches read it. Its file is read the first time
    /// this is asked, and never again (one that can't be read is known
    /// not to read).
    pub fn picture(&self) -> Result<Arc<Picture>, RasterError> {
        self.kept
            .0
            .picture
            .get_or_init(|| Raster::decode(&self.data).map(|raster| Arc::new(Picture::of(&raster))))
            .clone()
    }

    /// Lines made from this picture before, by what they were made for.
    pub(crate) fn kept_lines(&self, key: &Vec<u64>) -> Option<Arc<Lines>> {
        self.kept.0.lines.get(key)
    }

    pub(crate) fn keep_lines(&self, key: Vec<u64>, lines: Arc<Lines>) {
        self.kept.0.lines.put(key, lines);
    }
}

/// Bytes as base64 text, for a design file.
mod base64 {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;

    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    pub fn encode(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().fold(0u32, |n, &b| n << 8 | u32::from(b)) << (8 * (3 - chunk.len()));
            for k in 0..4 {
                if k <= chunk.len() {
                    out.push(ALPHABET[(n >> (18 - 6 * k) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    /// None for text that isn't base64. Line breaks and missing padding
    /// are let pass.
    pub fn decode(text: &str) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(text.len() / 4 * 3);
        let (mut bits, mut count) = (0u32, 0u32);
        for c in text.bytes() {
            let six = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' => break,
                c if c.is_ascii_whitespace() => continue,
                _ => return None,
            };
            bits = bits << 6 | u32::from(six);
            count += 6;
            if count >= 8 {
                count -= 8;
                out.push((bits >> count) as u8);
            }
        }
        Some(out)
    }

    pub fn serialize<S: Serializer>(bytes: &Arc<Vec<u8>>, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Arc<Vec<u8>>, D::Error> {
        let text = String::deserialize(deserializer)?;
        decode(&text)
            .map(Arc::new)
            .ok_or_else(|| serde::de::Error::custom("a picture that isn't base64"))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn bytes_come_back_from_their_text() {
            for (bytes, text) in [
                (&b""[..], ""),
                (b"f", "Zg=="),
                (b"fo", "Zm8="),
                (b"foo", "Zm9v"),
                (b"foob", "Zm9vYg=="),
            ] {
                assert_eq!(encode(bytes), text);
                assert_eq!(decode(text).as_deref(), Some(bytes));
            }
            let all: Vec<u8> = (0..=255).collect();
            assert_eq!(decode(&encode(&all)), Some(all));
            assert_eq!(decode("Zm9v\nYg").as_deref(), Some(&b"foob"[..]));
            assert_eq!(decode("Zm9v!"), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::testing::png;

    #[test]
    fn a_picture_is_read_once_and_a_copy_shares_it() {
        let image = Image::new("spot", png(&Raster::from_fn(4, 2, |x, _| [x as u8 * 60, 0, 0, 255])));
        let copy = image.clone();
        let read = image.picture().unwrap();
        assert_eq!(read.size(), (4, 2));
        assert!(Arc::ptr_eq(&read, &copy.picture().unwrap()));
        assert_eq!(image, copy);
        // One that can't be read says so, each time.
        let broken = Image::new("", b"nothing".to_vec());
        assert_eq!(broken.picture().err(), Some(RasterError::NotAPicture));
        assert_eq!(broken.picture().err(), Some(RasterError::NotAPicture));
        assert_ne!(broken, image);
    }

    #[test]
    fn a_picture_is_kept_in_a_file_as_text() {
        let image = Image {
            id: ImageId(3),
            ..Image::new("spot", vec![1, 2, 3, 250])
        };
        let text = serde_json::to_string(&image).unwrap();
        assert_eq!(text, r#"{"id":3,"name":"spot","data":"AQID+g=="}"#);
        let back: Image = serde_json::from_str(&text).unwrap();
        assert_eq!(back, image);
        assert_eq!(back.data(), &[1, 2, 3, 250]);
        assert!(serde_json::from_str::<Image>(r#"{"id":3,"data":"?"}"#).is_err());
    }
}
