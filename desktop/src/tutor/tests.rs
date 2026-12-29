use super::*;
use crate::assistant::{Line, Offer};
use broidy_mcp::Role;
use serde_json::json;

/// What asks to be taught, in so many words: one of the phrases as
/// whole words, in a clause of its own; not what's in quotes, which is
/// lettering for the design; and not where it's said not to.
#[test]
fn a_message_asks_to_be_taught_in_so_many_words() {
    for asks in [
        "Teach me to draw a leaf",
        "teach me",
        "Can you TEACH me satin columns?",
        "A lesson on fills, please",
        "I'd like a tutorial",
        "Demonstrate the Pen",
        "show me how to make a border",
        "Show us how it's done",
        "Show how a star is drawn",
        "show me the steps",
        "Walk me through lettering",
        "guide me through it",
        "Take me through the Stitch panel",
        "A flower, step by step",
        "A flower, step-by-step.",
        // A negation in another clause doesn't take it back.
        "I don't know how, teach me",
        "Not now. Teach me later",
        // An apostrophe isn't a quote.
        "Don't just draw it, teach me how it's done",
        // The other languages the window speaks.
        "Me ensina a fazer uma folha",
        "Ensina-me a bordar",
        "Mostre-me como se faz",
        "Enséñame a hacer un borde",
        "Muéstrame cómo se hace",
        "Apprends-moi à broder",
        "Montre-moi comment faire",
        "Bring mir bei, wie das geht",
        "Zeig mir, wie man das macht",
        "Insegnami a ricamare",
        "Mostrami come si fa",
        "Leer me een blad maken",
        "Laat me zien hoe het moet",
        "Naucz mnie haftować",
        "Pokaż mi, jak to zrobić",
        "Bana öğret",
        "Nasıl yapıldığını göster",
        "Научи меня вышивать",
        "Научите меня делать гладь",
        "Покажи, как это сделать",
        "Покажите мне, как сделать кайму",
        "刺繍を教えてください",
        "教我怎么做",
        "가르쳐 주세요",
    ] {
        assert!(asks_to_be_taught(asks), "{asks}");
    }
    for plain in [
        "A leaf with a satin border",
        "",
        // Whole words only.
        "A card for my teacher",
        "Teaching is hard",
        "Two lessons a week, written in satin",
        "Show me the design",
        "show me",
        // What's in quotes is lettering.
        "Write \"teach me\" under the apple",
        "Letter it 'Show me how' in red",
        "Add “a lesson learned” round the edge",
        "Écris «apprends-moi» dessous",
        "「教えて」と入れて",
        // Said not to.
        "Don't teach me, just do it",
        "do not show me how",
        "No lesson, please",
        "Never mind the tutorial",
        "Make it without a lesson",
        "Just the border, not step by step",
        "Não me ensina, só faz",
        "Ne me montre pas comment, fais-le",
        "Zeig mir nicht wie, mach es einfach",
        "Non insegnami niente",
        "Nie pokaż mi jak",
        // (Russian says not to with another form of the word, не учи,
        // не показывай, which no phrase is in; said with the same form,
        // it's taken back as in the others.)
        "Не учи меня, просто сделай",
        "Не показывай мне, как это делается",
        "Не надо: научи меня потом",
        "Напиши «научи меня» под яблоком",
        "教えないで",
        "不要教我",
        "가르치지 마",
    ] {
        assert!(!asks_to_be_taught(plain), "{plain}");
    }
    // A negation counts within seven words before, and not past "but"
    // or "instead".
    assert!(!asks_to_be_taught("I do not want you to really teach me"));
    assert!(asks_to_be_taught(
        "not one of those two three four five six seven eight teach me"
    ));
    assert!(asks_to_be_taught("Don't draw it but teach me"));
    assert!(asks_to_be_taught("No drawing instead teach me"));
}

fn past(role: Role, asked: &str, said: &str) -> Past {
    Past {
        role,
        asked: asked.to_string(),
        taught: false,
        tools: Vec::new(),
        card: None,
        said: Some(said.to_string()),
    }
}

/// What one agent did is summed up for the other, which shares nothing
/// with it: what was asked, a lesson given, the tools that changed
/// something, a card raised, and its last words, each cut to length;
/// the three latest turns at most, and never an agent's own.
#[test]
fn the_other_agents_turns_are_summed_up_in_a_few_lines() {
    assert_eq!(handoff(&[], Role::Teacher), None);
    // An agent's own turns are no news to it.
    let own = [past(Role::Teacher, "Teach me a leaf", "That's a leaf.")];
    assert_eq!(handoff(&own, Role::Teacher), None);

    let mut work = past(
        Role::Work,
        &format!("A leaf\nin green {}", "x".repeat(300)),
        &"y".repeat(400),
    );
    work.tools = (1..=10).map(|n| format!("tool_{n}")).collect();
    work.card = Some("z".repeat(200));
    let told = handoff(std::slice::from_ref(&work), Role::Teacher).expect("news");
    assert!(told.starts_with('[') && told.ends_with(']'), "{told}");
    assert!(told.contains("shares nothing with you"), "{told}");
    // On one line, cut to 240; the answer to 320; the task to 120.
    let asked: String = format!("A leaf in green {}", "x".repeat(300))
        .chars()
        .take(240)
        .collect();
    assert!(told.contains(&format!("\"{asked}…\"")), "{told}");
    assert!(told.contains(&format!("\"{}…\"", "y".repeat(320))) && !told.contains(&"y".repeat(321)));
    assert!(told.contains(&format!("\"{}…\"", "z".repeat(120))) && !told.contains(&"z".repeat(121)));
    assert!(told.contains("the next message is their answer"), "{told}");
    // Eight tools at most.
    assert!(told.contains("tool_1, tool_2") && told.contains("tool_8") && !told.contains("tool_9"));
    // The teacher is told the design may have changed, and that it comes
    // with the message: not to call for it.
    assert!(
        told.contains("may have changed") && !told.contains("read it again"),
        "{told}"
    );
    assert!(told.contains("the note of it below"), "{told}");

    // To the one that works: a lesson was given, in the window.
    let mut taught = past(Role::Teacher, "Teach me a leaf", "That's how a leaf is drawn.");
    taught.taught = true;
    let told = handoff(std::slice::from_ref(&taught), Role::Work).expect("news");
    assert!(
        told.contains("gave a lesson") && told.contains("may have changed"),
        "{told}"
    );
    assert!(told.contains("\"Teach me a leaf\"") && told.contains("\"That's how a leaf is drawn.\""));

    // The three latest of the other's since this one last answered.
    let turns = [
        past(Role::Teacher, "one", "1"),
        past(Role::Work, "own", "0"),
        past(Role::Teacher, "two", "2"),
        past(Role::Teacher, "three", "3"),
        past(Role::Teacher, "four", "4"),
        past(Role::Teacher, "five", "5"),
    ];
    let told = handoff(&turns, Role::Work).expect("news");
    for (word, there) in [
        ("one", false),
        ("own", false),
        ("two", false),
        ("three", true),
        ("four", true),
        ("five", true),
    ] {
        assert_eq!(told.contains(&format!("\"{word}\"")), there, "{word}: {told}");
    }
    let turns = [past(Role::Teacher, "one", "1"), past(Role::Work, "own", "0")];
    assert_eq!(handoff(&turns, Role::Work), None);
}

/// A turn is summed up from the chat's own lines.
#[test]
fn a_turn_is_summed_up_from_its_lines() {
    let step = |tool: &str| Line::Step {
        tool: tool.to_string(),
        given: String::new(),
        failed: None,
        id: String::new(),
        running: false,
    };
    let lines = [
        Line::You("Earlier".into()),
        Line::Said("Before.".into()),
        Line::You("A leaf".into()),
        Line::Info("The agent that draws answers from here.".into()),
        step("get_design"),
        step("add_shape"),
        step("add_shape"),
        step("update_object"),
        Line::Said("A leaf.".into()),
        Line::Said("  ".into()),
        Line::Offer {
            task: "a leaf".into(),
            state: Offer::Open,
        },
        Line::Done(String::new()),
    ];
    let summed = Past::of(Role::Work, &lines).expect("a turn");
    assert_eq!(summed.asked, "A leaf");
    assert_eq!(summed.tools, ["add_shape", "update_object"]);
    assert_eq!(summed.card.as_deref(), Some("a leaf"));
    assert_eq!(summed.said.as_deref(), Some("A leaf."));
    assert!(!summed.taught);
    let lines = [Line::You("Teach me".into()), step("gui_guide"), step("teach")];
    let summed = Past::of(Role::Teacher, &lines).expect("a turn");
    assert!(summed.taught && summed.tools.is_empty() && summed.said.is_none());
    assert_eq!(Past::of(Role::Work, &[]), None);
}

fn steps(count: usize, long: usize) -> Vec<serde_json::Value> {
    (1..=count)
        .map(|n| json!({"say": format!("Step {n} {}", "w".repeat(long)), "do": [{"tool": "Fill"}, {"key": "Escape"}]}))
        .collect()
}

/// A message to the teacher while a lesson is open carries a note of
/// the lesson: what it's called, how it stands, the step it's at, its
/// steps as they were given and what to do. A long lesson's note keeps
/// the step asked about and its neighbours, within 8,000 characters.
#[test]
fn a_message_about_an_open_lesson_carries_a_note_of_it() {
    let open = Open {
        id: None,
        title: Some("A leaf".into()),
        step: 2,
        standing: Standing::Paused,
        steps: steps(3, 4),
    };
    let note = lesson_note(&open);
    assert!(note.starts_with('[') && note.ends_with(']'));
    assert!(
        note.contains("\"A leaf\"") && note.contains("paused at step 2 of 3"),
        "{note}"
    );
    assert!(note.contains("Step 2 says: \"Step 2 wwww\""), "{note}");
    for n in 1..=3 {
        assert!(note.contains(&format!("{n}. {{")), "{note}");
    }
    assert!(
        note.contains("`from`") && note.contains("a sentence or two") && note.contains("End"),
        "{note}"
    );
    assert!(!note.contains("Some of its steps"));
    // How it stands.
    let stands = |standing, step| {
        lesson_note(&Open {
            standing,
            step,
            ..open.clone()
        })
    };
    assert!(stands(Standing::Shown, 3).contains("played through all 3 steps"));
    assert!(stands(Standing::Stopped, 2).contains("stopped at step 2 of 3, which couldn't be shown"));
    assert!(stands(Standing::Playing, 1).contains("playing, at step 1 of 3"));

    // Too long to give whole: the steps nearest the one it's at, each
    // by its own number, said to be some of them.
    let long = Open {
        step: 20,
        steps: steps(40, 600),
        ..open.clone()
    };
    let note = lesson_note(&long);
    assert!(note.contains("Some of its steps"), "{}", &note[..400]);
    assert!(note.contains("\n20. {") && note.contains("\n19. {") && note.contains("\n21. {"));
    assert!(!note.contains("\n1. {") && !note.contains("\n40. {"));
    let given = note.split("each by its number):").nth(1).expect("the steps");
    let given = given.split("\nWhat to do").next().expect("the steps");
    assert!(given.chars().count() <= 8000, "{}", given.chars().count());
    assert!(given.chars().count() > 6000, "{}", given.chars().count());

    // The step itself too long: its number, its sentence cut short,
    // and how many actions were left out.
    let huge = Open {
        step: 1,
        steps: steps(2, 9000),
        ..open.clone()
    };
    let note = lesson_note(&huge);
    assert!(note.contains("2 actions left out"), "{}", &note[note.len() - 900..]);
    assert!(note.contains(&format!("Step 1 {}…", "w".repeat(293))) && !note.contains(&"w".repeat(400)));
}

/// A reference picture laid on the design is in the design's note, by
/// its id and what it's called: a lesson that draws over it is asked
/// for without the design being read first. A design with none says
/// nothing of pictures, and one that's hidden isn't one to draw over.
#[test]
fn the_designs_note_lists_the_reference_pictures_laid() {
    use broidy_engine::raster::Raster;
    let mut design = broidy_engine::model::Design::new("Untitled");
    let bare = design_note("Untitled", "design-1", &design);
    assert!(!bare.contains("picture"), "{bare}");
    let picture = Raster::from_fn(8, 6, |x, _| [x as u8 * 30, 20, 40, 255]).png();
    let house = design
        .add_reference_in_hoop("house.png", picture.clone(), 5.0)
        .expect("laid");
    let hidden = design.add_reference_in_hoop("sketch.png", picture, 5.0).expect("laid");
    let unseen = design.references.iter_mut().find(|reference| reference.id == hidden);
    unseen.expect("the second").hidden = true;
    let note = design_note("Untitled", "design-1", &design);
    assert!(
        note.contains(&format!("Reference pictures laid: {} \"house.png\"", house.0)),
        "{note}"
    );
    assert!(!note.contains("sketch.png"), "{note}");
    assert!(
        note.starts_with("[The design in front: ") && note.ends_with(".]"),
        "{note}"
    );
}
