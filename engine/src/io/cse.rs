//! Coloreel's CSE read: the design file of a unit that colors a white
//! thread as it's sewn.
//!
//! As Coloreel's file format specification has it, a CSE is a zip
//! archive: the stitches as a Tajima DST, a `Manifest.xml` that names
//! the archive's other files, a `Palette.xml` of swatches (colors in
//! CIELAB under D50 light, and gradients and stripes made of them), and
//! for each thread of the DST a file that says which swatch each
//! stretch of its stitches is sewn in.
//!
//! A thread that changes color as it goes is something only such a unit
//! sews. Read here, each stretch of one color is a thread of its own,
//! and a gradient or stripes are one flat color.

use super::zip::{Filed, unzip};
use crate::formats::{Command, Format, Op, ReadError, STAND_INS, Stream, read_stream};
use crate::model::Color;
use crate::plan::StitchPlan;
use std::collections::HashMap;
use usvg::roxmltree::{Document, Node};

/// A swatch of the palette; a gradient's and a stripe's are other
/// swatches, by name.
enum Swatch {
    Lab([f64; 3]),
    /// Each stop: where along it (0 to 1), and the swatch there.
    Gradient(Vec<(f64, String)>),
    /// Each stripe: how long it is, where it says, and its swatch.
    Striped(Vec<(f64, String)>),
}

/// A color measured in CIELAB under D50 light, as a screen shows it.
fn shown(lab: [f64; 3]) -> Color {
    let fy = (lab[0] + 16.0) / 116.0;
    let (fx, fz) = (fy + lab[1] / 500.0, fy - lab[2] / 200.0);
    let back = |t: f64| {
        if t.powi(3) > 216.0 / 24389.0 {
            t.powi(3)
        } else {
            (116.0 * t - 16.0) * 27.0 / 24389.0
        }
    };
    // Under D50, then as the eye would see it under a screen's D65
    // (Bradford's adaptation).
    let (x, y, z) = (back(fx) * 0.96422, back(fy), back(fz) * 0.82521);
    let (x, y, z) = (
        0.9555766 * x - 0.0230393 * y + 0.0631636 * z,
        -0.0282895 * x + 1.0099416 * y + 0.0210077 * z,
        0.0122982 * x - 0.0204830 * y + 1.3299098 * z,
    );
    let screen = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        let c = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (c * 255.0).round() as u8
    };
    Color::rgb(
        screen(3.2404542 * x - 1.5371385 * y - 0.4985314 * z),
        screen(-0.9692660 * x + 1.8760108 * y + 0.0415560 * z),
        screen(0.0556434 * x - 0.2040259 * y + 1.0572252 * z),
    )
}

/// An archive's file as text: UTF-8, or UTF-16 where it starts by
/// saying so.
fn text(bytes: &[u8]) -> String {
    let wide = |pair: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|&b| pair(b)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)).into_owned(),
    }
}

fn is(node: &Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name().eq_ignore_ascii_case(name)
}

/// What the first `name` under `node` says.
fn said<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.descendants()
        .find(|n| is(n, name))
        .and_then(|n| n.text())
        .map(str::trim)
}

fn number(node: Node, name: &str) -> Option<f64> {
    said(node, name)?.parse().ok().filter(|v: &f64| v.is_finite())
}

/// The file called `name` in the archive, whatever folder it's in and
/// whatever its case.
fn filed<'a>(files: &'a [Filed], name: &str) -> Option<&'a Filed> {
    let last = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or(path).to_ascii_lowercase();
    files.iter().find(|file| last(&file.name) == last(name))
}

/// A palette's swatches, by name.
fn palette(xml: &str) -> HashMap<String, Swatch> {
    let mut swatches = HashMap::new();
    let Ok(document) = Document::parse(xml) else {
        return swatches;
    };
    for node in document.descendants() {
        let Some(id) = node.attributes().find(|a| a.name().eq_ignore_ascii_case("id")) else {
            continue;
        };
        let swatch = if is(&node, "LabColor") {
            let part = |name: &str| number(node, name).unwrap_or(0.0);
            Swatch::Lab([part("L"), part("A"), part("B")])
        } else if is(&node, "Gradient") {
            Swatch::Gradient(
                (node.descendants())
                    .filter(|stop| is(stop, "GradientStop"))
                    .filter_map(|stop| Some((number(stop, "Position")?, said(stop, "Swatch")?.to_string())))
                    .collect(),
            )
        } else if is(&node, "Striped") {
            Swatch::Striped(
                (node.descendants())
                    .filter(|n| n.is_element() && n.tag_name().name().to_ascii_lowercase().ends_with("stripe"))
                    .filter_map(|stripe| {
                        let long = (stripe.descendants())
                            .filter(|n| {
                                n.is_element() && n.tag_name().name().to_ascii_lowercase().starts_with("length")
                            })
                            .find_map(|n| n.text()?.trim().parse::<f64>().ok())
                            .filter(|long| long.is_finite() && *long > 0.0);
                        Some((long.unwrap_or(0.0), said(stripe, "Swatch")?.to_string()))
                    })
                    .collect(),
            )
        } else {
            continue;
        };
        swatches.insert(id.value().to_string(), swatch);
    }
    swatches
}

/// A swatch as one color, in CIELAB, and whether it was more than one:
/// a gradient is what it is half way along, and stripes are the
/// longest of them (the first, of stripes as long as each other). None,
/// of a swatch that isn't in the palette.
fn flat(swatches: &HashMap<String, Swatch>, name: &str, deep: usize) -> Option<([f64; 3], bool)> {
    // (A swatch made of itself goes nowhere.)
    if deep > 8 {
        return None;
    }
    match swatches.get(name)? {
        Swatch::Lab(lab) => Some((*lab, false)),
        Swatch::Striped(stripes) => {
            let most = stripes
                .iter()
                .fold(None, |most: Option<&(f64, String)>, stripe| match most {
                    Some(most) if most.0 >= stripe.0 => Some(most),
                    _ => Some(stripe),
                })?;
            Some((flat(swatches, &most.1, deep + 1)?.0, true))
        }
        Swatch::Gradient(stops) => {
            let mut stops: Vec<(f64, [f64; 3])> = stops
                .iter()
                .filter_map(|(at, swatch)| Some((*at, flat(swatches, swatch, deep + 1)?.0)))
                .collect();
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            let after = stops.iter().position(|stop| stop.0 >= 0.5).unwrap_or(stops.len());
            let lab = match (after.checked_sub(1).map(|k| stops[k]), stops.get(after)) {
                (Some((a, from)), Some(&(b, to))) if b > a => {
                    let along = (0.5 - a) / (b - a);
                    [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * along)
                }
                (Some((_, only)), _) | (None, Some(&(_, only))) => only,
                (None, None) => return None,
            };
            Some((lab, true))
        }
    }
}

/// The stretches of one thread: the stitch each starts at, and its
/// color where the palette has its swatch.
fn stretches(xml: &str, swatches: &HashMap<String, Swatch>, more: &mut bool) -> Vec<(usize, Option<Color>)> {
    let Ok(document) = Document::parse(xml) else {
        return Vec::new();
    };
    let mut found: Vec<(usize, Option<Color>)> = (document.descendants())
        .filter(|node| is(node, "Section"))
        .map(|section| {
            let start = number(section, "StartStitch").map_or(0, |n| n.max(0.0) as usize);
            let color = said(section, "Swatch")
                .and_then(|swatch| flat(swatches, swatch, 0))
                .map(|(lab, effect)| {
                    *more |= effect;
                    shown(lab)
                });
            (start, color)
        })
        .collect();
    found.sort_by_key(|stretch| stretch.0);
    found
}

/// A CSE file's stitches as a plan, in the colors its threads are given,
/// and what's to be said of how it was read.
///
/// Stitches are numbered through the whole DST, each of its records
/// one; but the specification's own samples start every thread again
/// from nothing, and a file written that way is counted that way.
///
/// (Whether its stitches end before they should is
/// [`crate::io::open_machine_file`]'s to say.)
pub fn read_cse(bytes: &[u8]) -> Result<(StitchPlan, Vec<String>), ReadError> {
    read(bytes).map(|(stream, notes)| (stream.to_plan(), notes))
}

/// A CSE file's stitches as commands ([`read_cse`]), said to be cut
/// short where its DST is (see [`Stream::cut_short`]). An archive is
/// read by the list of its files at its end: one cut short anywhere
/// has none, and isn't read.
pub(super) fn read(bytes: &[u8]) -> Result<(Stream, Vec<String>), ReadError> {
    let files = unzip(bytes)?;
    let manifest = filed(&files, "Manifest.xml").ok_or(ReadError::Malformed("no manifest: not a Coloreel design"))?;
    let manifest = text(&manifest.bytes);
    let manifest = Document::parse(&manifest).map_err(|_| ReadError::Malformed("a manifest that can't be read"))?;
    let root = manifest.root_element();
    if is(&root, "LibraryManifest") {
        return Err(ReadError::Malformed("a Coloreel color library, not a design"));
    }
    let stitches = said(root, "StitchData")
        .and_then(|name| filed(&files, name))
        .or_else(|| files.iter().find(|f| f.name.to_ascii_lowercase().ends_with(".dst")))
        .ok_or(ReadError::Malformed("no stitches in it"))?;
    let sewn = read_stream(&stitches.bytes, Format::Dst)?;
    let swatches = said(root, "Palette")
        .and_then(|name| filed(&files, name))
        .or_else(|| filed(&files, "Palette.xml"))
        .map(|file| palette(&text(&file.bytes)))
        .unwrap_or_default();
    let mut more = false;
    let threads: Vec<Vec<(usize, Option<Color>)>> = (root.descendants())
        .filter(|node| is(node, "Thread"))
        .filter_map(|node| node.text())
        .map(|name| {
            filed(&files, name.trim())
                .map(|file| stretches(&text(&file.bytes), &swatches, &mut more))
                .unwrap_or_default()
        })
        .collect();
    let each_from_nothing = threads.len() > 1
        && threads[1..].iter().any(|thread| !thread.is_empty())
        && threads[1..]
            .iter()
            .all(|thread| thread.first().is_none_or(|first| first.0 == 0));

    // The stitches again, the thread changed wherever its color does.
    let mut out = Stream {
        name: sewn.name.clone(),
        commands: Vec::with_capacity(sewn.commands.len()),
        colors: Vec::new(),
        cut_short: sewn.cut_short,
    };
    // Which thread of the DST, which of its records, and which of the
    // thread's own; the color on, and whether the last thing was a
    // stitch.
    let (mut thread, mut record, mut own) = (0usize, 0usize, 0usize);
    let mut on: Option<Color> = None;
    let mut sewing: Option<Command> = None;
    let mut unsaid = 0;
    for &command in &sewn.commands {
        match command.op {
            Op::Stitch => {
                let n = if each_from_nothing { own } else { record };
                let color = threads
                    .get(thread)
                    .and_then(|stretches| stretches.iter().rev().find(|s| s.0 <= n).or(stretches.first()))
                    .and_then(|stretch| stretch.1);
                // (A thread nothing's said of keeps a color of its own.)
                let color = color.unwrap_or(STAND_INS[thread % STAND_INS.len()]);
                unsaid += usize::from(threads.get(thread).is_none_or(|t| t.is_empty()));
                match on {
                    None => out.colors.push(color),
                    Some(before) if before != color => {
                        // On from where the needle is, in the new color.
                        let at = sewing.unwrap_or(command);
                        out.commands.push(Command {
                            op: Op::ColorChange,
                            ..at
                        });
                        if sewing.is_some() {
                            out.commands.push(at);
                        }
                        out.colors.push(color);
                    }
                    Some(_) => {}
                }
                on = Some(color);
                out.commands.push(command);
                sewing = Some(command);
            }
            Op::ColorChange => {
                thread += 1;
                own = 0;
                record += 1;
                sewing = None;
                // (The next stitch says whether the color changes.)
                continue;
            }
            Op::Trim => {
                out.commands.push(command);
                sewing = None;
                continue;
            }
            Op::Jump | Op::End => {
                out.commands.push(command);
                sewing = None;
            }
        }
        record += 1;
        own += 1;
    }
    let mut notes = Vec::new();
    if more {
        notes.push(
            "Some of its thread is shaded or striped along its length, colored as it's sewn. No other machine sews that: each such stretch is one color here."
                .to_string(),
        );
    }
    if unsaid > 0 {
        notes.push("Some of its thread has no color given: it's shown in a color to tell it by.".to_string());
    }
    Ok((out, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::write_stream;
    use crate::io::zip::zip;

    const MANIFEST: &str = "<EmbroideryManifest><MajorVersion>2</MajorVersion><MinorVersion>2</MinorVersion>\
        <StitchData>needle.dst</StitchData><Palette>colors.xml</Palette>\
        <Threads><Thread>first.xml</Thread><Thread>second.xml</Thread></Threads></EmbroideryManifest>";

    const PALETTE: &str = r#"<Palette><Swatches>
        <LabColor Id="ink"><L>0</L><A>0</A><B>0</B></LabColor>
        <LabColor Id="paper"><L>100</L><A>0</A><B>0</B></LabColor>
        <LabColor Id="poppy"><L>54.29</L><A>80.81</A><B>69.89</B></LabColor>
        <Gradient Id="dusk"><Stops>
          <GradientStop><Position>1</Position><Swatch>paper</Swatch></GradientStop>
          <GradientStop><Position>0</Position><Swatch>ink</Swatch></GradientStop>
        </Stops></Gradient>
        <Striped Id="candy"><Stripes>
          <AbsoluteStripe><Swatch>paper</Swatch><LengthInPixels>3</LengthInPixels></AbsoluteStripe>
          <AbsoluteStripe><Swatch>poppy</Swatch><LengthInPixels>12</LengthInPixels></AbsoluteStripe>
        </Stripes></Striped>
      </Swatches></Palette>"#;

    const RED: Color = Color::rgb(255, 0, 0);

    /// A thread's file: stretches from a stitch to a stitch, in a swatch.
    fn thread(stretches: &[(usize, usize, &str)]) -> String {
        let mut xml = String::from("<Thread><Sections>");
        for (from, to, swatch) in stretches {
            xml += &format!(
                "<Section><StartStitch>{from}</StartStitch><StopStitch>{to}</StopStitch><Swatch>{swatch}</Swatch></Section>"
            );
        }
        xml + "</Sections></Thread>"
    }

    /// A DST of two threads: eight stitches a millimetre apart, a
    /// change, and five more (records 0 to 7, 8, and 9 to 13).
    fn stitches() -> Vec<u8> {
        let mut commands: Vec<Command> = (1..=8)
            .map(|k| Command {
                op: Op::Stitch,
                x: 10 * k,
                y: 0,
            })
            .collect();
        commands.push(Command {
            op: Op::ColorChange,
            x: 80,
            y: 0,
        });
        commands.extend((1..=5).map(|k| Command {
            op: Op::Stitch,
            x: 80,
            y: 10 * k,
        }));
        commands.push(Command {
            op: Op::End,
            x: 80,
            y: 50,
        });
        let stream = Stream {
            name: "posy".into(),
            commands,
            colors: Vec::new(),
            cut_short: false,
        };
        write_stream(&stream, Format::Dst).unwrap()
    }

    fn cse(first: &str, second: &str) -> Vec<u8> {
        let file = |name: &str, bytes: &[u8]| Filed {
            name: name.to_string(),
            bytes: bytes.to_vec(),
        };
        zip(&[
            file("Manifest.xml", MANIFEST.as_bytes()),
            file("colors.xml", PALETTE.as_bytes()),
            file("first.xml", first.as_bytes()),
            file("second.xml", second.as_bytes()),
            file("needle.dst", &stitches()),
        ])
    }

    #[test]
    fn colors_measured_under_d50_are_shown_as_they_are() {
        assert_eq!(shown([0.0, 0.0, 0.0]), Color::BLACK);
        assert_eq!(shown([100.0, 0.0, 0.0]), Color::WHITE);
        // (A screen's red, as it's measured under D50.)
        assert_eq!(shown([54.29, 80.81, 69.89]), RED);
    }

    #[test]
    fn each_stretch_of_a_thread_is_sewn_in_its_color() {
        // Stitches numbered through the file: the first thread black
        // and then red, the second white.
        let file = cse(&thread(&[(0, 3, "ink"), (3, 8, "poppy")]), &thread(&[(9, 14, "paper")]));
        let (plan, notes) = read_cse(&file).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(plan.name, "posy");
        let blocks: Vec<(Color, usize)> = (plan.blocks.iter())
            .map(|b| (b.color, b.runs.iter().map(|r| r.points.len()).sum()))
            .collect();
        // (The red goes on from the black's last stitch.)
        assert_eq!(blocks, vec![(Color::BLACK, 3), (RED, 6), (Color::WHITE, 5)]);
        assert_eq!(
            plan.blocks[0].runs[0].points.last(),
            plan.blocks[1].runs[0].points.first()
        );

        // Each thread numbered from nothing, as the samples are.
        let file = cse(
            &thread(&[(0, 3, "ink"), (3, 8, "poppy")]),
            &thread(&[(0, 2, "paper"), (2, 5, "ink")]),
        );
        let (plan, _) = read_cse(&file).unwrap();
        let colors: Vec<Color> = plan.blocks.iter().map(|b| b.color).collect();
        assert_eq!(colors, vec![Color::BLACK, RED, Color::WHITE, Color::BLACK]);
    }

    #[test]
    fn a_gradient_and_stripes_are_one_color_and_its_said() {
        let file = cse(&thread(&[(0, 8, "dusk")]), &thread(&[(9, 14, "candy")]));
        let (plan, notes) = read_cse(&file).unwrap();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("shaded or striped"));
        // Half way from black to white, and the longer stripe.
        let grey = plan.blocks[0].color;
        assert!(
            grey.r == grey.g && grey.g == grey.b && (100..140).contains(&grey.r),
            "{grey:?}"
        );
        assert_eq!(plan.blocks[1].color, RED);
        // A swatch the palette hasn't got, and a thread nothing's said
        // of: colors of their own, and that's said.
        let (plan, notes) = read_cse(&cse(&thread(&[(0, 8, "mislaid")]), "<Thread/>")).unwrap();
        assert_eq!(plan.blocks.len(), 2);
        assert_eq!(
            (plan.blocks[0].color, plan.blocks[1].color),
            (STAND_INS[0], STAND_INS[1])
        );
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn what_isnt_a_coloreel_design_is_said() {
        assert_eq!(read_cse(b"LA:posy"), Err(ReadError::NotThisFormat));
        let file = |name: &str, bytes: &[u8]| Filed {
            name: name.to_string(),
            bytes: bytes.to_vec(),
        };
        let bare = zip(&[file("needle.dst", &stitches())]);
        assert!(matches!(read_cse(&bare), Err(ReadError::Malformed(why)) if why.contains("manifest")));
        let library = zip(&[file("Manifest.xml", b"<LibraryManifest/>")]);
        assert!(matches!(read_cse(&library), Err(ReadError::Malformed(why)) if why.contains("library")));
        let empty = zip(&[file("Manifest.xml", b"<EmbroideryManifest/>")]);
        assert!(matches!(read_cse(&empty), Err(ReadError::Malformed(why)) if why.contains("stitches")));
        // Its files in a folder, and its manifest in UTF-16.
        let wide: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(MANIFEST.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        let foldered = zip(&[
            file("posy/Manifest.xml", &wide),
            file("posy/colors.xml", PALETTE.as_bytes()),
            file("posy/first.xml", thread(&[(0, 8, "poppy")]).as_bytes()),
            file("posy/second.xml", thread(&[(9, 14, "paper")]).as_bytes()),
            file("posy/needle.dst", &stitches()),
        ]);
        let (plan, _) = read_cse(&foldered).unwrap();
        assert_eq!((plan.blocks[0].color, plan.blocks[1].color), (RED, Color::WHITE));
    }
}
