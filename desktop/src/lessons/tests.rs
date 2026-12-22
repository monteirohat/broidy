use super::*;
use broidy_engine::geom::{Path as Outline, Rect, pt};
use broidy_engine::model::{Color, FillStitch, Object, Stitch};
use serde_json::json;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("broidy-lessons-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn id(n: usize) -> String {
    format!("{n:016x}")
}

fn lesson(n: usize) -> Kept {
    Kept {
        id: id(n),
        video_title: None,
        title: Some(format!("Lesson {n}")),
        steps: vec![json!({"say": "Draw a square.", "do": [{"tool": "Rectangle"}]})],
        start: format!("<svg><!-- {n} --></svg>"),
        picked: vec![0],
        tool: "Select".into(),
        look: Look::default(),
        end: None,
        changed: 0,
        practice: false,
        pictures: Vec::new(),
    }
}

fn there(folder: &Path) -> Vec<String> {
    let mut there: Vec<String> = (std::fs::read_dir(folder).unwrap().flatten())
        .map(|each| each.file_name().to_string_lossy().into_owned())
        .collect();
    there.sort();
    there
}

/// Lessons are kept in a folder for each, whole, the fifty last changed
/// and no more, in memory and in the folder; read back by an app that's
/// started again; and one that isn't there, or can't be read, is none.
#[test]
fn lessons_are_kept_in_their_folder_the_fifty_last_changed() {
    let folder = folder("fifty");
    let mut lessons = Lessons::kept_in(Some(folder.clone()));
    // (Nothing's made there until one is kept.)
    assert_eq!(lessons.steps(&id(7)), None);
    assert!(!folder.exists());
    for n in 0..MOST + 2 {
        lessons.keep(lesson(n));
    }
    lessons.settle();
    assert_eq!(lessons.steps(&id(0)), None);
    assert_eq!(lessons.steps(&id(1)), None);
    assert_eq!(lessons.steps(&id(2)), Some(1));
    let kept = there(&folder);
    assert_eq!(kept.len(), MOST);
    assert_eq!((kept[0].as_str(), kept[MOST - 1].as_str()), (&*id(2), &*id(MOST + 1)));
    // Each whole: the lesson, where it began, and nothing left of the writing.
    assert_eq!(there(&folder.join(id(9))), ["lesson.json", "start.svg"]);

    // Kept again, one is the latest changed: others go before it.
    let mut again = lesson(2);
    again.steps.push(json!({"say": "And another."}));
    again.end = Some("00ff".into());
    lessons.keep(again);
    lessons.keep(lesson(MOST + 2));
    lessons.keep(lesson(MOST + 3));
    lessons.settle();
    assert_eq!(lessons.steps(&id(2)), Some(2));
    assert_eq!(lessons.steps(&id(3)), None);
    assert_eq!(lessons.steps(&id(4)), None);
    let kept = there(&folder);
    assert_eq!(kept.len(), MOST);
    assert!(kept.contains(&id(2)) && !kept.contains(&id(3)) && !kept.contains(&id(4)));

    // An app started again reads them as they were kept.
    let mut later = Lessons::kept_in(Some(folder.clone()));
    let read = later.get(&id(2)).expect("kept");
    assert_eq!(read.title.as_deref(), Some("Lesson 2"));
    assert_eq!(read.steps.len(), 2);
    assert_eq!(
        read.steps[0],
        json!({"say": "Draw a square.", "do": [{"tool": "Rectangle"}]})
    );
    assert_eq!(read.start, "<svg><!-- 2 --></svg>");
    assert_eq!((read.picked.as_slice(), read.tool.as_str()), (&[0][..], "Select"));
    assert_eq!(read.end.as_deref(), Some("00ff"));
    assert_eq!(later.steps(&id(9)), Some(1));
    assert_eq!(later.steps(&id(3)), None);
    // One there never was, one that names somewhere else, one that
    // can't be read: none.
    assert!(later.get("00000000000000ff").is_none());
    assert!(later.get("../chats").is_none());
    std::fs::write(folder.join(id(10)).join("lesson.json"), "{").unwrap();
    assert!(later.get(&id(10)).is_none());
    // Let go of, it's gone from there.
    later.forget(&id(9));
    later.settle();
    assert_eq!(later.steps(&id(9)), None);
    assert!(!folder.join(id(9)).exists());

    // With nowhere to keep them, for as long as the app runs.
    let mut nowhere = Lessons::kept_in(None);
    nowhere.keep(lesson(1));
    nowhere.settle();
    assert_eq!(nowhere.get(&id(1)).map(|kept| kept.steps.len()), Some(1));
    std::fs::remove_dir_all(folder).unwrap();
}

/// A design is known again by what it holds, whatever it's called; and
/// a lesson's id is sixteen hexadecimal digits, no two alike.
#[test]
fn a_design_is_known_again_by_what_it_holds() {
    let mut design = Design::new("Bluebell");
    let before = drawn(&design);
    let mut renamed = design.clone();
    renamed.name = "Something else".into();
    assert_eq!(drawn(&renamed), before);
    design.add(Object::new(
        Outline::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0))),
        Stitch::Fill(FillStitch::default()),
        Color::rgb(200, 16, 46),
    ));
    let after = drawn(&design);
    assert_ne!(after, before);
    let (short, other) = (fingerprint(&after), fingerprint(&before));
    assert!(
        short.len() == 16 && short.chars().all(|c| c.is_ascii_hexdigit()),
        "{short}"
    );
    assert_ne!(short, other);
    assert_eq!(fingerprint(&after), short);
    let (one, two) = (new_id(), new_id());
    assert!(one.len() == 16 && one.chars().all(|c| c.is_ascii_hexdigit()), "{one}");
    assert_ne!(one, two);
}

/// A lesson's id names its own folder and no other: one that would
/// name somewhere else is neither written nor taken away.
#[test]
fn an_id_that_names_another_folder_reaches_nothing() {
    let root = folder("ids");
    let (folder, beside) = (root.join("lessons"), root.join("chats"));
    std::fs::create_dir_all(&beside).unwrap();
    std::fs::write(beside.join("kept.json"), "{}").unwrap();
    let mut lessons = Lessons::kept_in(Some(folder.clone()));
    lessons.keep(lesson(1));
    lessons.forget("../chats");
    let mut astray = lesson(2);
    astray.id = "../chats/lesson".into();
    lessons.keep(astray);
    lessons.settle();
    assert_eq!(there(&beside), ["kept.json"]);
    assert_eq!(there(&folder), [id(1)]);
    assert!(lessons.get("../chats/lesson").is_none());
    std::fs::remove_dir_all(root).unwrap();
}

/// Only a lesson's own folder is ever taken away: one named as a
/// lesson's id is (sixteen hexadecimal digits) with the lesson written
/// in it. Whatever else is in the lessons' folder (a folder of someone's
/// own, a file, a folder with a shorter name in the same digits, one
/// with a name like an id's and no lesson in it) is left where it is
/// when the lessons over fifty are taken away, and when one is let go.
#[test]
fn what_isnt_a_lessons_own_folder_is_never_taken_away() {
    let folder = folder("stray");
    let strays = ["notes", "abc", "00000000000000ee"];
    for stray in strays {
        std::fs::create_dir_all(folder.join(stray)).unwrap();
        std::fs::write(folder.join(stray).join("mine.txt"), "kept").unwrap();
    }
    std::fs::write(folder.join("readme.txt"), "kept").unwrap();
    let mut lessons = Lessons::kept_in(Some(folder.clone()));
    for n in 0..MOST + 3 {
        lessons.keep(lesson(n));
    }
    // (Let go of by a name that's no lesson's, and by one that is with
    // no lesson there.)
    lessons.forget("abc");
    lessons.forget("00000000000000ee");
    lessons.settle();
    for stray in strays {
        let kept = std::fs::read_to_string(folder.join(stray).join("mine.txt"));
        assert_eq!(kept.ok().as_deref(), Some("kept"), "{stray} was taken away");
    }
    assert_eq!(
        std::fs::read_to_string(folder.join("readme.txt")).ok().as_deref(),
        Some("kept")
    );
    // The lessons themselves: the fifty last changed, as before.
    let kept: Vec<String> = (there(&folder).into_iter())
        .filter(|name| !strays.contains(&name.as_str()) && name != "readme.txt")
        .collect();
    assert_eq!(kept.len(), MOST, "{kept:?}");
    assert_eq!((kept[0].as_str(), kept[MOST - 1].as_str()), (&*id(3), &*id(MOST + 2)));
    // A name of some other length in those digits is no lesson's: it's
    // neither kept nor read.
    let mut short = lesson(1);
    short.id = "abc".into();
    lessons.keep(short);
    lessons.settle();
    assert_eq!(there(&folder.join("abc")), ["mine.txt"]);
    assert!(lessons.get("abc").is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

/// A lesson that lays a picture is kept with the picture, in a file of
/// its folder named by this app alone ("picture-1.png"), and read back
/// with it; a lesson whose list names any other file isn't written
/// there nor read from there, and a picture that's gone leaves the
/// lesson unreadable rather than half of one.
#[test]
fn a_lessons_picture_is_kept_beside_it_under_a_name_of_the_apps_own() {
    let folder = folder("pictures");
    let bytes = std::sync::Arc::new(vec![137, 80, 78, 71, 1, 2, 3]);
    let picture = crate::drawing::Picture {
        path: PathBuf::from("/Users/someone/Pictures/A House.PNG"),
        name: "A House".into(),
        bytes: bytes.clone(),
    };
    let mut kept = lesson(1);
    kept.pictures = vec![KeptPicture::of(&picture, 1)];
    assert_eq!(kept.pictures[0].file, "picture-1.png");
    let mut lessons = Lessons::kept_in(Some(folder.clone()));
    lessons.keep(kept);
    lessons.settle();
    assert_eq!(
        there(&folder.join(id(1))),
        ["lesson.json", "picture-1.png", "start.svg"]
    );
    assert_eq!(std::fs::read(folder.join(id(1)).join("picture-1.png")).unwrap(), *bytes);
    // (The picture's bytes aren't in the lesson's own file.)
    let text = std::fs::read_to_string(folder.join(id(1)).join("lesson.json")).unwrap();
    assert!(text.contains("picture-1.png") && !text.contains("bytes"), "{text}");
    let mut later = Lessons::kept_in(Some(folder.clone()));
    let read = later.get(&id(1)).expect("kept");
    assert_eq!(read.pictures.len(), 1);
    assert_eq!(
        (read.pictures[0].path.clone(), read.pictures[0].name.as_str()),
        (picture.path.clone(), "A House")
    );
    assert_eq!(read.pictures[0].bytes, bytes);

    // A name that isn't one of the app's own: neither written nor read.
    std::fs::write(folder.join("beside.png"), b"someone's own").unwrap();
    for (n, name) in [
        (2, "../beside.png"),
        (3, "start.svg"),
        (4, "picture-1.exe"),
        (5, "picture-x.png"),
        (6, "/etc/hosts"),
        (7, "picture-1.png/../../beside.png"),
    ] {
        let mut kept = lesson(n);
        kept.pictures = vec![KeptPicture {
            path: picture.path.clone(),
            name: "A House".into(),
            file: name.into(),
            bytes: std::sync::Arc::new(b"written over".to_vec()),
        }];
        let mut lessons = Lessons::kept_in(Some(folder.clone()));
        lessons.keep(kept);
        lessons.settle();
        assert_eq!(there(&folder.join(id(n))), ["lesson.json", "start.svg"], "{name}");
        assert_eq!(
            std::fs::read(folder.join("beside.png")).unwrap(),
            b"someone's own",
            "{name}"
        );
        let mut later = Lessons::kept_in(Some(folder.clone()));
        assert!(later.get(&id(n)).is_none(), "{name} was read");
    }
    // A picture that's gone: the lesson isn't read without it.
    std::fs::remove_file(folder.join(id(1)).join("picture-1.png")).unwrap();
    let mut later = Lessons::kept_in(Some(folder.clone()));
    assert!(later.get(&id(1)).is_none());
    let _ = std::fs::remove_dir_all(&folder);
}
