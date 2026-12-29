//! What the app says of printing a design's placement template and its
//! production worksheet, in each of its languages. (The sheets' own
//! words are the engine's, and in English.)

/// The words of the Print Template window, of the Print Worksheet
/// window, and of their place in the File menu, its Print. (Rectangle,
/// Margin, Cancel and the kind of file are the app's own words, said the
/// same everywhere.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemplateWords {
    /// The window's name.
    pub title: &'static str,
    /// Print, as it's done: the File menu's submenu, and the button of
    /// the Print Worksheet window that prints at once.
    pub print_it: &'static str,
    /// The submenu's items, with their dots: the worksheet, and the
    /// template.
    pub worksheet_item: &'static str,
    pub template_item: &'static str,
    /// The Print Worksheet window, where the system's printing asks
    /// nothing itself (Windows and Linux): its name; what's on the
    /// worksheet; how many pages, beside the paper; and what Print does
    /// with it there, on Linux and on Windows.
    pub worksheet_title: &'static str,
    pub worksheet_has: &'static str,
    pub pages: &'static str,
    pub straight_to_printer: &'static str,
    pub to_pdf_program: &'static str,
    /// Over why the worksheet wasn't printed.
    pub worksheet_couldnt_print: &'static str,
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
    /// Under that, what would fit: a narrower margin (`{mm}`, in mm), the
    /// other paper (`{paper}`, A4 or Letter, said as it is everywhere),
    /// the other paper with a narrower margin; or neither paper at any.
    pub fits_margin: &'static str,
    pub fits_paper: &'static str,
    pub fits_paper_margin: &'static str,
    pub fits_neither: &'static str,
    /// The button that sets it: `{what}` is the margin ("11 mm"), the
    /// paper ("Letter") or both ("Letter, 1 mm").
    pub use_instead: &'static str,
    /// Larger than either paper at any margin: how many pages of the
    /// paper it takes (`{n}`, 2 or more; `{paper}`), and the button that
    /// has it printed on them.
    pub fits_pages: &'static str,
    pub use_pages: &'static str,
    /// Under the choices, where it's on several pages: how many, and how
    /// many across (`{across}`) and down (`{down}`); that they're on
    /// their side, for fewer of them; that pages with nothing of the
    /// design on them are left out; and how they're put together.
    pub on_pages: &'static str,
    pub pages_turned: &'static str,
    pub pages_left_out: &'static str,
    pub pages_join: &'static str,
    /// Over why the file wasn't written.
    pub couldnt_save: &'static str,
    /// Over why it wasn't printed.
    pub couldnt_print: &'static str,
}

pub const ENGLISH: TemplateWords = TemplateWords {
    title: "Print Template",
    print_it: "Print",
    worksheet_item: "Worksheet",
    template_item: "Template",
    worksheet_title: "Print Worksheet",
    worksheet_has: "The design's size, hoop, stitches, threads and time, a picture of its stitches, and a row for each thread in the order they go on.",
    pages: "Pages",
    straight_to_printer: "Print sends it straight to the printer set as the default, with nothing more asked.",
    to_pdf_program: "Print hands it to the program that prints PDF files on this computer.",
    worksheet_couldnt_print: "The worksheet couldn't be printed",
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
    fits_margin: "It fits with a margin of {mm} mm.",
    fits_paper: "It fits on {paper}.",
    fits_paper_margin: "It fits on {paper} with a margin of {mm} mm.",
    fits_neither: "It's larger than A4 and Letter at any margin.",
    use_instead: "Use {what}",
    fits_pages: "It takes {n} pages of {paper}.",
    use_pages: "Use {n} pages",
    on_pages: "It takes {n} pages of {paper}, {across} across and {down} down.",
    pages_turned: "The pages are on their side, for fewer of them.",
    pages_left_out: "Pages with nothing of the design on them are left out.",
    pages_join: "Cut each page along its solid lines and tape it on the dotted lines with its name.",
    couldnt_save: "The template couldn't be saved",
    couldnt_print: "The template couldn't be printed",
};

pub const PORTUGUESE: TemplateWords = TemplateWords {
    title: "Imprimir gabarito",
    print_it: "Imprimir",
    worksheet_item: "Ficha de produção",
    template_item: "Gabarito",
    worksheet_title: "Imprimir ficha de produção",
    worksheet_has: "O tamanho do design, o bastidor, os pontos, as linhas e o tempo, uma imagem dos pontos e uma fileira para cada linha, na ordem em que entram.",
    pages: "Páginas",
    straight_to_printer: "Imprimir a envia direto para a impressora padrão, sem perguntar mais nada.",
    to_pdf_program: "Imprimir a entrega ao programa que imprime arquivos PDF neste computador.",
    worksheet_couldnt_print: "Não foi possível imprimir a ficha de produção",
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
    fits_margin: "Cabe com uma margem de {mm} mm.",
    fits_paper: "Cabe no papel {paper}.",
    fits_paper_margin: "Cabe no papel {paper} com uma margem de {mm} mm.",
    fits_neither: "É maior que A4 e Letter com qualquer margem.",
    use_instead: "Usar {what}",
    fits_pages: "Cabe em {n} páginas {paper}.",
    use_pages: "Usar {n} páginas",
    on_pages: "Ocupa {n} páginas {paper}, {across} na horizontal e {down} na vertical.",
    pages_turned: "As páginas ficam deitadas, para serem menos.",
    pages_left_out: "Páginas sem nada do design ficam de fora.",
    pages_join: "Recorte cada página nas linhas contínuas e prenda-a com fita sobre as linhas pontilhadas com o nome dela.",
    couldnt_save: "Não foi possível salvar o gabarito",
    couldnt_print: "Não foi possível imprimir o gabarito",
};

pub const GERMAN: TemplateWords = TemplateWords {
    title: "Schablone drucken",
    print_it: "Drucken",
    worksheet_item: "Produktionsblatt",
    template_item: "Schablone",
    worksheet_title: "Produktionsblatt drucken",
    worksheet_has: "Größe, Stickrahmen, Stiche, Garne und Dauer des Stickmusters, ein Bild der Stiche und eine Zeile für jedes Garn in der Reihenfolge, in der es drankommt.",
    pages: "Seiten",
    straight_to_printer: "„Drucken“ schickt es sofort an den Standarddrucker, ohne weitere Rückfrage.",
    to_pdf_program: "„Drucken“ übergibt es dem Programm, das auf diesem Computer PDF-Dateien druckt.",
    worksheet_couldnt_print: "Das Produktionsblatt konnte nicht gedruckt werden",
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
    fits_margin: "Mit einem Rand von {mm} mm passt es.",
    fits_paper: "Auf {paper} passt es.",
    fits_paper_margin: "Auf {paper} passt es mit einem Rand von {mm} mm.",
    fits_neither: "Es ist bei jedem Rand größer als A4 und Letter.",
    use_instead: "{what} verwenden",
    fits_pages: "Auf {n} Seiten {paper} passt es.",
    use_pages: "{n} Seiten verwenden",
    on_pages: "Es braucht {n} Seiten {paper}, {across} nebeneinander und {down} untereinander.",
    pages_turned: "Die Seiten liegen quer, damit es weniger sind.",
    pages_left_out: "Seiten ohne etwas vom Stickmuster werden weggelassen.",
    pages_join: "Jede Seite an den durchgezogenen Linien zuschneiden und auf die gepunkteten Linien mit ihrem Namen kleben.",
    couldnt_save: "Die Schablone konnte nicht gespeichert werden",
    couldnt_print: "Die Schablone konnte nicht gedruckt werden",
};

pub const SPANISH: TemplateWords = TemplateWords {
    title: "Imprimir plantilla",
    print_it: "Imprimir",
    worksheet_item: "Hoja de producción",
    template_item: "Plantilla",
    worksheet_title: "Imprimir hoja de producción",
    worksheet_has: "El tamaño del diseño, el bastidor, las puntadas, los hilos y el tiempo, una imagen de las puntadas y una fila por cada hilo, en el orden en que se ponen.",
    pages: "Páginas",
    straight_to_printer: "Imprimir la envía directamente a la impresora predeterminada, sin preguntar nada más.",
    to_pdf_program: "Imprimir la entrega al programa que imprime archivos PDF en este ordenador.",
    worksheet_couldnt_print: "No se pudo imprimir la hoja de producción",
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
    fits_margin: "Cabe con un margen de {mm} mm.",
    fits_paper: "Cabe en papel {paper}.",
    fits_paper_margin: "Cabe en papel {paper} con un margen de {mm} mm.",
    fits_neither: "Es más grande que A4 y Letter con cualquier margen.",
    use_instead: "Usar {what}",
    fits_pages: "Cabe en {n} páginas {paper}.",
    use_pages: "Usar {n} páginas",
    on_pages: "Ocupa {n} páginas {paper}, {across} a lo ancho y {down} a lo alto.",
    pages_turned: "Las páginas van apaisadas, para que sean menos.",
    pages_left_out: "Las páginas sin nada del diseño se omiten.",
    pages_join: "Recorta cada página por sus líneas continuas y pégala con cinta sobre las líneas de puntos con su nombre.",
    couldnt_save: "No se pudo guardar la plantilla",
    couldnt_print: "No se pudo imprimir la plantilla",
};

pub const FRENCH: TemplateWords = TemplateWords {
    title: "Imprimer le gabarit",
    print_it: "Imprimer",
    worksheet_item: "Fiche de production",
    template_item: "Gabarit",
    worksheet_title: "Imprimer la fiche de production",
    worksheet_has: "La taille du dessin, le cadre, les points, les fils et la durée, une image des points et une ligne par fil, dans l'ordre où ils sont mis.",
    pages: "Pages",
    straight_to_printer: "Imprimer l'envoie directement à l'imprimante par défaut, sans rien demander de plus.",
    to_pdf_program: "Imprimer la confie au programme qui imprime les fichiers PDF sur cet ordinateur.",
    worksheet_couldnt_print: "Impossible d'imprimer la fiche de production",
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
    fits_margin: "Il tient avec une marge de {mm} mm.",
    fits_paper: "Il tient sur le format {paper}.",
    fits_paper_margin: "Il tient sur le format {paper} avec une marge de {mm} mm.",
    fits_neither: "Il est plus grand que l'A4 et le Letter, quelle que soit la marge.",
    use_instead: "Utiliser {what}",
    fits_pages: "Il tient sur {n} pages {paper}.",
    use_pages: "Utiliser {n} pages",
    on_pages: "Il prend {n} pages {paper}, {across} en largeur et {down} en hauteur.",
    pages_turned: "Les pages sont en paysage, pour qu'il en faille moins.",
    pages_left_out: "Les pages sans rien du dessin sont laissées de côté.",
    pages_join: "Découpez chaque page le long de ses traits pleins et scotchez-la sur les pointillés portant son nom.",
    couldnt_save: "Impossible d'enregistrer le gabarit",
    couldnt_print: "Impossible d'imprimer le gabarit",
};

pub const ITALIAN: TemplateWords = TemplateWords {
    title: "Stampa dima",
    print_it: "Stampa",
    worksheet_item: "Scheda di produzione",
    template_item: "Dima",
    worksheet_title: "Stampa scheda di produzione",
    worksheet_has: "Le dimensioni del disegno, il telaio, i punti, i fili e il tempo, un'immagine dei punti e una riga per ogni filo, nell'ordine in cui si montano.",
    pages: "Pagine",
    straight_to_printer: "Stampa la invia subito alla stampante predefinita, senza chiedere altro.",
    to_pdf_program: "Stampa la affida al programma che stampa i file PDF su questo computer.",
    worksheet_couldnt_print: "Impossibile stampare la scheda di produzione",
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
    fits_margin: "Ci sta con un margine di {mm} mm.",
    fits_paper: "Ci sta su carta {paper}.",
    fits_paper_margin: "Ci sta su carta {paper} con un margine di {mm} mm.",
    fits_neither: "È più grande di A4 e Letter con qualsiasi margine.",
    use_instead: "Usa {what}",
    fits_pages: "Ci sta su {n} pagine {paper}.",
    use_pages: "Usa {n} pagine",
    on_pages: "Occupa {n} pagine {paper}, {across} in larghezza e {down} in altezza.",
    pages_turned: "Le pagine sono in orizzontale, perché ne servano meno.",
    pages_left_out: "Le pagine senza nulla del disegno vengono tralasciate.",
    pages_join: "Ritaglia ogni pagina lungo le linee continue e fissala con il nastro sulle linee punteggiate con il suo nome.",
    couldnt_save: "Impossibile salvare la dima",
    couldnt_print: "Impossibile stampare la dima",
};

pub const DUTCH: TemplateWords = TemplateWords {
    title: "Sjabloon afdrukken",
    print_it: "Afdrukken",
    worksheet_item: "Productieblad",
    template_item: "Sjabloon",
    worksheet_title: "Productieblad afdrukken",
    worksheet_has: "De grootte van het ontwerp, de borduurraam, de steken, de garens en de tijd, een afbeelding van de steken en een regel voor elk garen, in de volgorde waarin ze erop gaan.",
    pages: "Pagina's",
    straight_to_printer: "Afdrukken stuurt het meteen naar de standaardprinter, zonder verder iets te vragen.",
    to_pdf_program: "Afdrukken geeft het aan het programma dat op deze computer pdf-bestanden afdrukt.",
    worksheet_couldnt_print: "Het productieblad kon niet worden afgedrukt",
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
    fits_margin: "Het past met een marge van {mm} mm.",
    fits_paper: "Het past op {paper}.",
    fits_paper_margin: "Het past op {paper} met een marge van {mm} mm.",
    fits_neither: "Het is bij elke marge groter dan A4 en Letter.",
    use_instead: "{what} gebruiken",
    fits_pages: "Het past op {n} pagina's {paper}.",
    use_pages: "{n} pagina's gebruiken",
    on_pages: "Het neemt {n} pagina's {paper}, {across} naast elkaar en {down} onder elkaar.",
    pages_turned: "De pagina's liggen op hun kant, zodat het er minder zijn.",
    pages_left_out: "Pagina's zonder iets van het ontwerp worden weggelaten.",
    pages_join: "Knip elke pagina langs de doorgetrokken lijnen en plak hem op de stippellijnen met zijn naam.",
    couldnt_save: "Het sjabloon kon niet worden opgeslagen",
    couldnt_print: "Het sjabloon kon niet worden afgedrukt",
};

pub const POLISH: TemplateWords = TemplateWords {
    title: "Drukuj szablon",
    print_it: "Drukuj",
    worksheet_item: "Karta produkcyjna",
    template_item: "Szablon",
    worksheet_title: "Drukuj kartę produkcyjną",
    worksheet_has: "Rozmiar projektu, tamborek, ściegi, nici i czas, obraz ściegów oraz wiersz dla każdej nici, w kolejności, w jakiej są zakładane.",
    pages: "Strony",
    straight_to_printer: "Drukuj wysyła ją od razu do drukarki domyślnej, bez dalszych pytań.",
    to_pdf_program: "Drukuj przekazuje ją programowi, który drukuje pliki PDF na tym komputerze.",
    worksheet_couldnt_print: "Nie udało się wydrukować karty produkcyjnej",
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
    fits_margin: "Zmieści się z marginesem {mm} mm.",
    fits_paper: "Zmieści się na papierze {paper}.",
    fits_paper_margin: "Zmieści się na papierze {paper} z marginesem {mm} mm.",
    fits_neither: "Przy każdym marginesie jest większy niż A4 i Letter.",
    use_instead: "Użyj {what}",
    fits_pages: "Zmieści się na {n} stronach {paper}.",
    use_pages: "Drukuj na {n} stronach",
    on_pages: "Drukuje się na {n} stronach {paper}: {across} w poziomie i {down} w pionie.",
    pages_turned: "Strony leżą poziomo, żeby było ich mniej.",
    pages_left_out: "Strony bez żadnej części projektu są pomijane.",
    pages_join: "Przytnij każdą stronę wzdłuż ciągłych linii i przyklej ją taśmą na kropkowanych liniach z jej nazwą.",
    couldnt_save: "Nie udało się zapisać szablonu",
    couldnt_print: "Nie udało się wydrukować szablonu",
};

pub const TURKISH: TemplateWords = TemplateWords {
    title: "Şablon Yazdır",
    print_it: "Yazdır",
    worksheet_item: "Üretim föyü",
    template_item: "Şablon",
    worksheet_title: "Üretim Föyü Yazdır",
    worksheet_has: "Tasarımın boyutu, kasnağı, dikişleri, iplikleri ve süresi, dikişlerin bir resmi ve takıldıkları sırayla her iplik için bir satır.",
    pages: "Sayfa",
    straight_to_printer: "Yazdır, onu başka bir şey sormadan doğrudan varsayılan yazıcıya gönderir.",
    to_pdf_program: "Yazdır, onu bu bilgisayarda PDF dosyalarını yazdıran programa verir.",
    worksheet_couldnt_print: "Üretim föyü yazdırılamadı",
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
    fits_margin: "{mm} mm kenar payıyla sığıyor.",
    fits_paper: "{paper} kâğıda sığıyor.",
    fits_paper_margin: "{paper} kâğıda {mm} mm kenar payıyla sığıyor.",
    fits_neither: "Hangi kenar payıyla olursa olsun A4 ve Letter'dan büyük.",
    use_instead: "{what} kullan",
    fits_pages: "{n} sayfa {paper} kâğıda sığıyor.",
    use_pages: "{n} sayfa kullan",
    on_pages: "{n} sayfa {paper} kâğıt tutuyor: yan yana {across}, alt alta {down}.",
    pages_turned: "Daha az sayfa olsun diye sayfalar yatay duruyor.",
    pages_left_out: "Tasarımdan hiçbir şey olmayan sayfalar atlanıyor.",
    pages_join: "Her sayfayı düz çizgileri boyunca kesin ve adının yazdığı noktalı çizgilerin üzerine bantlayın.",
    couldnt_save: "Şablon kaydedilemedi",
    couldnt_print: "Şablon yazdırılamadı",
};

pub const RUSSIAN: TemplateWords = TemplateWords {
    title: "Печать шаблона",
    print_it: "Печать",
    worksheet_item: "Паспорт дизайна",
    template_item: "Шаблон",
    worksheet_title: "Печать паспорта дизайна",
    worksheet_has: "Размер дизайна, пяльцы, стежки, нити и время, изображение его стежков и строка для каждой нити в порядке их смены.",
    pages: "Страницы",
    straight_to_printer: "«Печать» отправляет его сразу на принтер по умолчанию, без дополнительных вопросов.",
    to_pdf_program: "«Печать» передает его программе, которая печатает файлы PDF на этом компьютере.",
    worksheet_couldnt_print: "Не удалось напечатать паспорт дизайна",
    shape: "Форма",
    contour: "Контур",
    paper: "Бумага",
    print: "Печать",
    in_color: "Цветная",
    black_white: "Черно-белая",
    save_pdf: "Сохранить PDF…",
    print_now: "Печать…",
    actual_size: "Печатайте в реальном размере (100%) и проверьте линейки на листе настоящей линейкой.",
    on_its_side: "Страница повернута набок, чтобы дизайн поместился.",
    one_ruler: "Места хватает только для одной линейки.",
    too_big: "Дизайн в своем размере не помещается на этой бумаге.",
    fits_margin: "Поместится с полем {mm} mm.",
    fits_paper: "Поместится на {paper}.",
    fits_paper_margin: "Поместится на {paper} с полем {mm} mm.",
    fits_neither: "Он больше A4 и Letter при любом поле.",
    use_instead: "Выбрать: {what}",
    fits_pages: "Нужно страниц {paper}: {n}.",
    use_pages: "Страниц: {n}",
    on_pages: "Нужно страниц {paper}: {n}, {across} по горизонтали и {down} по вертикали.",
    pages_turned: "Страницы повернуты набок, чтобы их было меньше.",
    pages_left_out: "Страницы, на которые не попадает дизайн, пропущены.",
    pages_join: "Обрежьте каждую страницу по сплошным линиям и приклейте скотчем по пунктирным линиям с ее названием.",
    couldnt_save: "Не удалось сохранить шаблон",
    couldnt_print: "Не удалось напечатать шаблон",
};

pub const JAPANESE: TemplateWords = TemplateWords {
    title: "テンプレートを印刷",
    print_it: "印刷",
    worksheet_item: "作業指示書",
    template_item: "テンプレート",
    worksheet_title: "作業指示書を印刷",
    worksheet_has: "デザインのサイズ、刺しゅう枠、針数、糸、時間、ステッチの画像と、使う順に並んだ糸ごとの行が入ります。",
    pages: "ページ数",
    straight_to_printer: "「印刷」を押すと、確認なしで既定のプリンターにそのまま送られます。",
    to_pdf_program: "「印刷」を押すと、このコンピューターでPDFファイルを印刷するプログラムに渡されます。",
    worksheet_couldnt_print: "作業指示書を印刷できませんでした",
    shape: "形",
    contour: "輪郭",
    paper: "用紙",
    print: "印刷",
    in_color: "カラー",
    black_white: "白黒",
    save_pdf: "PDFを保存…",
    print_now: "印刷…",
    actual_size: "実寸（100%）で印刷し、定規を実物の定規と照らし合わせてください。",
    on_its_side: "デザインが収まるよう、用紙は横向きです。",
    one_ruler: "定規は1本分しか入りません。",
    too_big: "実寸のデザインはこの用紙に収まりません。",
    fits_margin: "余白を{mm} mmにすると収まります。",
    fits_paper: "{paper}なら収まります。",
    fits_paper_margin: "{paper}で余白を{mm} mmにすると収まります。",
    fits_neither: "余白をどう変えても、A4とLetterには収まりません。",
    use_instead: "{what}を使う",
    fits_pages: "{paper}で{n}ページになります。",
    use_pages: "{n}ページを使う",
    on_pages: "{paper}で{n}ページ（横{across}×縦{down}）になります。",
    pages_turned: "ページ数を減らすため、用紙は横向きです。",
    pages_left_out: "デザインがかからないページは省かれます。",
    pages_join: "各ページを実線に沿って切り、点線に合わせて名前どおりにテープで貼り合わせます。",
    couldnt_save: "テンプレートを保存できませんでした",
    couldnt_print: "テンプレートを印刷できませんでした",
};

pub const CHINESE: TemplateWords = TemplateWords {
    title: "打印模板",
    print_it: "打印",
    worksheet_item: "工单",
    template_item: "模板",
    worksheet_title: "打印工单",
    worksheet_has: "设计的尺寸、绣框、针数、绣线和时间，一张针迹图，以及按上机顺序为每种绣线列出的一行。",
    pages: "页数",
    straight_to_printer: "“打印”会将它直接发送到默认打印机，不再询问其他内容。",
    to_pdf_program: "“打印”会将它交给这台电脑上打印 PDF 文件的程序。",
    worksheet_couldnt_print: "无法打印工单",
    shape: "形状",
    contour: "轮廓",
    paper: "纸张",
    print: "打印",
    in_color: "彩色",
    black_white: "黑白",
    save_pdf: "保存为 PDF…",
    print_now: "打印…",
    actual_size: "请按实际大小（100%）打印，并用真实的尺子核对其标尺。",
    on_its_side: "页面已横放，以容纳设计。",
    one_ruler: "只放得下一把标尺。",
    too_big: "设计按原尺寸放不进这种纸张。",
    fits_margin: "边距设为 {mm} mm 时可以放下。",
    fits_paper: "{paper} 纸可以放下。",
    fits_paper_margin: "{paper} 纸在边距为 {mm} mm 时可以放下。",
    fits_neither: "无论边距多少，它都比 A4 和 Letter 大。",
    use_instead: "使用 {what}",
    fits_pages: "需要 {n} 页 {paper} 纸。",
    use_pages: "使用 {n} 页",
    on_pages: "需要 {n} 页 {paper} 纸，横向 {across} 页，纵向 {down} 页。",
    pages_turned: "页面已横放，以减少页数。",
    pages_left_out: "没有设计内容的页面已略去。",
    pages_join: "沿实线裁开每一页，再把它粘到标有其名称的虚线上。",
    couldnt_save: "无法保存模板",
    couldnt_print: "无法打印模板",
};

pub const KOREAN: TemplateWords = TemplateWords {
    title: "템플릿 인쇄",
    print_it: "인쇄",
    worksheet_item: "작업 지시서",
    template_item: "템플릿",
    worksheet_title: "작업 지시서 인쇄",
    worksheet_has: "디자인의 크기, 자수틀, 땀 수, 실, 시간, 스티치 그림, 그리고 사용하는 순서대로 실마다 한 줄씩 들어 있습니다.",
    pages: "페이지",
    straight_to_printer: "인쇄를 누르면 더 묻지 않고 기본 프린터로 바로 보냅니다.",
    to_pdf_program: "인쇄를 누르면 이 컴퓨터에서 PDF 파일을 인쇄하는 프로그램으로 넘깁니다.",
    worksheet_couldnt_print: "작업 지시서를 인쇄할 수 없습니다",
    shape: "모양",
    contour: "윤곽선",
    paper: "용지",
    print: "인쇄",
    in_color: "컬러",
    black_white: "흑백",
    save_pdf: "PDF 저장…",
    print_now: "인쇄…",
    actual_size: "실제 크기(100%)로 인쇄하고 실제 자로 눈금자를 확인하세요.",
    on_its_side: "디자인이 들어가도록 페이지를 가로로 놓았습니다.",
    one_ruler: "눈금자 하나만 들어갈 자리가 있습니다.",
    too_big: "디자인이 실제 크기로는 이 용지에 들어가지 않습니다.",
    fits_margin: "여백을 {mm} mm로 하면 들어갑니다.",
    fits_paper: "{paper} 용지에는 들어갑니다.",
    fits_paper_margin: "{paper} 용지에 여백을 {mm} mm로 하면 들어갑니다.",
    fits_neither: "여백을 어떻게 해도 A4와 Letter보다 큽니다.",
    use_instead: "{what} 사용",
    fits_pages: "{paper} 용지 {n}장이 필요합니다.",
    use_pages: "{n}장 사용",
    on_pages: "{paper} 용지 {n}장이 필요합니다(가로 {across}장, 세로 {down}장).",
    pages_turned: "장수를 줄이려고 페이지를 가로로 놓았습니다.",
    pages_left_out: "디자인이 전혀 없는 페이지는 뺐습니다.",
    pages_join: "각 페이지를 실선을 따라 자르고, 이름이 적힌 점선에 맞춰 테이프로 붙이세요.",
    couldnt_save: "템플릿을 저장할 수 없습니다",
    couldnt_print: "템플릿을 인쇄할 수 없습니다",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_says_all_of_it_in_its_own_words() {
        let all = [
            ENGLISH, PORTUGUESE, GERMAN, SPANISH, FRENCH, ITALIAN, DUTCH, POLISH, TURKISH, RUSSIAN, JAPANESE, CHINESE,
            KOREAN,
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
                said.fits_margin,
                said.fits_paper,
                said.fits_paper_margin,
                said.fits_neither,
                said.use_instead,
                said.couldnt_save,
                said.print_it,
                said.worksheet_item,
                said.template_item,
                said.worksheet_title,
                said.worksheet_has,
                said.pages,
                said.straight_to_printer,
                said.to_pdf_program,
                said.worksheet_couldnt_print,
            ];
            assert!(each.iter().all(|words| !words.trim().is_empty()));
            // What opens the system's dialog ends in dots, and what's
            // said under the choices is a sentence; and so is what's said
            // of the worksheet, and of where it goes. (The menu's items
            // get their dots where they're shown.)
            assert!(said.save_pdf.ends_with('…'));
            assert!(said.actual_size.ends_with(['.', '。']) && said.too_big.ends_with(['.', '。']));
            for sentence in [said.worksheet_has, said.straight_to_printer, said.to_pdf_program] {
                assert!(sentence.ends_with(['.', '。']), "{sentence}");
            }
            assert!(!said.worksheet_item.ends_with('…') && !said.template_item.ends_with('…'));
            // What would fit is a sentence with the margin and the paper
            // in it where it has them; its button says what it sets.
            let fits = [
                said.fits_margin,
                said.fits_paper,
                said.fits_paper_margin,
                said.fits_neither,
            ];
            assert!(fits.iter().all(|words| words.ends_with(['.', '。'])));
            assert!(said.fits_margin.contains("{mm} mm") && !said.fits_margin.contains("{paper}"));
            assert!(said.fits_paper.contains("{paper}") && !said.fits_paper.contains("{mm}"));
            assert!(said.fits_paper_margin.contains("{paper}") && said.fits_paper_margin.contains("{mm} mm"));
            assert!(said.fits_neither.contains("A4") && said.fits_neither.contains("Letter"));
            assert!(said.use_instead.contains("{what}") && !said.use_instead.ends_with(['.', '。']));
            // Several pages: how many of which paper, and how many across
            // and down, in sentences; the button that sets it says how
            // many, and isn't one.
            for sentence in [
                said.fits_pages,
                said.on_pages,
                said.pages_turned,
                said.pages_left_out,
                said.pages_join,
            ] {
                assert!(
                    sentence.ends_with(['.', '。']) && !sentence.trim().is_empty(),
                    "{sentence}"
                );
            }
            assert!(said.fits_pages.contains("{n}") && said.fits_pages.contains("{paper}"));
            for part in ["{n}", "{paper}", "{across}", "{down}"] {
                assert!(said.on_pages.contains(part), "{}: {part}", said.on_pages);
            }
            assert!(said.use_pages.contains("{n}") && !said.use_pages.ends_with(['.', '。']));
        }
        // No two languages have the same name for either window.
        for (i, one) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|other| other.title != one.title));
            assert!(
                (all[i + 1..].iter()).all(|other| other.worksheet_title != one.worksheet_title),
                "{}",
                one.worksheet_title
            );
        }
    }
}
