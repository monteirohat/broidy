//! The teacher behind the Agent panel's chat: which of the panel's two
//! agents a message is for, and what each is told of the other and of
//! the lesson that's open.
//!
//! The panel has one conversation and two agents: the one that makes
//! and changes designs, and the teacher, which shows how a thing is
//! done in a lesson (see [`broidy_mcp::Role`]). They share nothing but
//! the design, so each is told in a few lines what the other did since
//! it last answered ([`handoff`]); and a message sent while a lesson is
//! open goes with a note of the lesson ([`lesson_note`]). A message
//! that asks to be taught in so many words is the teacher's
//! ([`asks_to_be_taught`]). Nothing here is shown to the person: these
//! are words for an agent, in English.

use crate::assistant::Line;
use broidy_mcp::Role;
use serde_json::Value;

// --- asking in so many words ---------------------------------------------------------

/// What asks to be taught, each as whole words one after another:
/// English first, then the other languages the window speaks ("teach
/// me" and "show me how", as each says them to one person).
const PHRASES: &[&str] = &[
    "teach",
    "lesson",
    "tutorial",
    "demonstrate",
    "show me how",
    "show us how",
    "show how",
    "show me the steps",
    "walk me through",
    "guide me through",
    "take me through",
    "step by step",
    "step-by-step",
    // Portuguese.
    "ensina-me",
    "ensine-me",
    "me ensina",
    "me ensine",
    "mostra-me como",
    "mostre-me como",
    "me mostra como",
    "me mostre como",
    // Spanish.
    "enséñame",
    "ensename",
    "enséñeme",
    "muéstrame cómo",
    "muestrame como",
    "muéstreme cómo",
    // French.
    "apprends-moi",
    "apprends moi",
    "apprenez-moi",
    "montre-moi comment",
    "montrez-moi comment",
    // German.
    "bring mir bei",
    "bringen sie mir bei",
    "zeig mir wie",
    "zeigen sie mir wie",
    // Italian.
    "insegnami",
    "mi insegni",
    "mostrami come",
    "fammi vedere come",
    // Dutch.
    "leer me",
    "leer mij",
    "laat me zien hoe",
    "laat mij zien hoe",
    // Polish.
    "naucz mnie",
    "pokaż mi jak",
    "pokaz mi jak",
    // Turkish.
    "bana öğret",
    "öğret bana",
    "nasıl yapıldığını göster",
    "nasıl yapılır göster",
];

/// The words that take a request back, said before it in its clause.
const NOT: &[&str] = &[
    "don't", "dont", "don’t", "not", "no", "never", "without", // English
    "ne", "pas", "sans", "jamais", // French
    "nicht", "kein", "keine", "ohne", "nie", // German (and Polish's nie)
    "non", "não", "nao", "sem", "senza", "nunca", "mai", "sin", // Italian, Portuguese, Spanish
    "niet", "geen", "zonder", "nooit", // Dutch
    "bez", "nigdy", // Polish
];

/// Looking back for one of those stops at these.
const TURNS: &[&str] = &["but", "instead"];

/// How many words before a phrase one of them is looked for in.
const BEFORE: usize = 7;

/// The same, where words aren't set apart: what asks, and the ways of
/// saying not to that it's found in.
const UNSPACED: &[(&str, &[&str])] = &[
    // (Japanese says not to in the word itself: 教えないで.)
    ("教えて", &[]),
    ("教我", &["不要教", "别教", "別教", "不用教"]),
    ("教教我", &[]),
    ("演示", &["不要演示", "不用演示"]),
    ("가르쳐", &["가르쳐주지 마", "가르쳐 주지 마"]),
    ("알려줘", &["알려주지 마"]),
];

/// A text without what's in quotation marks: that's lettering for the
/// design, not something asked. A straight quote opens one only where
/// it doesn't follow a letter or a figure, so an apostrophe stays.
fn unquoted(text: &str) -> String {
    let closes = |opens: char| match opens {
        '"' => Some('"'),
        '\'' => Some('\''),
        '“' | '„' => Some('”'),
        '‘' => Some('’'),
        '«' => Some('»'),
        '「' => Some('」'),
        '『' => Some('』'),
        _ => None,
    };
    let letters: Vec<char> = text.chars().collect();
    let mut kept = String::new();
    let mut at = 0;
    while at < letters.len() {
        let letter = letters[at];
        let straight = matches!(letter, '"' | '\'');
        let after_a_letter = at > 0 && letters[at - 1].is_alphanumeric();
        let ends = closes(letter)
            .filter(|_| !(straight && after_a_letter))
            .and_then(|closing| (letters[at + 1..].iter()).position(|after| *after == closing));
        match ends {
            Some(length) => {
                kept.push(' ');
                at += length + 2;
            }
            None => {
                kept.push(letter);
                at += 1;
            }
        }
    }
    kept
}

/// Whether a message asks to be taught, in so many words: one of the
/// phrases, as whole words, in a clause where it isn't said not to.
/// What's in quotation marks doesn't count.
pub fn asks_to_be_taught(text: &str) -> bool {
    let text = unquoted(text).to_lowercase();
    // (German and Polish set "how" off with a comma: one clause still.)
    let text = text.replace(", wie ", " wie ").replace(", jak ", " jak ");
    let clauses = text.split([',', '.', ';', '!', '?', '\n', '。', '、', '，']);
    for clause in clauses {
        if (UNSPACED.iter()).any(|(asks, nots)| clause.contains(asks) && !nots.iter().any(|not| clause.contains(not))) {
            return true;
        }
        let words: Vec<&str> = clause
            .split(|letter: char| letter.is_whitespace() || matches!(letter, ':' | '(' | ')' | '¿' | '¡'))
            .map(|word| word.trim_matches(|letter: char| !letter.is_alphanumeric()))
            .filter(|word| !word.is_empty())
            .collect();
        for phrase in PHRASES {
            let sought: Vec<&str> = phrase.split(' ').collect();
            let found = (words.windows(sought.len()).enumerate()).filter(|(_, there)| *there == sought.as_slice());
            for (at, _) in found {
                let before = &words[at.saturating_sub(BEFORE)..at];
                let back = before.iter().rev().take_while(|word| !TURNS.contains(word));
                if !back.into_iter().any(|word| NOT.contains(word)) {
                    return true;
                }
            }
        }
    }
    false
}

// --- what one agent is told of the other ------------------------------------------------

/// A turn an agent had, as the other is told of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    pub role: Role,
    /// What the person asked.
    pub asked: String,
    /// It gave a lesson in the window.
    pub taught: bool,
    /// The tools it used that change something, each once.
    pub tools: Vec<String>,
    /// It asked whether to teach or do: what for.
    pub card: Option<String>,
    /// The last thing it said.
    pub said: Option<String>,
}

/// The most of what was asked, of a card's task and of an answer that's
/// passed on; of the tools named; and of the turns.
const ASKED: usize = 240;
const TASK: usize = 120;
const SAID: usize = 320;
const TOOLS: usize = 8;
const TURNS_TOLD: usize = 3;

/// A text on one line, cut to so many letters.
fn cut(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.chars().count() > most {
        true => format!("{}…", line.chars().take(most).collect::<String>()),
        false => line,
    }
}

impl Past {
    /// The turn the chat's lines end with, from the person's last
    /// message on, as the agent in this role had it.
    pub fn of(role: Role, lines: &[Line]) -> Option<Past> {
        let from = lines.iter().rposition(|line| matches!(line, Line::You(_)))?;
        let Line::You(asked) = &lines[from] else {
            return None;
        };
        let mut past = Past {
            role,
            asked: asked.clone(),
            taught: false,
            tools: Vec::new(),
            card: None,
            said: None,
        };
        for line in &lines[from + 1..] {
            match line {
                Line::Step { tool, .. } if tool == "teach" => past.taught = true,
                // (What the teacher has too only looks.)
                Line::Step { tool, .. } if !Role::Teacher.has(tool) && tool != broidy_mcp::CARD => {
                    if !past.tools.contains(tool) {
                        past.tools.push(tool.clone());
                    }
                }
                Line::Offer { task, .. } => past.card = Some(task.clone()),
                Line::Said(said) if !said.trim().is_empty() => past.said = Some(said.clone()),
                _ => {}
            }
        }
        Some(past)
    }
}

/// What an agent is told, before a message, of the turns the other had
/// since it last answered: the three latest at most. None: there's no
/// news.
pub fn handoff(turns: &[Past], to: Role) -> Option<String> {
    let news: Vec<&Past> = turns.iter().rev().take_while(|past| past.role != to).collect();
    if news.is_empty() {
        return None;
    }
    let other = match to {
        Role::Teacher => "the one that makes and changes designs",
        Role::Work => "the teacher, which shows how things are done",
    };
    let mut told = format!(
        "[Since you last answered, the person has been with the other agent of this panel, {other}. \
         It shares nothing with you but the design, and this is all you know of it:"
    );
    for past in news.into_iter().take(TURNS_TOLD).rev() {
        told += &format!("\n- They asked: \"{}\".", cut(&past.asked, ASKED));
        if past.taught {
            told += " It gave a lesson in the window.";
        }
        if !past.tools.is_empty() {
            let tools: Vec<&str> = past.tools.iter().take(TOOLS).map(String::as_str).collect();
            told += &format!(" It used: {}.", tools.join(", "));
        }
        if let Some(task) = &past.card {
            told += &format!(
                " It asked whether they'd rather be shown how or have it done, for \"{}\": the next message is their answer.",
                cut(task, TASK)
            );
        }
        if let Some(said) = &past.said {
            told += &format!(" It answered: \"{}\".", cut(said, SAID));
        }
    }
    told += match to {
        // (The design comes with the message: nothing to call for.)
        Role::Teacher => "\nThe design may have changed: it's as the note of it below says.]",
        Role::Work => "\nA lesson's steps are carried out in the window, on the design: it may have changed.]",
    };
    Some(told)
}

// --- the lesson that's open ----------------------------------------------------------------

/// How an open lesson stands, as the teacher is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Every step was shown.
    Shown,
    /// It stopped at a step that couldn't be shown.
    Stopped,
    Paused,
    Playing,
}

/// The lesson that's open on the design in front, as the panel knows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    /// What its card and its kept copy go by, where it has them.
    pub id: Option<String>,
    pub title: Option<String>,
    /// The step it's at, from 1.
    pub step: usize,
    pub standing: Standing,
    /// Its steps, each as the agent gave it.
    pub steps: Vec<Value>,
}

/// The most of a lesson's steps a note gives, in letters; and of a
/// step's sentence where the step itself is too long.
const STEPS: usize = 8000;
const SENTENCE: usize = 300;

fn sentence(step: &Value) -> &str {
    step.get("say").and_then(Value::as_str).unwrap_or("")
}

/// What the teacher is told of the design in front with every message,
/// so that it needn't call for it before its first step: what the
/// design goes by, its hoop, and its objects in the order they're sewn,
/// each by name, stitch, thread and place.
pub fn design_note(title: &str, goes_by: &str, design: &broidy_engine::model::Design) -> String {
    let whole = |mm: f64| match mm.fract() == 0.0 {
        true => format!("{mm:.0}"),
        false => format!("{mm:.1}"),
    };
    let objects = crate::rehearsal::seen(design);
    let count = match objects.len() {
        0 => String::new(),
        1 => "1 object: ".to_string(),
        count => format!("{count} objects, in the order they're sewn: "),
    };
    // (The pictures laid to draw over, each by its id: a lesson that
    // draws one is asked for without the design being read first.)
    let pictures: Vec<String> = (design.references.iter())
        .filter(|reference| !reference.hidden)
        .map(|reference| format!("{} \"{}\"", reference.id.0, design.reference_name(reference.id)))
        .collect();
    let laid = match pictures.is_empty() {
        true => String::new(),
        false => format!(". Reference pictures laid: {}", pictures.join(", ")),
    };
    format!(
        "[The design in front: \"{title}\" ({goes_by}), hoop {} × {} mm, {count}{}{laid}.]",
        whole(design.hoop.width),
        whole(design.hoop.height),
        crate::rehearsal::listed(&objects)
    )
}

/// What the teacher is told with a message sent while a lesson is
/// open: the lesson, how it stands, its steps as they were given (those
/// nearest the one it's at, where they don't all fit), and what to do.
pub fn lesson_note(open: &Open) -> String {
    let count = open.steps.len();
    let at = open.step.clamp(1, count.max(1));
    let stands = match open.standing {
        Standing::Shown => format!("has been played through all {count} steps"),
        Standing::Stopped => format!("stopped at step {at} of {count}, which couldn't be shown"),
        Standing::Paused => format!("is paused at step {at} of {count}"),
        Standing::Playing => format!("is playing, at step {at} of {count}"),
    };
    let title = open.title.as_deref().unwrap_or("A lesson");
    let mut note = format!("[A lesson is open in the window: \"{title}\". It {stands}.");
    if let Some(step) = open.steps.get(at - 1) {
        note += &format!(" Step {at} says: \"{}\".", cut(sentence(step), SENTENCE));
    }
    note += " The person's message is about it.";
    let lines: Vec<String> = (open.steps.iter().enumerate())
        .map(|(place, step)| format!("\n{}. {step}", place + 1))
        .collect();
    let long = |lines: &[String]| lines.iter().map(|line| line.chars().count()).sum::<usize>();
    if long(&lines) <= STEPS {
        note += "\nIts steps, as you gave them:";
        note.extend(lines);
    } else if lines.get(at - 1).is_none_or(|line| line.chars().count() > STEPS) {
        let actions = (open.steps.get(at - 1))
            .and_then(|step| step.get("do"))
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let says = open.steps.get(at - 1).map_or("", sentence);
        note += &format!(
            "\nIts steps are too long to give again here. Step {at}: \"{}\" ({actions} actions left out).",
            cut(says, SENTENCE)
        );
    } else {
        // The one it's at, then its neighbours on either side, a step
        // at a time, for as long as they fit whole.
        let length = |place: usize| lines[place].chars().count();
        let (mut first, mut last) = (at - 1, at - 1);
        let mut room = STEPS - length(at - 1);
        loop {
            let mut grew = false;
            if last + 1 < count && length(last + 1) <= room {
                last += 1;
                room -= length(last);
                grew = true;
            }
            if first > 0 && length(first - 1) <= room {
                first -= 1;
                room -= length(first);
                grew = true;
            }
            if !grew {
                break;
            }
        }
        note += "\nSome of its steps, as you gave them (the ones nearest, each by its number):";
        note.extend(lines[first..=last].iter().cloned());
    }
    note += "\nWhat to do: if they say the lesson leaves something out or gets something wrong, put it right: \
             change the lesson, don't just answer or promise to. To answer a question, reply in a sentence or two \
             and don't call teach: your answer is shown on the lesson's bar. To change the lesson, call teach with \
             `from`, the number of the first step to replace, and the steps from there on. If they ask for \
             something that has nothing to do with it, ask them to press End first. Never throw away steps that \
             haven't been shown yet to answer a question.]";
    note
}

#[cfg(test)]
mod tests;
