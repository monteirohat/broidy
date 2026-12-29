//! What the app says of couching, in each of its languages: what the
//! kind is, in the Stitch panel, what its settings do, how a shape is
//! filled with yarn, and what's said of a shape with no room for any.
//! (Its name is with the other kinds', and words every panel has, a
//! spacing, a width or an angle, are the app's own.)

/// The words of couching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CouchingWords {
    /// What the kind is, said over its tile.
    pub about: &'static str,
    /// Under its settings: how it's sewn at the machine.
    pub hint: &'static str,
    /// What its spacing and its width set, said over each.
    pub spacing_hint: &'static str,
    pub width_hint: &'static str,
    /// Where a shape's yarn goes: round its outline, or over it; and
    /// what each is, said over it.
    pub shape: &'static str,
    pub shapes: [&'static str; 2],
    pub shape_hints: [&'static str; 2],
    /// How yarn is laid over a shape: round and round, or back and
    /// forth.
    pub rows: &'static str,
    pub row_kinds: [&'static str; 2],
    pub row_hints: [&'static str; 2],
    /// Where the yarn begins: round and round, at the outline or in
    /// the middle.
    pub start: &'static str,
    pub spiral_starts: [&'static str; 2],
    pub spiral_start_hints: [&'static str; 2],
    /// Back and forth, the corner it begins in: whichever suits, or
    /// one of the four (top left, top right, bottom left, bottom
    /// right).
    pub corners: [&'static str; 5],
    pub auto_hint: &'static str,
    pub corner_hint: &'static str,
    /// Where the yarn ends: at the far end of its rows, or back where
    /// it began.
    pub end: &'static str,
    pub ends: [&'static str; 2],
    /// The far end: of a spiral wound inward, of one wound outward,
    /// of rows back and forth.
    pub opposite_hints: [&'static str; 3],
    pub at_start_hint: &'static str,
    /// A part of a shape too small to hold yarn: in a few words, and
    /// all there is to say of it.
    pub no_room_title: &'static str,
    pub no_room: &'static str,
}

pub const ENGLISH: CouchingWords = CouchingWords {
    about: "Couching: a yarn laid along a line, or in rows over a shape, and held down by small triangles, sewn with a couching foot (Brother's “Y”). The machine stops before each line.",
    hint: "Sew with the couching foot and the yarn threaded through it, at 350 stitches a minute. The machine stops before each line.",
    spacing_hint: "The distance from one triangle that holds the yarn down to the next",
    width_hint: "How far the triangles reach across the yarn",
    shape: "Shape",
    shapes: ["Outline", "Fill"],
    shape_hints: [
        "One line of yarn round the shape's outline",
        "Rows of yarn laid over the whole shape",
    ],
    rows: "Rows",
    row_kinds: ["Spiral", "Zigzag"],
    row_hints: [
        "Round and round, following the outline",
        "Back and forth in straight rows",
    ],
    start: "Yarn Start",
    spiral_starts: ["Edge", "Center"],
    spiral_start_hints: ["From the outline, winding inward", "From the middle, winding outward"],
    corners: ["Auto", "Top Left", "Top Right", "Bottom Left", "Bottom Right"],
    auto_hint: "The corner that leaves the least yarn laid between the shape's parts",
    corner_hint: "The corner the first row begins in, as the rows are turned by the angle",
    end: "Yarn End",
    ends: ["Opposite", "At Start"],
    opposite_hints: [
        "In the middle, once it has wound inward",
        "On the outline, once it has wound outward",
        "On the far side of the shape from the first row",
    ],
    at_start_hint: "Beside where it began: some rows are laid on the way in and the rest on the way back",
    no_room_title: "No room for yarn",
    no_room: "A part of this shape is too small to hold a line of yarn, and nothing is sewn there. Couch it along its outline, or make it bigger.",
};

pub const PORTUGUESE: CouchingWords = CouchingWords {
    about: "Couching: um cordão assentado ao longo de uma linha, ou em fileiras sobre uma forma, e preso por pequenos triângulos, bordado com o calcador de couching (o “Y” da Brother). A máquina para antes de cada linha.",
    hint: "Borde com o calcador de couching e o cordão passado por ele, a 350 pontos por minuto. A máquina para antes de cada linha.",
    spacing_hint: "A distância entre um triângulo que prende o cordão e o seguinte",
    width_hint: "Até onde os triângulos alcançam de um lado ao outro do cordão",
    shape: "Forma",
    shapes: ["Contorno", "Preenchimento"],
    shape_hints: [
        "Uma linha de cordão em volta do contorno da forma",
        "Fileiras de cordão assentadas sobre a forma toda",
    ],
    rows: "Fileiras",
    row_kinds: ["Espiral", "Zigue-zague"],
    row_hints: [
        "Dando voltas, acompanhando o contorno",
        "Indo e voltando em fileiras retas",
    ],
    start: "Início do cordão",
    spiral_starts: ["Borda", "Centro"],
    spiral_start_hints: [
        "A partir do contorno, enrolando para dentro",
        "A partir do meio, enrolando para fora",
    ],
    corners: [
        "Automático",
        "Superior esquerdo",
        "Superior direito",
        "Inferior esquerdo",
        "Inferior direito",
    ],
    auto_hint: "O canto que deixa menos cordão assentado entre as partes da forma",
    corner_hint: "O canto em que a primeira fileira começa, com as fileiras giradas pelo ângulo",
    end: "Fim do cordão",
    ends: ["Oposto", "No início"],
    opposite_hints: [
        "No meio, depois de enrolar para dentro",
        "No contorno, depois de enrolar para fora",
        "No lado da forma oposto à primeira fileira",
    ],
    at_start_hint: "Ao lado de onde começou: algumas fileiras são assentadas na ida e as demais na volta",
    no_room_title: "Sem espaço para o cordão",
    no_room: "Uma parte desta forma é pequena demais para receber uma linha de cordão, e nada é bordado ali. Borde-a pelo contorno ou aumente-a.",
};

pub const GERMAN: CouchingWords = CouchingWords {
    about: "Couching: ein Garn, das entlang einer Linie oder in Reihen über eine Form gelegt und mit kleinen Dreiecken festgehalten wird, gestickt mit dem Couching-Fuß (Brothers „Y“). Die Maschine hält vor jeder Linie an.",
    hint: "Mit dem Couching-Fuß und durchgefädeltem Garn sticken, mit 350 Stichen pro Minute. Die Maschine hält vor jeder Linie an.",
    spacing_hint: "Der Abstand von einem Dreieck, das das Garn hält, zum nächsten",
    width_hint: "Wie weit die Dreiecke über das Garn reichen",
    shape: "Form",
    shapes: ["Umriss", "Füllung"],
    shape_hints: [
        "Eine Garnlinie rund um den Umriss der Form",
        "Garnreihen, über die ganze Form gelegt",
    ],
    rows: "Reihen",
    row_kinds: ["Spirale", "Zickzack"],
    row_hints: ["Rundherum, dem Umriss folgend", "Hin und her in geraden Reihen"],
    start: "Garnanfang",
    spiral_starts: ["Rand", "Mitte"],
    spiral_start_hints: [
        "Vom Umriss aus nach innen gewunden",
        "Von der Mitte aus nach außen gewunden",
    ],
    corners: [
        "Automatisch",
        "Oben links",
        "Oben rechts",
        "Unten links",
        "Unten rechts",
    ],
    auto_hint: "Die Ecke, bei der am wenigsten Garn zwischen den Teilen der Form liegt",
    corner_hint: "Die Ecke, in der die erste Reihe beginnt, wobei die Reihen um den Winkel gedreht sind",
    end: "Garnende",
    ends: ["Gegenüber", "Am Anfang"],
    opposite_hints: [
        "In der Mitte, nach dem Winden nach innen",
        "Am Umriss, nach dem Winden nach außen",
        "Auf der Seite der Form gegenüber der ersten Reihe",
    ],
    at_start_hint: "Neben dem Anfang: einige Reihen werden auf dem Hinweg gelegt, die übrigen auf dem Rückweg",
    no_room_title: "Kein Platz für Garn",
    no_room: "Ein Teil dieser Form ist zu klein für eine Garnlinie, und dort wird nichts gestickt. Entlang des Umrisses sticken oder die Form vergrößern.",
};

pub const SPANISH: CouchingWords = CouchingWords {
    about: "Couching: un cordón tendido a lo largo de una línea, o en filas sobre una forma, y sujeto con pequeños triángulos, bordado con el pie de couching (el «Y» de Brother). La máquina se detiene antes de cada línea.",
    hint: "Borda con el pie de couching y el cordón enhebrado en él, a 350 puntadas por minuto. La máquina se detiene antes de cada línea.",
    spacing_hint: "La distancia de un triángulo que sujeta el cordón al siguiente",
    width_hint: "Hasta dónde llegan los triángulos de un lado a otro del cordón",
    shape: "Forma",
    shapes: ["Contorno", "Relleno"],
    shape_hints: [
        "Una línea de cordón alrededor del contorno de la forma",
        "Filas de cordón tendidas sobre toda la forma",
    ],
    rows: "Filas",
    row_kinds: ["Espiral", "Zigzag"],
    row_hints: [
        "Dando vueltas, siguiendo el contorno",
        "Yendo y viniendo en filas rectas",
    ],
    start: "Inicio del cordón",
    spiral_starts: ["Borde", "Centro"],
    spiral_start_hints: [
        "Desde el contorno, enrollando hacia dentro",
        "Desde el centro, enrollando hacia fuera",
    ],
    corners: [
        "Automático",
        "Arriba a la izquierda",
        "Arriba a la derecha",
        "Abajo a la izquierda",
        "Abajo a la derecha",
    ],
    auto_hint: "La esquina que deja menos cordón tendido entre las partes de la forma",
    corner_hint: "La esquina en la que empieza la primera fila, con las filas giradas según el ángulo",
    end: "Fin del cordón",
    ends: ["Opuesto", "En el inicio"],
    opposite_hints: [
        "En el centro, tras enrollar hacia dentro",
        "En el contorno, tras enrollar hacia fuera",
        "En el lado de la forma opuesto a la primera fila",
    ],
    at_start_hint: "Junto a donde empezó: algunas filas se tienden a la ida y el resto a la vuelta",
    no_room_title: "Sin sitio para el cordón",
    no_room: "Una parte de esta forma es demasiado pequeña para una línea de cordón, y ahí no se borda nada. Bórdala por el contorno o hazla más grande.",
};

pub const FRENCH: CouchingWords = CouchingWords {
    about: "Couchure : un fil posé le long d'une ligne, ou en rangs sur une forme, et retenu par de petits triangles, brodé avec le pied pour couchure (le « Y » de Brother). La machine s'arrête avant chaque ligne.",
    hint: "Brodez avec le pied pour couchure, le fil passé dedans, à 350 points par minute. La machine s'arrête avant chaque ligne.",
    spacing_hint: "La distance d'un triangle qui retient le fil au suivant",
    width_hint: "Jusqu'où les triangles s'étendent de part et d'autre du fil",
    shape: "Forme",
    shapes: ["Contour", "Remplissage"],
    shape_hints: [
        "Une ligne de fil autour du contour de la forme",
        "Des rangs de fil posés sur toute la forme",
    ],
    rows: "Rangs",
    row_kinds: ["Spirale", "Zigzag"],
    row_hints: [
        "En tournant, en suivant le contour",
        "En allers-retours, en rangs droits",
    ],
    start: "Début du fil",
    spiral_starts: ["Bord", "Centre"],
    spiral_start_hints: [
        "Depuis le contour, en s'enroulant vers l'intérieur",
        "Depuis le milieu, en s'enroulant vers l'extérieur",
    ],
    corners: [
        "Automatique",
        "En haut à gauche",
        "En haut à droite",
        "En bas à gauche",
        "En bas à droite",
    ],
    auto_hint: "Le coin qui laisse le moins de fil posé entre les parties de la forme",
    corner_hint: "Le coin où commence le premier rang, les rangs étant tournés selon l'angle",
    end: "Fin du fil",
    ends: ["Opposé", "Au début"],
    opposite_hints: [
        "Au milieu, après s'être enroulé vers l'intérieur",
        "Sur le contour, après s'être enroulé vers l'extérieur",
        "Du côté de la forme opposé au premier rang",
    ],
    at_start_hint: "À côté du point de départ : certains rangs sont posés à l'aller et les autres au retour",
    no_room_title: "Pas de place pour le fil",
    no_room: "Une partie de cette forme est trop petite pour une ligne de fil, et rien n'y est brodé. Brodez-la le long de son contour ou agrandissez-la.",
};

pub const ITALIAN: CouchingWords = CouchingWords {
    about: "Couching: un filato steso lungo una linea, o in file su una forma, e fermato da piccoli triangoli, ricamato con il piedino per couching (l'«Y» di Brother). La macchina si ferma prima di ogni linea.",
    hint: "Ricama con il piedino per couching e il filato infilato al suo interno, a 350 punti al minuto. La macchina si ferma prima di ogni linea.",
    spacing_hint: "La distanza tra un triangolo che ferma il filato e il successivo",
    width_hint: "Quanto i triangoli si estendono da un lato all'altro del filato",
    shape: "Forma",
    shapes: ["Contorno", "Riempimento"],
    shape_hints: [
        "Una linea di filato attorno al contorno della forma",
        "File di filato stese su tutta la forma",
    ],
    rows: "File",
    row_kinds: ["Spirale", "Zigzag"],
    row_hints: [
        "Girando in tondo, seguendo il contorno",
        "Avanti e indietro in file diritte",
    ],
    start: "Inizio del filato",
    spiral_starts: ["Bordo", "Centro"],
    spiral_start_hints: [
        "Dal contorno, avvolgendosi verso l'interno",
        "Dal centro, avvolgendosi verso l'esterno",
    ],
    corners: [
        "Automatico",
        "In alto a sinistra",
        "In alto a destra",
        "In basso a sinistra",
        "In basso a destra",
    ],
    auto_hint: "L'angolo che lascia meno filato steso tra le parti della forma",
    corner_hint: "L'angolo in cui comincia la prima fila, con le file ruotate secondo l'angolo",
    end: "Fine del filato",
    ends: ["Opposto", "All'inizio"],
    opposite_hints: [
        "Al centro, dopo essersi avvolto verso l'interno",
        "Sul contorno, dopo essersi avvolto verso l'esterno",
        "Sul lato della forma opposto alla prima fila",
    ],
    at_start_hint: "Accanto a dove è cominciato: alcune file vengono stese all'andata e le altre al ritorno",
    no_room_title: "Nessuno spazio per il filato",
    no_room: "Una parte di questa forma è troppo piccola per una linea di filato, e lì non viene ricamato nulla. Ricamala lungo il contorno o ingrandiscila.",
};

pub const DUTCH: CouchingWords = CouchingWords {
    about: "Couching: een garen dat langs een lijn, of in rijen over een vorm, wordt gelegd en met kleine driehoekjes wordt vastgezet, geborduurd met de couchingvoet (de ‘Y’ van Brother). De machine stopt vóór elke lijn.",
    hint: "Borduur met de couchingvoet en het garen erdoor geregen, met 350 steken per minuut. De machine stopt vóór elke lijn.",
    spacing_hint: "De afstand van het ene driehoekje dat het garen vasthoudt tot het volgende",
    width_hint: "Hoe ver de driehoekjes over het garen reiken",
    shape: "Vorm",
    shapes: ["Omtrek", "Vulling"],
    shape_hints: [
        "Eén lijn garen rond de omtrek van de vorm",
        "Rijen garen, over de hele vorm gelegd",
    ],
    rows: "Rijen",
    row_kinds: ["Spiraal", "Zigzag"],
    row_hints: ["Rond en rond, de omtrek volgend", "Heen en weer in rechte rijen"],
    start: "Begin van het garen",
    spiral_starts: ["Rand", "Midden"],
    spiral_start_hints: [
        "Vanaf de omtrek, naar binnen gewonden",
        "Vanuit het midden, naar buiten gewonden",
    ],
    corners: ["Automatisch", "Linksboven", "Rechtsboven", "Linksonder", "Rechtsonder"],
    auto_hint: "De hoek waarbij het minste garen tussen de delen van de vorm ligt",
    corner_hint: "De hoek waarin de eerste rij begint, met de rijen gedraaid volgens de hoek",
    end: "Einde van het garen",
    ends: ["Tegenover", "Bij het begin"],
    opposite_hints: [
        "In het midden, na het naar binnen winden",
        "Op de omtrek, na het naar buiten winden",
        "Aan de kant van de vorm tegenover de eerste rij",
    ],
    at_start_hint: "Naast waar het begon: sommige rijen worden op de heenweg gelegd en de rest op de terugweg",
    no_room_title: "Geen ruimte voor garen",
    no_room: "Een deel van deze vorm is te klein voor een lijn garen, en daar wordt niets geborduurd. Borduur het langs de omtrek of maak het groter.",
};

pub const POLISH: CouchingWords = CouchingWords {
    about: "Couching: włóczka ułożona wzdłuż linii albo rzędami na kształcie i przytrzymana małymi trójkątami, wyszywana stopką do couchingu („Y” firmy Brother). Maszyna zatrzymuje się przed każdą linią.",
    hint: "Wyszywaj stopką do couchingu z przewleczoną przez nią włóczką, z prędkością 350 ściegów na minutę. Maszyna zatrzymuje się przed każdą linią.",
    spacing_hint: "Odległość od jednego trójkąta przytrzymującego włóczkę do następnego",
    width_hint: "Jak daleko trójkąty sięgają w poprzek włóczki",
    shape: "Kształt",
    shapes: ["Kontur", "Wypełnienie"],
    shape_hints: [
        "Jedna linia włóczki wokół konturu kształtu",
        "Rzędy włóczki ułożone na całym kształcie",
    ],
    rows: "Rzędy",
    row_kinds: ["Spirala", "Zygzak"],
    row_hints: ["Dookoła, wzdłuż konturu", "Tam i z powrotem w prostych rzędach"],
    start: "Początek włóczki",
    spiral_starts: ["Krawędź", "Środek"],
    spiral_start_hints: ["Od konturu, nawijając do środka", "Od środka, nawijając na zewnątrz"],
    corners: [
        "Automatycznie",
        "Lewy górny",
        "Prawy górny",
        "Lewy dolny",
        "Prawy dolny",
    ],
    auto_hint: "Róg, przy którym najmniej włóczki leży między częściami kształtu",
    corner_hint: "Róg, w którym zaczyna się pierwszy rząd, przy rzędach obróconych o kąt",
    end: "Koniec włóczki",
    ends: ["Naprzeciwko", "Na początku"],
    opposite_hints: [
        "W środku, po nawinięciu do wewnątrz",
        "Na konturze, po nawinięciu na zewnątrz",
        "Po stronie kształtu przeciwnej do pierwszego rzędu",
    ],
    at_start_hint: "Obok miejsca początku: część rzędów jest układana w drodze tam, a reszta w drodze powrotnej",
    no_room_title: "Brak miejsca na włóczkę",
    no_room: "Część tego kształtu jest za mała na linię włóczki i nic nie jest tam wyszywane. Wyszyj ją wzdłuż konturu albo powiększ.",
};

pub const TURKISH: CouchingWords = CouchingWords {
    about: "Kordon: bir çizgi boyunca ya da bir şeklin üzerine sıralar halinde serilen ve küçük üçgenlerle tutturulan bir iplik; kordon ayağıyla (Brother'ın “Y” ayağı) işlenir. Makine her çizgiden önce durur.",
    hint: "Kordon ayağıyla ve ipliği ayaktan geçirerek, dakikada 350 dikişle işleyin. Makine her çizgiden önce durur.",
    spacing_hint: "İpliği tutan bir üçgenden bir sonrakine olan mesafe",
    width_hint: "Üçgenlerin ipliğin bir yanından öbür yanına ne kadar uzandığı",
    shape: "Şekil",
    shapes: ["Kontur", "Dolgu"],
    shape_hints: [
        "Şeklin konturu çevresinde tek bir iplik çizgisi",
        "Tüm şeklin üzerine serilen iplik sıraları",
    ],
    rows: "Sıralar",
    row_kinds: ["Spiral", "Zikzak"],
    row_hints: ["Konturu izleyerek, dönerek", "Düz sıralar halinde gidip gelerek"],
    start: "İplik başlangıcı",
    spiral_starts: ["Kenar", "Merkez"],
    spiral_start_hints: [
        "Konturdan başlayıp içe doğru sarılarak",
        "Ortadan başlayıp dışa doğru sarılarak",
    ],
    corners: ["Otomatik", "Sol üst", "Sağ üst", "Sol alt", "Sağ alt"],
    auto_hint: "Şeklin parçaları arasında en az ipliğin serildiği köşe",
    corner_hint: "Sıralar açıya göre döndürülmüşken ilk sıranın başladığı köşe",
    end: "İplik sonu",
    ends: ["Karşı", "Başlangıçta"],
    opposite_hints: [
        "İçe doğru sarıldıktan sonra ortada",
        "Dışa doğru sarıldıktan sonra konturda",
        "Şeklin, ilk sıranın karşısındaki tarafında",
    ],
    at_start_hint: "Başladığı yerin yanında: sıraların bir kısmı giderken, kalanı dönerken serilir",
    no_room_title: "İplik için yer yok",
    no_room: "Bu şeklin bir parçası bir iplik çizgisi için fazla küçük ve orada hiçbir şey işlenmiyor. Konturu boyunca işleyin ya da büyütün.",
};

pub const RUSSIAN: CouchingWords = CouchingWords {
    about: "Каучинг: пряжа, уложенная вдоль линии или рядами по фигуре и закрепленная маленькими треугольниками; вышивается лапкой для каучинга («Y» у Brother). Машина останавливается перед каждой линией.",
    hint: "Вышивайте лапкой для каучинга с заправленной в нее пряжей, на скорости 350 стежков в минуту. Машина останавливается перед каждой линией.",
    spacing_hint: "Расстояние от одного треугольника, закрепляющего пряжу, до следующего",
    width_hint: "Насколько треугольники заходят поперек пряжи",
    shape: "Фигура",
    shapes: ["Контур", "Заполнение"],
    shape_hints: [
        "Одна линия пряжи по контуру фигуры",
        "Ряды пряжи, уложенные по всей фигуре",
    ],
    rows: "Ряды",
    row_kinds: ["Спираль", "Зигзаг"],
    row_hints: ["По кругу, вдоль контура", "Туда и обратно прямыми рядами"],
    start: "Начало пряжи",
    spiral_starts: ["Край", "Центр"],
    spiral_start_hints: ["От контура, по спирали внутрь", "От середины, по спирали наружу"],
    corners: ["Авто", "Слева вверху", "Справа вверху", "Слева внизу", "Справа внизу"],
    auto_hint: "Угол, при котором между частями фигуры лежит меньше всего пряжи",
    corner_hint: "Угол, в котором начинается первый ряд, с учетом поворота рядов на заданный угол",
    end: "Конец пряжи",
    ends: ["Напротив", "У начала"],
    opposite_hints: [
        "В середине, когда спираль дошла внутрь",
        "На контуре, когда спираль дошла наружу",
        "На стороне фигуры, противоположной первому ряду",
    ],
    at_start_hint: "Рядом с местом начала: часть рядов укладывается по пути туда, остальные по пути обратно",
    no_room_title: "Нет места для пряжи",
    no_room: "Часть этой фигуры слишком мала для линии пряжи, и там ничего не вышивается. Проложите пряжу по ее контуру или увеличьте фигуру.",
};

pub const JAPANESE: CouchingWords = CouchingWords {
    about: "コーチング：線に沿って、または図形の上に列で置いた毛糸を、小さな三角形のステッチで押さえます。コーチング押え（Brotherの「Y」）で縫います。ミシンは各線の前で止まります。",
    hint: "コーチング押えに毛糸を通し、毎分350針で縫います。ミシンは各線の前で止まります。",
    spacing_hint: "毛糸を押さえる三角形から次の三角形までの距離",
    width_hint: "三角形が毛糸をまたぐ幅",
    shape: "図形",
    shapes: ["輪郭", "フィル"],
    shape_hints: ["図形のアウトラインに沿った1本の毛糸", "図形全体に列で置いた毛糸"],
    rows: "列",
    row_kinds: ["らせん", "ジグザグ"],
    row_hints: ["アウトラインに沿ってぐるぐると", "まっすぐな列で往復"],
    start: "毛糸の始点",
    spiral_starts: ["縁", "中心"],
    spiral_start_hints: ["アウトラインから内側へ巻く", "中央から外側へ巻く"],
    corners: ["自動", "左上", "右上", "左下", "右下"],
    auto_hint: "図形の部分と部分の間に渡る毛糸が最も少なくなる角",
    corner_hint: "最初の列が始まる角（列は角度に合わせて回転します）",
    end: "毛糸の終点",
    ends: ["反対側", "始点"],
    opposite_hints: [
        "内側へ巻き終えた中央",
        "外側へ巻き終えたアウトライン上",
        "最初の列から見て図形の反対側",
    ],
    at_start_hint: "始点のそば：一部の列を行きに、残りを帰りに置きます",
    no_room_title: "毛糸を置く余地がない",
    no_room: "この図形の一部は小さすぎて毛糸を1本置けないため、そこには何も縫われません。アウトラインに沿ってコーチングするか、大きくしてください。",
};

pub const CHINESE: CouchingWords = CouchingWords {
    about: "钉线绣：把纱线沿一条线铺放，或成排铺满一个形状，再用小三角针迹固定，需使用钉线压脚（Brother 的“Y”）绣制。机器在每条线之前停机。",
    hint: "使用钉线压脚并将纱线穿过压脚，以每分钟 350 针的速度绣制。机器在每条线之前停机。",
    spacing_hint: "固定纱线的相邻两个三角之间的距离",
    width_hint: "三角横跨纱线的宽度",
    shape: "形状",
    shapes: ["轮廓", "填充"],
    shape_hints: ["沿形状轮廓铺一圈纱线", "在整个形状上成排铺放纱线"],
    rows: "铺排",
    row_kinds: ["螺旋", "之字形"],
    row_hints: ["沿着轮廓一圈圈绕行", "以直行来回铺放"],
    start: "纱线起点",
    spiral_starts: ["边缘", "中心"],
    spiral_start_hints: ["从轮廓开始，向内绕", "从中间开始，向外绕"],
    corners: ["自动", "左上", "右上", "左下", "右下"],
    auto_hint: "使形状各部分之间铺放的纱线最少的那个角",
    corner_hint: "第一行开始的角，以各行按角度旋转后的方向为准",
    end: "纱线终点",
    ends: ["对侧", "回到起点"],
    opposite_hints: [
        "向内绕完后，在中间结束",
        "向外绕完后，在轮廓上结束",
        "在形状上与第一行相对的一侧结束",
    ],
    at_start_hint: "在起点旁结束：一部分行在去程铺放，其余在回程铺放",
    no_room_title: "容不下纱线",
    no_room: "此形状有一部分太小，容不下一条纱线，那里不会绣任何内容。请沿其轮廓钉线，或把它放大。",
};

pub const KOREAN: CouchingWords = CouchingWords {
    about: "카우칭: 선을 따라, 또는 도형 위에 줄지어 놓은 털실을 작은 삼각형으로 눌러 고정하며, 카우칭 노루발(Brother의 “Y”)로 수놓습니다. 자수기는 선마다 시작하기 전에 멈춥니다.",
    hint: "털실을 끼운 카우칭 노루발로 분당 350땀 속도로 수놓으세요. 자수기는 선마다 시작하기 전에 멈춥니다.",
    spacing_hint: "털실을 고정하는 삼각형 하나에서 다음 삼각형까지의 거리",
    width_hint: "삼각형이 털실을 가로질러 뻗는 폭",
    shape: "도형",
    shapes: ["윤곽선", "채우기"],
    shape_hints: ["도형의 윤곽선을 따라 놓는 털실 한 줄", "도형 전체에 줄지어 놓는 털실"],
    rows: "줄",
    row_kinds: ["나선", "지그재그"],
    row_hints: ["윤곽선을 따라 빙빙 돌며", "곧은 줄로 왔다 갔다 하며"],
    start: "털실 시작",
    spiral_starts: ["가장자리", "가운데"],
    spiral_start_hints: ["윤곽선에서 안쪽으로 감아 들어감", "가운데에서 바깥쪽으로 감아 나감"],
    corners: ["자동", "왼쪽 위", "오른쪽 위", "왼쪽 아래", "오른쪽 아래"],
    auto_hint: "도형의 부분 사이에 놓이는 털실이 가장 적은 모서리",
    corner_hint: "각도에 따라 줄이 돌아간 상태에서 첫 줄이 시작되는 모서리",
    end: "털실 끝",
    ends: ["반대쪽", "시작한 곳"],
    opposite_hints: [
        "안쪽으로 다 감은 뒤 가운데에서",
        "바깥쪽으로 다 감은 뒤 윤곽선에서",
        "첫 줄에서 볼 때 도형의 반대쪽에서",
    ],
    at_start_hint: "시작한 곳 옆에서: 일부 줄은 들어가면서, 나머지는 돌아오면서 놓입니다",
    no_room_title: "털실을 놓을 자리가 없음",
    no_room: "이 도형의 일부가 너무 작아 털실 한 줄을 놓을 수 없어 그곳에는 아무것도 수놓이지 않습니다. 윤곽선을 따라 카우칭하거나 더 크게 만드세요.",
};
