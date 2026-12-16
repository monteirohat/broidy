//! What the app says of a design's placement template, in each of its
//! languages. (The sheet's own words are the engine's, and in English,
//! as the worksheet's are.)

/// The words of the Print Template window and of its place in the File
/// menu. (Rectangle, Margin, Cancel and the kind of file are the app's
/// own words, said the same everywhere.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemplateWords {
    /// The window's name; with its dots, what the File menu says.
    pub title: &'static str,
    /// The line round the design: which, over its two choices, and the
    /// one that follows the design.
    pub shape: &'static str,
    pub contour: &'static str,
    pub paper: &'static str,
    /// What it's printed in, over its two choices.
    pub print: &'static str,
    pub in_color: &'static str,
    pub black_white: &'static str,
    pub save_pdf: &'static str,
    /// What sends the sheet to a printer, with no file saved.
    pub print_now: &'static str,
    /// Under the choices: how the sheet is to be printed; that the page
    /// is on its side; that it has one ruler for want of room; and that
    /// the design doesn't fit the paper at all.
    pub actual_size: &'static str,
    pub on_its_side: &'static str,
    pub one_ruler: &'static str,
    pub too_big: &'static str,
    /// Over why the file wasn't written.
    pub couldnt_save: &'static str,
    /// Over why it wasn't printed.
    pub couldnt_print: &'static str,
}

pub const ENGLISH: TemplateWords = TemplateWords {
    title: "Print Template",
    shape: "Shape",
    contour: "Contour",
    paper: "Paper",
    print: "Print",
    in_color: "Color",
    black_white: "Black & White",
    save_pdf: "Save PDF…",
    print_now: "Print…",
    actual_size: "Print it at actual size (100%) and check its rulers with a real one.",
    on_its_side: "The page is on its side, for the design to fit.",
    one_ruler: "There's room for one ruler alone.",
    too_big: "The design at its own size doesn't fit this paper.",
    couldnt_save: "The template couldn't be saved",
    couldnt_print: "The template couldn't be printed",
};

pub const PORTUGUESE: TemplateWords = TemplateWords {
    title: "Imprimir gabarito",
    shape: "Forma",
    contour: "Contorno",
    paper: "Papel",
    print: "Impressão",
    in_color: "Colorida",
    black_white: "Preto e branco",
    save_pdf: "Salvar PDF…",
    print_now: "Imprimir…",
    actual_size: "Imprima em tamanho real (100%) e confira as réguas com uma de verdade.",
    on_its_side: "A página fica deitada, para o design caber.",
    one_ruler: "Só há espaço para uma régua.",
    too_big: "O design em tamanho real não cabe neste papel.",
    couldnt_save: "Não foi possível salvar o gabarito",
    couldnt_print: "Não foi possível imprimir o gabarito",
};

pub const GERMAN: TemplateWords = TemplateWords {
    title: "Schablone drucken",
    shape: "Form",
    contour: "Kontur",
    paper: "Papier",
    print: "Druck",
    in_color: "Farbig",
    black_white: "Schwarzweiß",
    save_pdf: "PDF speichern…",
    print_now: "Drucken…",
    actual_size: "In Originalgröße (100 %) drucken und die Lineale mit einem echten nachmessen.",
    on_its_side: "Die Seite liegt quer, damit das Stickmuster passt.",
    one_ruler: "Es ist nur Platz für ein Lineal.",
    too_big: "Das Stickmuster passt in Originalgröße nicht auf dieses Papier.",
    couldnt_save: "Die Schablone konnte nicht gespeichert werden",
    couldnt_print: "Die Schablone konnte nicht gedruckt werden",
};

pub const SPANISH: TemplateWords = TemplateWords {
    title: "Imprimir plantilla",
    shape: "Forma",
    contour: "Contorno",
    paper: "Papel",
    print: "Impresión",
    in_color: "En color",
    black_white: "Blanco y negro",
    save_pdf: "Guardar PDF…",
    print_now: "Imprimir…",
    actual_size: "Imprímela a tamaño real (100 %) y comprueba las reglas con una de verdad.",
    on_its_side: "La página va apaisada, para que quepa el diseño.",
    one_ruler: "Solo hay sitio para una regla.",
    too_big: "El diseño a tamaño real no cabe en este papel.",
    couldnt_save: "No se pudo guardar la plantilla",
    couldnt_print: "No se pudo imprimir la plantilla",
};

pub const FRENCH: TemplateWords = TemplateWords {
    title: "Imprimer le gabarit",
    shape: "Forme",
    contour: "Contour",
    paper: "Papier",
    print: "Impression",
    in_color: "Couleur",
    black_white: "Noir et blanc",
    save_pdf: "Enregistrer le PDF…",
    print_now: "Imprimer…",
    actual_size: "Imprimez-le en taille réelle (100 %) et vérifiez ses règles avec une vraie.",
    on_its_side: "La page est en paysage, pour que le dessin tienne.",
    one_ruler: "Il n'y a de place que pour une règle.",
    too_big: "Le dessin en taille réelle ne tient pas sur ce papier.",
    couldnt_save: "Impossible d'enregistrer le gabarit",
    couldnt_print: "Impossible d'imprimer le gabarit",
};

pub const ITALIAN: TemplateWords = TemplateWords {
    title: "Stampa dima",
    shape: "Forma",
    contour: "Contorno",
    paper: "Carta",
    print: "Stampa",
    in_color: "A colori",
    black_white: "Bianco e nero",
    save_pdf: "Salva PDF…",
    print_now: "Stampa…",
    actual_size: "Stampala a grandezza reale (100%) e controlla i righelli con uno vero.",
    on_its_side: "La pagina è in orizzontale, perché il disegno ci stia.",
    one_ruler: "C'è posto per un solo righello.",
    too_big: "Il disegno a grandezza reale non sta su questa carta.",
    couldnt_save: "Impossibile salvare la dima",
    couldnt_print: "Impossibile stampare la dima",
};

pub const DUTCH: TemplateWords = TemplateWords {
    title: "Sjabloon afdrukken",
    shape: "Vorm",
    contour: "Contour",
    paper: "Papier",
    print: "Afdruk",
    in_color: "Kleur",
    black_white: "Zwart-wit",
    save_pdf: "PDF opslaan…",
    print_now: "Afdrukken…",
    actual_size: "Druk het af op ware grootte (100%) en leg een echte liniaal naast de linialen.",
    on_its_side: "De pagina ligt op haar kant, zodat het ontwerp past.",
    one_ruler: "Er is maar plaats voor één liniaal.",
    too_big: "Het ontwerp past op ware grootte niet op dit papier.",
    couldnt_save: "Het sjabloon kon niet worden opgeslagen",
    couldnt_print: "Het sjabloon kon niet worden afgedrukt",
};

pub const POLISH: TemplateWords = TemplateWords {
    title: "Drukuj szablon",
    shape: "Kształt",
    contour: "Kontur",
    paper: "Papier",
    print: "Wydruk",
    in_color: "Kolorowy",
    black_white: "Czarno-biały",
    save_pdf: "Zapisz PDF…",
    print_now: "Drukuj…",
    actual_size: "Wydrukuj w rzeczywistym rozmiarze (100%) i sprawdź linijki prawdziwą linijką.",
    on_its_side: "Strona leży poziomo, żeby projekt się zmieścił.",
    one_ruler: "Jest miejsce tylko na jedną linijkę.",
    too_big: "Projekt w rzeczywistym rozmiarze nie mieści się na tym papierze.",
    couldnt_save: "Nie udało się zapisać szablonu",
    couldnt_print: "Nie udało się wydrukować szablonu",
};

pub const TURKISH: TemplateWords = TemplateWords {
    title: "Şablon Yazdır",
    shape: "Şekil",
    contour: "Kontur",
    paper: "Kâğıt",
    print: "Baskı",
    in_color: "Renkli",
    black_white: "Siyah beyaz",
    save_pdf: "PDF Kaydet…",
    print_now: "Yazdır…",
    actual_size: "Gerçek boyutta (%100) yazdırın ve cetvellerini gerçek bir cetvelle karşılaştırın.",
    on_its_side: "Tasarım sığsın diye sayfa yatay duruyor.",
    one_ruler: "Yalnızca bir cetvele yer var.",
    too_big: "Tasarım gerçek boyutunda bu kâğıda sığmıyor.",
    couldnt_save: "Şablon kaydedilemedi",
    couldnt_print: "Şablon yazdırılamadı",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_says_all_of_it_in_its_own_words() {
        let all = [
            ENGLISH, PORTUGUESE, GERMAN, SPANISH, FRENCH, ITALIAN, DUTCH, POLISH, TURKISH,
        ];
        for said in all {
            let each = [
                said.title,
                said.shape,
                said.contour,
                said.paper,
                said.print,
                said.in_color,
                said.black_white,
                said.save_pdf,
                said.actual_size,
                said.on_its_side,
                said.one_ruler,
                said.too_big,
                said.couldnt_save,
            ];
            assert!(each.iter().all(|words| !words.trim().is_empty()));
            // What opens the system's dialog ends in dots, and what's
            // said under the choices is a sentence.
            assert!(said.save_pdf.ends_with('…'));
            assert!(said.actual_size.ends_with('.') && said.too_big.ends_with('.'));
        }
        // No two languages have the same name for it.
        for (i, one) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|other| other.title != one.title));
        }
    }
}
