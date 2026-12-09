//! The worksheet: a page to print and keep by the machine while a
//! design is sewn. What it is, how big, how long it takes, and the
//! threads in the order they go on, each with what it sews.
//!
//! And the proof: a page to show whoever the piece is for before it's
//! sewn, with a line to sign.
//!
//! Each is one HTML file with nothing outside it: a browser prints it,
//! or saves it as a PDF.

use super::{escape, num, plan_picture};
use crate::model::Hoop;
use crate::plan::{ColorBlock, StitchPlan};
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
fn thread(block: &ColorBlock) -> f64 {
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
    for (label, value) in [
        ("Client", &sheet.job.client),
        ("Order", &sheet.job.order),
        ("Date", &sheet.job.date),
    ] {
        if !value.trim().is_empty() {
            let _ = writeln!(out, "  <div><span>{label}</span>{}</div>", escape(value.trim()));
        }
    }
    out
}

/// A thread as a page names it: the spool the design names, or else
/// the chart's nearest, with its color; without a chart, its color.
fn named(block: &ColorBlock, chart: Option<Chart>) -> String {
    let hex = block.color.to_hex();
    match (&block.spool, chart) {
        (Some(spool), _) if !spool.label().is_empty() => {
            format!("{} <small>({hex})</small>", escape(&spool.label()))
        }
        (_, Some(chart)) => format!(
            "{} <small>({hex})</small>",
            escape(&chart.nearest(block.color).0.label())
        ),
        (_, None) => hex,
    }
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
    let mut fact = |label: &str, value: String| {
        let _ = writeln!(out, "  <div><span>{label}</span>{}</div>", escape(&value));
    };
    fact("Size", size(bounds));
    fact("Hoop", format!("{} × {} mm", num(hoop.width), num(hoop.height)));
    fact("Stitches", stats.stitches.to_string());
    fact("Threads", stats.colors.len().to_string());
    fact("Cuts", stats.trims.to_string());
    fact(
        "Thread",
        format!("{} m", num((stats.thread_length / 100.0).round() / 10.0)),
    );
    fact(
        "Time",
        format!("{} at {} a minute", time(stats.seconds(sheet.speed)), num(sheet.speed)),
    );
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
            num((thread(block) / 100.0).round() / 10.0),
        );
    }
    out.push_str("</table>\n</body>\n</html>\n");
    out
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
