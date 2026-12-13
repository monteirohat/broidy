//! Everything a design is handed over as, at once: its machine file in
//! each maker's format, the worksheet, a picture, and a note saying
//! what's what.

use super::worksheet::{Worksheet, proof, worksheet, worksheet_pdf};
use super::zip::Filed;
use super::{num, plan_to_svg};
use crate::formats::{self, Format, inf};
use crate::model::{Hoop, Lock};
use crate::plan::StitchPlan;
use crate::text::names::file_names;
use std::fmt::Write as _;

/// What goes in a bundle.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    /// The machine formats, in the order they're listed.
    pub formats: Vec<Format>,
    /// The worksheet (and what it's to say). None: no pages.
    pub pages: Option<Worksheet>,
    /// The worksheet as a PDF as well, ready to print as it is.
    pub printable: bool,
    /// A proof for the client beside the worksheet.
    pub proof: bool,
    /// A picture of the stitches.
    pub picture: bool,
    /// The plan itself, every stitch as planned (see
    /// [`formats::write_plan`]).
    pub plan: bool,
}

impl Default for Bundle {
    /// A file for every make of machine, the worksheet (as a page and
    /// as a PDF) and a picture.
    fn default() -> Bundle {
        Bundle {
            formats: vec![
                Format::Pes,
                Format::Dst,
                Format::Exp,
                Format::Jef,
                Format::Vp3,
                Format::Pec,
            ],
            pages: Some(Worksheet::default()),
            printable: true,
            proof: false,
            picture: true,
            plan: false,
        }
    }
}

/// Whose machines read a format, for the note.
fn read_by(format: Format) -> &'static str {
    match format {
        Format::Dst => "Tajima, and nearly every machine. It doesn't say its threads' colors: see below.",
        Format::Exp => "Melco and Bernina. Its threads are in the .inf beside it.",
        Format::Pes => "Brother, Baby Lock, Bernette.",
        Format::Pec => "Older Brother and Baby Lock machines.",
        Format::Jef => "Janome, Elna, Kenmore.",
        Format::Vp3 => "Husqvarna Viking, Pfaff.",
        Format::Pen => "A Brother Skitch (PP1), sent over Bluetooth. It doesn't say its threads' colors.",
    }
}

/// A plan's bundle: its files, each named for the design in letters
/// every machine and memory stick reads, the note (`README.txt`) first.
/// `lock`: the ties sewn where the thread starts and before it's cut.
pub fn bundle(plan: &StitchPlan, hoop: Hoop, lock: Lock, what: &Bundle) -> Vec<Filed> {
    let named = if plan.name.trim().is_empty() {
        "design"
    } else {
        plan.name.trim()
    };
    let stem = file_names(&[named.to_string()]).remove(0);
    let stem = if stem == "name" { "design".to_string() } else { stem };
    let mut files: Vec<Filed> = Vec::new();
    let mut listed: Vec<(String, &str)> = Vec::new();
    let mut file = |name: String, bytes: Vec<u8>, about: &'static str| {
        listed.push((name.clone(), about));
        files.push(Filed { name, bytes });
    };
    let chart = what.pages.as_ref().and_then(|pages| pages.chart);
    // The formats that can't hold the design: left out, with why in the
    // note, and the others written all the same.
    let mut left_out: Vec<(String, formats::WriteError)> = Vec::new();
    for &format in &what.formats {
        let name = format!("{stem}.{}", format.extension());
        match formats::write(plan, format, lock) {
            Ok(bytes) => file(name, bytes, read_by(format)),
            Err(why) => {
                left_out.push((name, why));
                continue;
            }
        }
        if format == Format::Exp {
            file(
                format!("{stem}.inf"),
                inf::write(&inf::threads(plan, chart)),
                "The threads of the .exp, for a Bernina.",
            );
        }
    }
    if let Some(pages) = &what.pages {
        file(
            format!("{stem}-worksheet.html"),
            worksheet(plan, hoop, pages).into_bytes(),
            "To print and keep by the machine: the threads in the order they go on.",
        );
        if what.printable {
            file(
                format!("{stem}-worksheet.pdf"),
                worksheet_pdf(plan, hoop, pages),
                "The worksheet as a PDF, ready to print as it is.",
            );
        }
        if what.proof {
            file(
                format!("{stem}-proof.html"),
                proof(plan, hoop, pages).into_bytes(),
                "To show whoever it's for, with a line to sign.",
            );
        }
    }
    if what.picture {
        file(
            format!("{stem}.svg"),
            plan_to_svg(plan, hoop).into_bytes(),
            "A picture of the stitches.",
        );
    }
    if what.plan {
        file(
            format!("{stem}.broidyplan"),
            formats::write_plan(plan),
            "Every stitch as it was planned, for Broidy.",
        );
    }

    // The note.
    let stats = plan.stats();
    let mut note = format!("{named}\n");
    if stats.bounds.is_empty() {
        note.push_str("Nothing to sew.\n");
    } else {
        let _ = writeln!(
            note,
            "{} x {} mm, in a {} x {} mm hoop. {} stitches, {} cuts.",
            num((stats.bounds.width() * 10.0).round() / 10.0),
            num((stats.bounds.height() * 10.0).round() / 10.0),
            num(hoop.width),
            num(hoop.height),
            stats.stitches,
            stats.trims,
        );
    }
    note.push_str("\nFiles\n");
    let wide = listed.iter().map(|(name, _)| name.chars().count()).max().unwrap_or(0);
    for (name, about) in &listed {
        let _ = writeln!(note, "  {name:wide$}  {about}");
    }
    if !left_out.is_empty() {
        note.push_str("\nLeft out, as the design doesn't fit them\n");
        let wide = left_out.iter().map(|(name, _)| name.chars().count()).max().unwrap_or(0);
        for (name, why) in &left_out {
            // (Why, as a sentence.)
            let why = why.to_string();
            let mut letters = why.chars();
            let first = letters.next().map(|letter| letter.to_ascii_uppercase());
            let why: String = first.into_iter().chain(letters).collect();
            let _ = writeln!(note, "  {name:wide$}  {why}.");
        }
    }
    let threads = inf::threads(plan, chart);
    if !threads.is_empty() {
        note.push_str("\nThreads, in the order they go on\n");
        for (k, thread) in threads.iter().enumerate() {
            let chart = if thread.chart == "Unknown" {
                ""
            } else {
                thread.chart.as_str()
            };
            let _ = writeln!(
                note,
                "  {:>2}  {}  {}",
                k + 1,
                thread.color.to_hex(),
                [chart, thread.name.as_str()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
    }
    files.insert(
        0,
        Filed {
            name: "README.txt".to_string(),
            bytes: note.into_bytes(),
        },
    );
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::testing::{of_threads, sample};
    use crate::io::zip::{unzip, zip};

    #[test]
    fn a_format_the_design_doesnt_fit_is_left_out_and_the_note_says_why() {
        // 300 threads: more than a Brother file or a VP3 lists.
        let mut plan = of_threads(300).to_plan();
        plan.name = "Many".into();
        let files = bundle(&plan, Hoop::default(), Lock::default(), &Bundle::default());
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "README.txt",
                "Many.dst",
                "Many.exp",
                "Many.inf",
                "Many.jef",
                "Many-worksheet.html",
                "Many-worksheet.pdf",
                "Many.svg",
            ]
        );
        // The ones written are whole.
        assert!(files.iter().all(|f| !f.bytes.is_empty()));
        let read = formats::read(&files[1].bytes, Format::Dst).unwrap();
        assert_eq!(read.blocks.len(), 300);
        let note = String::from_utf8(files[0].bytes.clone()).unwrap();
        let why = "The design has 300 threads (a stop counts as one more), and a file of this format holds";
        assert!(note.contains("\nLeft out, as the design doesn't fit them\n"), "{note}");
        assert!(note.contains(&format!("  Many.pes  {why} 256 at most.\n")), "{note}");
        assert!(note.contains(&format!("  Many.vp3  {why} 255 at most.\n")), "{note}");
        assert!(note.contains(&format!("  Many.pec  {why} 256 at most.\n")), "{note}");
        // The files it lists are the ones it has.
        let listed = note.split("\nLeft out").next().unwrap();
        assert!(listed.contains("Many.dst") && !listed.contains("Many.pes"), "{note}");
        // A design that fits them all has no such part.
        let files = bundle(&sample(), Hoop::default(), Lock::default(), &Bundle::default());
        assert!(!String::from_utf8(files[0].bytes.clone()).unwrap().contains("Left out"));
    }

    #[test]
    fn a_bundle_is_every_makers_file_the_pages_and_a_note() {
        let mut plan = sample();
        plan.name = "Maçã do Zé".into();
        let files = bundle(&plan, Hoop::default(), Lock::default(), &Bundle::default());
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "README.txt",
                "Maca-do-Ze.pes",
                "Maca-do-Ze.dst",
                "Maca-do-Ze.exp",
                "Maca-do-Ze.inf",
                "Maca-do-Ze.jef",
                "Maca-do-Ze.vp3",
                "Maca-do-Ze.pec",
                "Maca-do-Ze-worksheet.html",
                "Maca-do-Ze-worksheet.pdf",
                "Maca-do-Ze.svg",
            ]
        );
        // Each machine file is the one that format's writer makes.
        assert_eq!(
            files[1].bytes,
            formats::write(&plan, Format::Pes, Lock::default()).unwrap()
        );
        assert!(formats::read(&files[5].bytes, Format::Jef).is_ok());
        // The note says what each file is and the threads in order.
        let note = String::from_utf8(files[0].bytes.clone()).unwrap();
        assert!(note.starts_with("Maçã do Zé\n"), "{note}");
        assert!(
            note.contains("  Maca-do-Ze.pes             Brother, Baby Lock, Bernette."),
            "{note}"
        );
        assert!(note.contains("   1  #ed171f  Brother Embroidery 800 Red"), "{note}");
        assert_eq!(note.matches("\n  Maca-do-Ze").count(), files.len() - 1);
        // As one archive, and back.
        assert_eq!(unzip(&zip(&files)), Ok(files));
    }

    #[test]
    fn a_bundle_is_what_its_asked_to_be() {
        let plan = StitchPlan::default();
        let what = Bundle {
            formats: vec![Format::Dst],
            pages: Some(Worksheet::default()),
            printable: false,
            proof: true,
            picture: false,
            plan: true,
        };
        let files = bundle(&plan, Hoop::default(), Lock::default(), &what);
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "README.txt",
                "design.dst",
                "design-worksheet.html",
                "design-proof.html",
                "design.broidyplan"
            ]
        );
        assert_eq!(formats::read_plan(&files[4].bytes), Ok(plan));
        let note = String::from_utf8(files[0].bytes.clone()).unwrap();
        assert!(note.starts_with("design\nNothing to sew.\n") && !note.contains("Threads"));
    }
}
