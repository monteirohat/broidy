//! The worksheet: a page to print and keep by the machine while a
//! design is sewn. What it is, how big, how long it takes, and the
//! threads in the order they go on, each with what it sews.
//!
//! And the proof: a page to show whoever the piece is for before it's
//! sewn, with a line to sign.
//!
//! Each is one HTML file with nothing outside it: a browser prints it,
//! or saves it as a PDF. The worksheet is to be had as a PDF as well,
//! ready to print as it is ([`worksheet_pdf`]): the same page.

use super::pdf::{self, Face, Pdf};
use super::{escape, num, plan_picture};
use crate::model::{Color, Hoop};
use crate::plan::{ColorBlock, Stats, StitchPlan};
use crate::threads::Chart;
use std::fmt::Write as _;

/// The paper a page is printed on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Paper {
    /// 210 × 297 mm.
    #[default]
    A4,
    /// 8½ × 11 inches.
    Letter,
}

/// Who a piece is for, said on its pages where it's given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Job {
    pub client: String,
    /// The order's number, or whatever it's known by.
    pub order: String,
    /// As it's to be read: the page doesn't know the day.
    pub date: String,
    /// A line break starts a new line.
    pub notes: String,
}

/// What the worksheet is to say beyond the plan itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Worksheet {
    /// The maker's chart the threads are named from. None: by their
    /// colors alone.
    pub chart: Option<Chart>,
    /// The machine's speed, stitches a minute, for the time.
    pub speed: f64,
    pub paper: Paper,
    pub job: Job,
}

impl Default for Worksheet {
    fn default() -> Self {
        Worksheet {
            chart: Some(Chart::Brother),
            speed: 600.0,
            paper: Paper::default(),
            job: Job::default(),
        }
    }
}

/// A time as it's said: "45 s", "12 min", "1 h 05 min".
fn time(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", (s + 30) / 60),
        _ => {
            let minutes = (s + 30) / 60;
            format!("{} h {:02} min", minutes / 60, minutes % 60)
        }
    }
}

/// A block's thread length, mm.
fn thread_of(block: &ColorBlock) -> f64 {
    block.runs.iter().map(|r| r.length()).sum()
}

/// The top of a page: its style, its title, and who it's for.
fn top(title: &str, kind: &str, sheet: &Worksheet) -> String {
    let paper = match sheet.paper {
        Paper::A4 => "A4",
        Paper::Letter => "letter",
    };
    let mut out = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<style>
  @page {{ size: {paper}; margin: 12mm; }}
  body {{ font: 11pt/1.4 system-ui, sans-serif; color: #111; margin: 12mm; }}
  h1 {{ font-size: 18pt; margin: 0 0 4mm; }}
  h1 small {{ font-size: 9pt; font-weight: normal; color: #666; text-transform: uppercase; letter-spacing: .04em; margin-left: 3mm; }}
  .facts {{ display: flex; flex-wrap: wrap; gap: 2mm 8mm; margin-bottom: 6mm; }}
  .facts div span {{ display: block; font-size: 8pt; color: #666; text-transform: uppercase; letter-spacing: .04em; }}
  .notes {{ margin: 0 0 6mm; white-space: pre-line; }}
  .picture svg {{ display: block; max-width: 100%; height: auto; max-height: 110mm; margin: 0 auto 6mm; }}
  .proof .picture svg {{ max-height: 150mm; }}
  table {{ width: 100%; border-collapse: collapse; }}
  th, td {{ text-align: left; padding: 1.5mm 2mm; border-bottom: 0.2mm solid #ccc; }}
  th {{ font-size: 8pt; color: #666; text-transform: uppercase; letter-spacing: .04em; }}
  td.n, th.n {{ text-align: right; font-variant-numeric: tabular-nums; }}
  .swatch {{ display: inline-block; width: 9mm; height: 5mm; border: 0.2mm solid #999; vertical-align: middle; }}
  .tick {{ display: inline-block; width: 4mm; height: 4mm; border: 0.3mm solid #333; }}
  .pause {{ color: #666; font-style: italic; }}
  .sign {{ display: flex; gap: 10mm; margin-top: 16mm; break-inside: avoid; }}
  .sign div {{ flex: 1; border-top: 0.3mm solid #333; padding-top: 1mm; font-size: 8pt; color: #666; text-transform: uppercase; letter-spacing: .04em; }}
  .sign div.date {{ flex: 0 0 40mm; }}
  @media print {{ body {{ margin: 0; }} tr {{ break-inside: avoid; }} }}
</style>
</head>
<body class="{class}">
<h1>{title}{kind}</h1>
"#,
        title = escape(title),
        class = if kind.is_empty() { "worksheet" } else { "proof" },
        kind = if kind.is_empty() {
            String::new()
        } else {
            format!("<small>{}</small>", escape(kind))
        },
    );
    out.push_str("<div class=\"facts\">\n");
    for (label, value) in job(sheet) {
        let _ = writeln!(out, "  <div><span>{label}</span>{}</div>", escape(&value));
    }
    out
}

/// What a page calls a thread: the spool the design names, or else
/// the chart's nearest. None, without either: it goes by its color.
fn spool(block: &ColorBlock, chart: Option<Chart>) -> Option<String> {
    match (&block.spool, chart) {
        (Some(spool), _) if !spool.label().is_empty() => Some(spool.label()),
        (_, Some(chart)) => Some(chart.nearest(block.color).0.label()),
        (_, None) => None,
    }
}

/// A thread as a page names it: what it's called, with its color;
/// called nothing, its color.
fn named(block: &ColorBlock, chart: Option<Chart>) -> String {
    let hex = block.color.to_hex();
    match spool(block, chart) {
        Some(called) => format!("{} <small>({hex})</small>", escape(&called)),
        None => hex,
    }
}

/// What the worksheet says of the piece before its threads: each
/// thing's name, and what it is.
fn facts(stats: &Stats, hoop: Hoop, sheet: &Worksheet) -> Vec<(&'static str, String)> {
    vec![
        ("Size", size(stats.bounds)),
        ("Hoop", format!("{} × {} mm", num(hoop.width), num(hoop.height))),
        ("Stitches", stats.stitches.to_string()),
        ("Threads", stats.colors.len().to_string()),
        ("Cuts", stats.trims.to_string()),
        (
            "Thread",
            format!("{} m", num((stats.thread_length / 100.0).round() / 10.0)),
        ),
        (
            "Time",
            format!("{} at {} a minute", time(stats.seconds(sheet.speed)), num(sheet.speed)),
        ),
    ]
}

/// Who a page says the piece is for: each thing's name, and what's
/// given of it.
fn job(sheet: &Worksheet) -> Vec<(&'static str, String)> {
    [
        ("Client", &sheet.job.client),
        ("Order", &sheet.job.order),
        ("Date", &sheet.job.date),
    ]
    .into_iter()
    .filter(|(_, value)| !value.trim().is_empty())
    .map(|(label, value)| (label, value.trim().to_string()))
    .collect()
}

/// The size of what's sewn, as it's said.
fn size(bounds: crate::geom::Rect) -> String {
    if bounds.is_empty() {
        return "nothing to sew".into();
    }
    format!(
        "{} × {} mm",
        num((bounds.width() * 10.0).round() / 10.0),
        num((bounds.height() * 10.0).round() / 10.0)
    )
}

/// The proof, as HTML: what the piece will look like, how big it is
/// and in which threads, who it's for, and a line for them to sign
/// that it's as they want it. Nothing of how it's sewn.
pub fn proof(plan: &StitchPlan, hoop: Hoop, sheet: &Worksheet) -> String {
    let stats = plan.stats();
    let name = if plan.name.is_empty() { "Untitled" } else { &plan.name };
    let mut out = top(name, "Proof", sheet);
    let _ = writeln!(out, "  <div><span>Size</span>{}</div>", escape(&size(stats.bounds)));
    let _ = writeln!(
        out,
        "  <div><span>Hoop</span>{} × {} mm</div>",
        num(hoop.width),
        num(hoop.height)
    );
    let _ = writeln!(out, "  <div><span>Stitches</span>{}</div>", stats.stitches);
    out.push_str("</div>\n");
    if !sheet.job.notes.trim().is_empty() {
        let _ = writeln!(out, "<p class=\"notes\">{}</p>", escape(sheet.job.notes.trim()));
    }
    if !stats.bounds.is_empty() {
        let _ = writeln!(
            out,
            "<div class=\"picture\">\n{}</div>",
            plan_picture(plan, stats.bounds.inflated(2.0))
        );
    }
    // Each thread once, as it's first sewn.
    out.push_str("<table>\n<tr><th></th><th>Thread</th></tr>\n");
    let mut said: Vec<&ColorBlock> = Vec::new();
    for block in &plan.blocks {
        if said.iter().any(|b| b.color == block.color && b.spool == block.spool) {
            continue;
        }
        said.push(block);
        let _ = writeln!(
            out,
            "<tr><td><span class=\"swatch\" style=\"background:{}\"></span></td><td>{}</td></tr>",
            block.color.to_hex(),
            named(block, sheet.chart),
        );
    }
    out.push_str(
        "</table>\n<div class=\"sign\"><div>Approved by</div><div class=\"date\">Date</div></div>\n</body>\n</html>\n",
    );
    out
}

/// The worksheet, as HTML.
pub fn worksheet(plan: &StitchPlan, hoop: Hoop, sheet: &Worksheet) -> String {
    let stats = plan.stats();
    let bounds = stats.bounds;
    let name = if plan.name.is_empty() { "Untitled" } else { &plan.name };
    let mut out = top(name, "", sheet);
    for (label, value) in facts(&stats, hoop, sheet) {
        let _ = writeln!(out, "  <div><span>{label}</span>{}</div>", escape(&value));
    }
    out.push_str("</div>\n");
    if !sheet.job.notes.trim().is_empty() {
        let _ = writeln!(out, "<p class=\"notes\">{}</p>", escape(sheet.job.notes.trim()));
    }
    if !bounds.is_empty() {
        let _ = writeln!(
            out,
            "<div class=\"picture\">\n{}</div>",
            plan_picture(plan, bounds.inflated(2.0))
        );
    }
    out.push_str(
        "<table>\n<tr><th></th><th class=\"n\">#</th><th></th><th>Thread</th>\
         <th class=\"n\">Stitches</th><th class=\"n\">Cuts</th><th class=\"n\">Thread</th></tr>\n",
    );
    for (i, block) in plan.blocks.iter().enumerate() {
        let stitches: usize = block.runs.iter().map(|r| r.points.len()).sum();
        let hex = block.color.to_hex();
        let named = named(block, sheet.chart);
        // The same thread again: the machine only pauses.
        let pause = if block.stop_before {
            " <span class=\"pause\">pause, same thread</span>"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<tr><td><span class=\"tick\"></span></td><td class=\"n\">{}</td>\
             <td><span class=\"swatch\" style=\"background:{hex}\"></span></td><td>{named}{pause}</td>\
             <td class=\"n\">{stitches}</td><td class=\"n\">{}</td><td class=\"n\">{} m</td></tr>",
            i + 1,
            block.cuts(),
            num((thread_of(block) / 100.0).round() / 10.0),
        );
    }
    out.push_str("</table>\n</body>\n</html>\n");
    out
}

/// The worksheet, as a PDF: what the HTML says, laid on pages of the
/// sheet's paper, the threads going on to as many more as they need
/// with their heading again on each. Its words are set in the faces
/// every PDF reader has: a letter those haven't (they have western
/// Europe's) is a question mark.
pub fn worksheet_pdf(plan: &StitchPlan, hoop: Hoop, sheet: &Worksheet) -> Vec<u8> {
    const INK: Color = Color::rgb(0x11, 0x11, 0x11);
    const QUIET: Color = Color::rgb(0x66, 0x66, 0x66);
    const RULE: Color = Color::rgb(0xCC, 0xCC, 0xCC);
    // The paper's edge left bare, how tall a thread's row is and the
    // tallest the picture is, mm; and the sizes words are set at.
    const EDGE: f64 = 14.0;
    const ROW: f64 = 8.0;
    const PICTURE: f64 = 110.0;
    const BODY: f64 = 11.0;
    const SMALL: f64 = 9.0;
    const LABEL: f64 = 8.0;

    let stats = plan.stats();
    let name = if plan.name.is_empty() { "Untitled" } else { &plan.name };
    let (wide, tall) = match sheet.paper {
        Paper::A4 => (210.0, 297.0),
        Paper::Letter => (215.9, 279.4),
    };
    let (left, right, foot) = (EDGE, wide - EDGE, tall - EDGE);
    let mut page = Pdf::new(name, (wide, tall));
    let mut y = EDGE;
    page.words(
        (left, y + 6.5),
        Face::Bold,
        18.0,
        INK,
        &pdf::fitted(name, 19.0, right - left),
    );
    y += 11.0;

    // Who it's for and what it is: each a small name over what it is,
    // one after another, on as many lines as they take.
    let mut x = left;
    for (label, value) in job(sheet).into_iter().chain(facts(&stats, hoop, sheet)) {
        let label = label.to_uppercase();
        let value = pdf::fitted(&value, BODY, right - left);
        let room = pdf::width(&label, LABEL).max(pdf::width(&value, BODY));
        if x > left && x + room > right {
            (x, y) = (left, y + 11.0);
        }
        page.words((x, y + 3.0), Face::Regular, LABEL, QUIET, &label);
        page.words((x, y + 8.0), Face::Regular, BODY, INK, &value);
        x += room + 8.0;
    }
    y += 11.0 + 5.0;
    if !sheet.job.notes.trim().is_empty() {
        for line in pdf::wrapped(sheet.job.notes.trim(), BODY, right - left) {
            page.words((left, y + 4.0), Face::Regular, BODY, INK, &line);
            y += 5.5;
        }
        y += 5.0;
    }

    // The picture, at its true size where there's room for it.
    if !stats.bounds.is_empty() {
        let view = stats.bounds.inflated(2.0);
        let scale = ((right - left) / view.width()).min(PICTURE / view.height()).min(1.0);
        let across = view.width() * scale;
        page.stitches(plan, view.min, ((left + right - across) / 2.0, y), scale);
        y += view.height() * scale + 6.0;
    }

    // The threads in the order they go on, a row each: a box to tick,
    // which it is, its color, what it's called, and what it sews.
    let (number, swatch, called) = (left + 12.5, left + 15.5, left + 27.5);
    let (stitches, cuts, thread) = (right - 42.0, right - 24.0, right - 2.0);
    let heading = |page: &mut Pdf, y: f64| {
        page.words_to((number, y + 4.5), Face::Regular, LABEL, QUIET, "#");
        page.words((called, y + 4.5), Face::Regular, LABEL, QUIET, "THREAD");
        page.words_to((stitches, y + 4.5), Face::Regular, LABEL, QUIET, "STITCHES");
        page.words_to((cuts, y + 4.5), Face::Regular, LABEL, QUIET, "CUTS");
        page.words_to((thread, y + 4.5), Face::Regular, LABEL, QUIET, "THREAD");
        page.line((left, y + 7.0), (right, y + 7.0), RULE, 0.2);
        y + 7.0
    };
    if y + 7.0 + ROW > foot {
        page.page();
        y = EDGE;
    }
    y = heading(&mut page, y);
    for (i, block) in plan.blocks.iter().enumerate() {
        if y + ROW > foot {
            page.page();
            y = heading(&mut page, EDGE);
        }
        let line = y + 5.4;
        page.boxed(
            (left + 2.0, y + 2.0),
            (4.0, 4.0),
            None,
            Some((Color::rgb(0x33, 0x33, 0x33), 0.3)),
        );
        page.words_to((number, line), Face::Regular, BODY, INK, &(i + 1).to_string());
        page.boxed(
            (swatch, y + 1.5),
            (9.0, 5.0),
            Some(block.color),
            Some((Color::rgb(0x99, 0x99, 0x99), 0.2)),
        );
        // What it's called, its color after it in smaller letters; and
        // after that, where the machine only pauses, that it does.
        let pause = if block.stop_before { "pause, same thread" } else { "" };
        let hex = block.color.to_hex();
        let mut room = stitches - 15.0 - called;
        if !pause.is_empty() {
            room -= pdf::width(pause, SMALL) + 2.0;
        }
        let mut x = called;
        match spool(block, sheet.chart) {
            Some(spool) => {
                let colored = format!("({hex})");
                let spool = pdf::fitted(&spool, BODY, room - pdf::width(&colored, SMALL) - 1.5);
                page.words((x, line), Face::Regular, BODY, INK, &spool);
                x += pdf::width(&spool, BODY) + 1.5;
                page.words((x, line), Face::Regular, SMALL, INK, &colored);
                x += pdf::width(&colored, SMALL);
            }
            None => {
                page.words((x, line), Face::Regular, BODY, INK, &hex);
                x += pdf::width(&hex, BODY);
            }
        }
        page.words((x + 2.0, line), Face::Oblique, SMALL, QUIET, pause);
        let sewn: usize = block.runs.iter().map(|run| run.points.len()).sum();
        page.words_to((stitches, line), Face::Regular, BODY, INK, &sewn.to_string());
        page.words_to((cuts, line), Face::Regular, BODY, INK, &block.cuts().to_string());
        let length = format!("{} m", num((thread_of(block) / 100.0).round() / 10.0));
        page.words_to((thread, line), Face::Regular, BODY, INK, &length);
        page.line((left, y + ROW), (right, y + ROW), RULE, 0.2);
        y += ROW;
    }
    page.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::testing::sample;

    #[test]
    fn the_page_says_what_the_plan_is() {
        let plan = sample();
        let page = worksheet(&plan, Hoop::default(), &Worksheet::default());
        assert!(page.starts_with("<!DOCTYPE html>") && page.trim_end().ends_with("</html>"));
        assert!(page.contains("<h1>Sample</h1>"));
        // A row for every stop of the machine: three threads, and one
        // pause in the same thread.
        assert_eq!(page.matches("<tr><td><span class=\"tick\">").count(), plan.blocks.len());
        assert_eq!(page.matches("pause, same thread").count(), 1);
        assert!(page.contains("Brother Embroidery 800 Red"));
        assert!(page.contains(&format!("<div><span>Stitches</span>{}</div>", plan.stitch_count())));
        // Its picture is in the page itself, and nothing is fetched.
        assert!(page.contains("<svg "));
        for fetched in ["<script", "<link", "<img", "@import", "url("] {
            assert!(!page.contains(fetched), "{fetched}");
        }
        // Without a chart the threads are their colors.
        let plain = worksheet(
            &plan,
            Hoop::default(),
            &Worksheet {
                chart: None,
                ..Worksheet::default()
            },
        );
        assert!(!plain.contains("Brother") && plain.contains("#ed171f"));
        // A thread the design names is said as it's named there.
        let mut named = plan.clone();
        named.blocks[0].spool = Some(crate::model::Spool {
            chart: "Madeira Polyneon".into(),
            number: "1839".into(),
            name: String::new(),
        });
        let page = worksheet(&named, Hoop::default(), &Worksheet::default());
        assert!(page.contains("Madeira Polyneon 1839 <small>(#ed171f)</small>"));
        assert_eq!(page.matches("Brother Embroidery 800 Red").count(), 0);
    }

    /// Keeps a page where `BROIDY_PAGES` says, to look at.
    fn keep(name: &str, page: &[u8]) {
        if let Some(folder) = std::env::var_os("BROIDY_PAGES") {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(std::path::Path::new(&folder).join(name), page).unwrap();
        }
    }

    #[test]
    fn the_page_as_a_pdf_says_what_the_html_does() {
        let mut plan = sample();
        plan.blocks[0].spool = Some(crate::model::Spool {
            chart: "Madeira Polyneon".into(),
            number: "1839".into(),
            name: String::new(),
        });
        let sheet = Worksheet {
            job: Job {
                client: "Zé & Filhos".into(),
                order: "A-17".into(),
                date: String::new(),
                notes: "On the left chest.\nFour of them.".into(),
            },
            ..Worksheet::default()
        };
        let file = worksheet_pdf(&plan, Hoop::default(), &sheet);
        keep("sample-worksheet.pdf", &file);
        keep(
            "sample-worksheet.html",
            worksheet(&plan, Hoop::default(), &sheet).as_bytes(),
        );
        assert!(file.starts_with(b"%PDF-1.4\n") && file.ends_with(b"%%EOF\n"));
        let pages = pdf::drawn(&file);
        assert_eq!(pages.len(), 1);
        let page = &pages[0];
        // Its name; who it's for; what it is; and the notes, a line each.
        for said in [
            "(Sample) Tj",
            "(CLIENT) Tj",
            "(Z\\351 & Filhos) Tj",
            "(A-17) Tj",
            "(STITCHES) Tj",
            "(HOOP) Tj",
            "(100 \\327 100 mm) Tj",
            "(On the left chest.) Tj",
            "(Four of them.) Tj",
        ] {
            assert!(page.contains(said), "{said}\n{page}");
        }
        assert!(!page.contains("(DATE) Tj"));
        assert!(page.contains(&format!("({}) Tj", plan.stitch_count())));
        // The picture: every run of thread, in its color.
        let runs: usize = plan.blocks.iter().map(|block| block.runs.len()).sum();
        let picture = page
            .split("\nq ")
            .nth(1)
            .and_then(|rest| rest.split("Q\n").next())
            .unwrap();
        assert_eq!(picture.matches("S\n").count(), runs);
        // (Each thread as wide as it lies on the cloth, as the HTML's
        // picture and the app's work area have it.)
        let wide = format!("{} w 1 J 1 j", num(crate::plan::THREAD_WIDTH));
        assert!(picture.contains(&wide), "{picture}");
        assert!(page.contains("0.929 0.090 0.122 RG"), "{page}");
        // A row for every stop of the machine: a box to tick, its
        // color, and what it's called.
        assert_eq!(page.matches(" 4 4 re S").count(), plan.blocks.len());
        assert_eq!(page.matches(" 9 5 re B").count(), plan.blocks.len());
        assert!(page.contains("(Madeira Polyneon 1839) Tj") && page.contains("(\\(#ed171f\\)) Tj"));
        assert_eq!(page.matches("BT /F3 ").count(), 1);
        assert!(page.contains("(pause, same thread) Tj"));
        // Without a chart the threads are their colors.
        let plain = worksheet_pdf(
            &sample(),
            Hoop::default(),
            &Worksheet {
                chart: None,
                ..Worksheet::default()
            },
        );
        let plain = &pdf::drawn(&plain)[0];
        assert!(plain.contains("(#ed171f) Tj") && !plain.contains("Brother"));
    }

    #[test]
    fn a_pdfs_threads_go_on_to_more_pages_with_their_heading() {
        // Sixty threads, on Letter paper: more rows than a page holds.
        let mut plan = sample();
        let block = plan.blocks[0].clone();
        plan.blocks = (0..60u8)
            .map(|i| ColorBlock {
                color: Color::rgb(i * 4, 100, 200 - i),
                ..block.clone()
            })
            .collect();
        let sheet = Worksheet {
            paper: Paper::Letter,
            ..Worksheet::default()
        };
        let file = worksheet_pdf(&plan, Hoop::default(), &sheet);
        keep("long-worksheet.pdf", &file);
        assert!(String::from_utf8_lossy(&file).contains("/MediaBox [0 0 612 792]"));
        let pages = pdf::drawn(&file);
        assert!(pages.len() >= 2, "{}", pages.len());
        let rows: usize = pages.iter().map(|page| page.matches(" 4 4 re S").count()).sum();
        assert_eq!(rows, 60);
        for page in &pages {
            assert!(page.contains("(STITCHES) Tj"), "{page}");
            // Nothing under the paper's bare edge.
            let lowest = (page.lines())
                .filter(|line| line.ends_with(" 9 5 re B"))
                .filter_map(|line| line.split(' ').rev().nth(4)?.parse::<f64>().ok())
                .fold(0.0, f64::max);
            assert!(lowest + 5.0 < 279.4 - 14.0, "{lowest}");
        }
        // An empty plan is still a page.
        let empty = pdf::drawn(&worksheet_pdf(&StitchPlan::default(), Hoop::default(), &sheet));
        assert_eq!(empty.len(), 1);
        assert!(empty[0].contains("(Untitled) Tj") && empty[0].contains("(nothing to sew) Tj"));
        assert!(!empty[0].contains(" re "));
    }

    #[test]
    fn an_empty_plan_is_still_a_page_and_names_are_made_safe() {
        let plan = StitchPlan {
            name: "<b>Tom & Jerry</b>".into(),
            ..StitchPlan::default()
        };
        let page = worksheet(&plan, Hoop::default(), &Worksheet::default());
        assert!(page.contains("&lt;b&gt;Tom &amp; Jerry&lt;/b&gt;") && !page.contains("<b>Tom"));
        assert!(page.contains("nothing to sew") && !page.contains("<svg"));
        assert_eq!(
            worksheet(&StitchPlan::default(), Hoop::default(), &Worksheet::default())
                .matches("Untitled")
                .count(),
            2
        );
    }

    #[test]
    fn the_page_is_for_its_paper_and_says_who_its_for() {
        let plan = sample();
        assert!(worksheet(&plan, Hoop::default(), &Worksheet::default()).contains("@page { size: A4;"));
        let sheet = Worksheet {
            paper: Paper::Letter,
            job: Job {
                client: "Ana & Co".into(),
                order: "1042".into(),
                date: String::new(),
                notes: "Left chest\n<navy polo>".into(),
            },
            ..Worksheet::default()
        };
        let page = worksheet(&plan, Hoop::default(), &sheet);
        assert!(page.contains("@page { size: letter;"));
        assert!(page.contains("<div><span>Client</span>Ana &amp; Co</div>"));
        assert!(page.contains("<div><span>Order</span>1042</div>") && !page.contains("<span>Date</span>"));
        assert!(page.contains("<p class=\"notes\">Left chest\n&lt;navy polo&gt;</p>"));
        // (A worksheet isn't signed.)
        assert!(!page.contains("Approved by"));
    }

    #[test]
    fn a_proof_shows_the_piece_and_has_a_line_to_sign() {
        let plan = sample();
        let sheet = Worksheet {
            job: Job {
                client: "Ana".into(),
                ..Job::default()
            },
            ..Worksheet::default()
        };
        let page = proof(&plan, Hoop::default(), &sheet);
        assert!(page.starts_with("<!DOCTYPE html>") && page.trim_end().ends_with("</html>"));
        assert!(page.contains("<h1>Sample<small>Proof</small></h1>") && page.contains("<svg "));
        assert!(page.contains("<div><span>Client</span>Ana</div>"));
        assert!(page.contains("<div>Approved by</div><div class=\"date\">Date</div>"));
        // Each thread once, however often it's sewn; and nothing of the
        // sewing: no boxes to tick, no cuts, no time.
        let threads = plan.stats().colors;
        let mut once = threads.clone();
        once.dedup();
        once.sort_by_key(|c| c.to_hex());
        once.dedup();
        assert_eq!(page.matches("class=\"swatch\" style").count(), once.len());
        for sewing in ["class=\"tick\"", "Cuts", "a minute", "pause, same thread"] {
            assert!(!page.contains(sewing), "{sewing}");
        }
        for fetched in ["<script", "<link", "<img", "@import", "url("] {
            assert!(!page.contains(fetched), "{fetched}");
        }
        let empty = proof(&StitchPlan::default(), Hoop::default(), &Worksheet::default());
        assert!(empty.contains("nothing to sew") && !empty.contains("<svg"));
    }

    #[test]
    fn times_are_said_plainly() {
        assert_eq!(time(45.0), "45 s");
        assert_eq!(time(700.0), "12 min");
        assert_eq!(time(3900.0), "1 h 05 min");
    }
}
