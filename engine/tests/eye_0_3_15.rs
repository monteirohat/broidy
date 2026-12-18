//! Eyes saved by Broidy 0.3.15, the Eye Generator's first version, kept
//! in `tests/eye/eye-0.3.15.svg` as 0.3.15 wrote them: every style it
//! had at six sizes from 3 to 34 mm, every preset at its size and two
//! and a half times it, and two set otherwise (looking aside, with
//! lashes, almond, turned, flipped, an oval pupil). What 0.3.16 brings
//! to an eye (more styles, a shaded iris, the iris's rim and fibers, a
//! slit for a pupil, lashes under it) is kept in fields 0.3.15 didn't
//! write: read, an eye of 0.3.15 is set as it was with those as they
//! come, and made again it's the eye 0.3.15 made, to a fiftieth of a
//! millimetre, its lashes to 0.06 mm. (Not to the last figure: an
//! eye's parts are worked out with sines and powers that don't come out
//! the same to the last place on every system.)
//!
//! The file was written once, by 0.3.15's own code, and isn't to be
//! written anew.

use broidy_engine::io;
use broidy_engine::model::IrisShading;
use broidy_engine::model::smart::SmartKind;
use broidy_engine::plan;

fn file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/eye/eye-0.3.15.svg")
}

#[test]
fn an_eye_saved_by_0_3_15_opens_as_it_was_and_is_made_again_as_it_was() {
    let kept = std::fs::read_to_string(file())
        .expect("tests/eye/eye-0.3.15.svg")
        .replace("\r\n", "\n");
    let (read, said) = io::design_from_svg(kept.as_bytes(), "", &Default::default()).expect("a design");
    assert!(said.is_empty(), "{said:?}");
    let eyes: Vec<_> = (read.groups.iter())
        .filter_map(|group| {
            let smart = group.smart.as_ref()?;
            Some((group.id, group.name.clone(), smart.of.eye()?.clone(), smart.clone()))
        })
        .collect();
    assert_eq!(eyes.len(), 46);
    let wrote = written_by_0_3_15(&kept);
    assert_eq!(wrote.len(), 46);
    for ((group, name, eye, smart), (named, was)) in eyes.iter().zip(&wrote) {
        assert_eq!(name, named);
        // What 0.3.16 brings is as it comes: an iris in one thread, no
        // rim or fibers on it, a round or oval pupil, no lashes under it.
        assert_eq!(eye.iris_shading, IrisShading::Solid, "{name}");
        assert!(
            !eye.limbus && !eye.fibers && !eye.pupil_slit && !eye.lower_lashes,
            "{name}: {eye:?}"
        );
        // Written again, it's what 0.3.15 wrote of it, every field as
        // it was, with what's new beside it.
        let written = serde_json::to_value(eye).unwrap();
        let fields = was.as_object().expect("an eye's fields");
        assert_eq!(fields.len(), 29, "{name}");
        for (key, value) in fields {
            assert_eq!(written.get(key), Some(value), "{name}: {key}");
        }
        // Made again, its parts are those it was saved with, each sewn
        // as it was, where it was.
        let made = SmartKind::Eye(eye.clone()).made();
        let parts: Vec<&str> = smart.parts.iter().map(|part| part.part.as_str()).collect();
        let now: Vec<&str> = made.iter().map(|(part, _)| part.as_str()).collect();
        assert_eq!(now, parts, "{name}");
        for ((part, object), member) in made.iter().zip(read.smart_members(*group)) {
            let member = read.object(member).unwrap();
            let (one, other) = (member.path.bounds(), object.path.bounds());
            // (Lashes to 0.06 mm: 0.3.15 leaned one rooted on a bend of
            // the lid's line, as a sleeping eye's middle one is, the way of
            // one stretch or the other as the last figure of its place
            // fell, which wasn't the same on a Mac as on Linux; since
            // 0.3.16 it leans the way of the two alike, half way between,
            // its tip 0.025 to 0.053 mm from where 0.3.15 had it on a Mac.)
            let near = if part.as_str() == "lashes" { 0.06 } else { 0.02 };
            assert!(
                member.stitch.kind() == object.stitch.kind()
                    && member.thread == object.thread
                    && member.spool == object.spool
                    && one.min.distance(other.min) < near
                    && one.max.distance(other.max) < near,
                "{name}, {}: {} in {:?} at {one:?} in the file, and {} in {:?} at {other:?} made now",
                member.name,
                member.stitch.kind(),
                member.thread,
                object.stitch.kind(),
                object.thread,
            );
        }
    }
    // Sewn as it was read, with nothing to tell of.
    let sewn = plan::plan(&read);
    assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
    assert!(sewn.stitch_count() > 10_000, "{}", sewn.stitch_count());
}

/// What 0.3.15 wrote of each eye in the file, as it's there: the name
/// of its group, and the eye's fields.
fn written_by_0_3_15(svg: &str) -> Vec<(String, serde_json::Value)> {
    let start = svg.find("data-broidy=\"").expect("the design's own data") + "data-broidy=\"".len();
    let end = start + svg[start..].find('"').unwrap();
    let data = (svg[start..end]
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">"))
    .replace("&amp;", "&");
    let data: serde_json::Value = serde_json::from_str(&data).expect("the design's data, read");
    (data["groups"].as_array().expect("its groups").iter())
        .filter(|group| !group["smart"]["of"]["eye"].is_null())
        .map(|group| {
            let name = group["name"].as_str().unwrap_or_default().to_string();
            (name, group["smart"]["of"]["eye"].clone())
        })
        .collect()
}
