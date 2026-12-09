//! The app's words, in English and in Brazilian Portuguese.

use std::sync::atomic::{AtomicU8, Ordering};

/// The languages the app speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Portuguese,
}

static SPOKEN: AtomicU8 = AtomicU8::new(0);

impl Language {
    /// The language the computer is set to, where the app speaks it:
    /// English otherwise.
    pub fn of_the_computer() -> Language {
        match sys_locale::get_locale() {
            Some(locale) if locale.to_ascii_lowercase().starts_with("pt") => Language::Portuguese,
            _ => Language::English,
        }
    }

    /// Has the app speak this language from now on.
    pub fn speak(self) {
        SPOKEN.store(self as u8, Ordering::Relaxed);
    }

    pub fn spoken() -> Language {
        match SPOKEN.load(Ordering::Relaxed) {
            1 => Language::Portuguese,
            _ => Language::English,
        }
    }
}

/// Everything the app says, in one language.
pub struct Words {
    pub file: &'static str,
    pub new: &'static str,
    pub open: &'static str,
    pub open_recent: &'static str,
    pub gallery: &'static str,
    pub save: &'static str,
    pub save_as: &'static str,
    pub nothing_opened_lately: &'static str,
    pub about: &'static str,
    pub hide: &'static str,
    pub hide_others: &'static str,
    pub show_all: &'static str,
    pub quit: &'static str,

    pub untitled: &'static str,
    pub designs: &'static str,
    pub machine_files: &'static str,
    pub embroidery_files: &'static str,
    pub drawings: &'static str,

    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub fit_hoop: &'static str,
    pub zoom: &'static str,
    pub zoom_sizes: &'static str,
    pub threads: &'static str,

    pub places: &'static str,
    pub home: &'static str,
    pub desktop: &'static str,
    pub documents: &'static str,
    pub downloads: &'static str,
    pub computer: &'static str,
    pub up: &'static str,
    pub close: &'static str,
    pub cancel: &'static str,
    pub ok: &'static str,
    pub no_files_here: &'static str,
    pub no_files_hint: &'static str,
    pub folder_unread: &'static str,
    pub unreadable: &'static str,
    pub choose_a_file: &'static str,

    pub couldnt_open: &'static str,
    pub couldnt_save: &'static str,
    pub opened_with_notes: &'static str,
    pub not_an_embroidery_file: &'static str,

    stitch: (&'static str, &'static str),
    thread: (&'static str, &'static str),
    file_found: (&'static str, &'static str),
    /// What sets a number's thousands apart.
    thousands: char,
}

const ENGLISH: Words = Words {
    file: "File",
    new: "New",
    open: "Open",
    open_recent: "Open Recent",
    gallery: "Gallery",
    save: "Save",
    save_as: "Save as",
    nothing_opened_lately: "Nothing opened lately",
    about: "About Broidy",
    hide: "Hide Broidy",
    hide_others: "Hide Others",
    show_all: "Show All",
    quit: "Quit Broidy",

    untitled: "Untitled",
    designs: "Broidy designs",
    machine_files: "Machine files",
    embroidery_files: "Embroidery files",
    drawings: "Drawings",

    zoom_in: "Zoom in",
    zoom_out: "Zoom out",
    fit_hoop: "Fit the hoop",
    zoom: "Zoom",
    zoom_sizes: "Zoom sizes",
    threads: "Threads",

    places: "PLACES",
    home: "Home",
    desktop: "Desktop",
    documents: "Documents",
    downloads: "Downloads",
    computer: "Computer",
    up: "Up a folder",
    close: "Close",
    cancel: "Cancel",
    ok: "OK",
    no_files_here: "No embroidery files here",
    no_files_hint: "Choose another folder on the left.",
    folder_unread: "This folder couldn't be read.",
    unreadable: "Couldn't be read",
    choose_a_file: "Click a design to choose it",

    couldnt_open: "Couldn't open",
    couldnt_save: "Couldn't save",
    opened_with_notes: "Opened, with something left out",
    not_an_embroidery_file: "it isn't a design or a machine file Broidy reads",

    stitch: ("stitch", "stitches"),
    thread: ("thread", "threads"),
    file_found: ("design", "designs"),
    thousands: ',',
};

const PORTUGUESE: Words = Words {
    file: "Arquivo",
    new: "Novo",
    open: "Abrir",
    open_recent: "Abrir recente",
    gallery: "Galeria",
    save: "Salvar",
    save_as: "Salvar como",
    nothing_opened_lately: "Nada aberto ultimamente",
    about: "Sobre o Broidy",
    hide: "Ocultar Broidy",
    hide_others: "Ocultar outros",
    show_all: "Mostrar tudo",
    quit: "Encerrar Broidy",

    untitled: "Sem título",
    designs: "Bordados do Broidy",
    machine_files: "Arquivos de máquina",
    embroidery_files: "Arquivos de bordado",
    drawings: "Desenhos",

    zoom_in: "Aumentar",
    zoom_out: "Diminuir",
    fit_hoop: "Ajustar ao bastidor",
    zoom: "Zoom",
    zoom_sizes: "Tamanhos de zoom",
    threads: "Linhas",

    places: "LOCAIS",
    home: "Início",
    desktop: "Área de Trabalho",
    documents: "Documentos",
    downloads: "Downloads",
    computer: "Computador",
    up: "Subir uma pasta",
    close: "Fechar",
    cancel: "Cancelar",
    ok: "OK",
    no_files_here: "Nenhum arquivo de bordado aqui",
    no_files_hint: "Escolha outra pasta à esquerda.",
    folder_unread: "Não foi possível ler esta pasta.",
    unreadable: "Não foi possível ler",
    choose_a_file: "Clique em um bordado para escolher",

    couldnt_open: "Não foi possível abrir",
    couldnt_save: "Não foi possível salvar",
    opened_with_notes: "Aberto, com algo deixado de fora",
    not_an_embroidery_file: "não é um bordado nem um arquivo de máquina que o Broidy leia",

    stitch: ("ponto", "pontos"),
    thread: ("linha", "linhas"),
    file_found: ("bordado", "bordados"),
    thousands: '.',
};

/// The words of the language the app is speaking.
pub fn words() -> &'static Words {
    match Language::spoken() {
        Language::English => &ENGLISH,
        Language::Portuguese => &PORTUGUESE,
    }
}

impl Words {
    /// A whole number with its thousands set apart: 12,480.
    pub fn number(&self, n: usize) -> String {
        let digits = n.to_string();
        let mut out = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(self.thousands);
            }
            out.push(digit);
        }
        out
    }

    fn counted(&self, n: usize, (one, many): (&str, &str)) -> String {
        format!("{} {}", self.number(n), if n == 1 { one } else { many })
    }

    /// "12,480 stitches".
    pub fn stitches(&self, n: usize) -> String {
        self.counted(n, self.stitch)
    }

    /// "5 threads".
    pub fn thread_count(&self, n: usize) -> String {
        self.counted(n, self.thread)
    }

    /// "8 designs", of the files found in a folder.
    pub fn files_found(&self, n: usize) -> String {
        self.counted(n, self.file_found)
    }

    /// A size on the cloth: "100 × 100 mm".
    pub fn size(&self, width: f64, height: f64) -> String {
        format!("{} × {} mm", self.length(width), self.length(height))
    }

    /// A length in millimetres, to the tenth where it has one.
    fn length(&self, mm: f64) -> String {
        let tenths = (mm * 10.0).round() / 10.0;
        let text = if tenths.fract() == 0.0 {
            format!("{tenths:.0}")
        } else {
            format!("{tenths:.1}")
        };
        match self.thousands {
            '.' => text.replace('.', ","),
            _ => text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_their_thousands_set_apart() {
        assert_eq!(ENGLISH.number(7), "7");
        assert_eq!(ENGLISH.number(480), "480");
        assert_eq!(ENGLISH.number(12_480), "12,480");
        assert_eq!(PORTUGUESE.number(1_234_567), "1.234.567");
    }

    #[test]
    fn one_of_a_thing_is_said_as_one() {
        assert_eq!(ENGLISH.stitches(1), "1 stitch");
        assert_eq!(ENGLISH.stitches(2_000), "2,000 stitches");
        assert_eq!(PORTUGUESE.thread_count(1), "1 linha");
    }

    #[test]
    fn a_size_drops_a_tenth_it_doesnt_have() {
        assert_eq!(ENGLISH.size(100.0, 62.46), "100 × 62.5 mm");
        assert_eq!(PORTUGUESE.size(100.0, 62.46), "100 × 62,5 mm");
    }
}
