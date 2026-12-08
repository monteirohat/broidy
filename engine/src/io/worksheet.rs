//! The worksheet: a page to print and keep by the machine while a
//! design is sewn. What it is, how big, how long it takes, and the
//! threads in the order they go on, each with what it sews.
//!
//! One HTML file with nothing outside it: a browser prints it, or saves
//! it as a PDF.

use super::{escape, num, plan_picture};
use crate::model::Hoop;
use crate::plan::{ColorBlock, StitchPlan};
use crate::threads::Chart;
use std::fmt::Write as _;

/// What the worksheet is to say beyond the plan itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worksheet {
    /// The maker's chart the threads are named from. None: by their
    /// colors alone.
    pub chart: Option<Chart>,
    /// The machine's speed, stitches a minute, for the time.
    pub speed: f64,
}

impl Default for Worksheet {
    fn default() -> Self {
        Worksheet {
            chart: Some(Chart::Brother),
            speed: 600.0,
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

/// The page, as HTML.
pub fn worksheet(plan: &StitchPlan, hoop: Hoop, sheet: &Worksheet) -> String {
    let stats = plan.stats();
    let bounds = stats.bounds;
    let name = if plan.name.is_empty() { "Untitled" } else { &plan.name };
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<style>
  body {{ font: 11pt/1.4 system-ui, sans-serif; color: #111; margin: 12mm; }}
  h1 {{ font-size: 18pt; margin: 0 0 4mm; }}
  .facts {{ display: flex; flex-wrap: wrap; gap: 2mm 8mm; margin-bottom: 6mm; }}
  .facts div span {{ display: block; font-size: 8pt; color: #666; text-transform: uppercase; letter-spacing: .04em; }}
  .picture svg {{ display: block; max-width: 100%; height: auto; max-height: 110mm; margin: 0 auto 6mm; }}
  table {{ width: 100%; border-collapse: collapse; }}
  th, td {{ text-align: left; padding: 1.5mm 2mm; border-bottom: 0.2mm solid #ccc; }}
  th {{ font-size: 8pt; color: #666; text-transform: uppercase; letter-spacing: .04em; }}
  td.n, th.n {{ text-align: right; font-variant-numeric: tabular-nums; }}
  .swatch {{ display: inline-block; width: 9mm; height: 5mm; border: 0.2mm solid #999; vertical-align: middle; }}
  .tick {{ display: inline-block; width: 4mm; height: 4mm; border: 0.3mm solid #333; }}
  .pause {{ color: #666; font-style: italic; }}
  @media print {{ body {{ margin: 0; }} tr {{ break-inside: avoid; }} }}
</style>
</head>
<body>
<h1>{title}</h1>
<div class="facts">
"#,
        title = escape(name)
    );
    let mut fact = |label: &str, value: String| {
        let _ = writeln!(out, "  <div><span>{label}</span>{}</div>", escape(&value));
    };
    if bounds.is_empty() {
        fact("Size", "nothing to sew".into());
    } else {
        fact(
            "Size",
            format!(
                "{} × {} mm",
                num((bounds.width() * 10.0).round() / 10.0),
                num((bounds.height() * 10.0).round() / 10.0)
            ),
        );
    }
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
        let named = match sheet.chart {
            Some(chart) => format!(
                "{} <small>({hex})</small>",
                escape(&chart.nearest(block.color).0.label())
            ),
            None => hex.clone(),
        };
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
            block.runs.len().saturating_sub(1),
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
    fn times_are_said_plainly() {
        assert_eq!(time(45.0), "45 s");
        assert_eq!(time(700.0), "12 min");
        assert_eq!(time(3900.0), "1 h 05 min");
    }
}
