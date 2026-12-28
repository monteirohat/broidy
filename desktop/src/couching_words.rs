//! What the app says of couching, in each of its languages: what the
//! kind is, in the Stitch panel, and what its settings do. (Its name is
//! with the other kinds', and words every panel has, a spacing or a
//! width, are the app's own.)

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
}

pub const ENGLISH: CouchingWords = CouchingWords {
    about: "Couching: a yarn laid along the line and held down by small triangles, sewn with a couching foot (Brother's “Y”). The machine stops before each line.",
    hint: "Sew with the couching foot and the yarn threaded through it, at 350 stitches a minute. The machine stops before each line.",
    spacing_hint: "The distance from one triangle that holds the yarn down to the next",
    width_hint: "How far the triangles reach across the yarn",
};

pub const PORTUGUESE: CouchingWords = CouchingWords {
    about: "Couching: um cordão assentado ao longo da linha e preso por pequenos triângulos, bordado com o calcador de couching (o “Y” da Brother). A máquina para antes de cada linha.",
    hint: "Borde com o calcador de couching e o cordão passado por ele, a 350 pontos por minuto. A máquina para antes de cada linha.",
    spacing_hint: "A distância entre um triângulo que prende o cordão e o seguinte",
    width_hint: "Até onde os triângulos alcançam de um lado ao outro do cordão",
};

pub const GERMAN: CouchingWords = CouchingWords {
    about: "Couching: ein Garn, das entlang der Linie aufgelegt und mit kleinen Dreiecken festgehalten wird, gestickt mit dem Couching-Fuß (Brothers „Y“). Die Maschine hält vor jeder Linie an.",
    hint: "Mit dem Couching-Fuß und durchgefädeltem Garn sticken, mit 350 Stichen pro Minute. Die Maschine hält vor jeder Linie an.",
    spacing_hint: "Der Abstand von einem Dreieck, das das Garn hält, zum nächsten",
    width_hint: "Wie weit die Dreiecke über das Garn reichen",
};

pub const SPANISH: CouchingWords = CouchingWords {
    about: "Couching: un cordón tendido a lo largo de la línea y sujeto con pequeños triángulos, bordado con el pie de couching (el «Y» de Brother). La máquina se detiene antes de cada línea.",
    hint: "Borda con el pie de couching y el cordón enhebrado en él, a 350 puntadas por minuto. La máquina se detiene antes de cada línea.",
    spacing_hint: "La distancia de un triángulo que sujeta el cordón al siguiente",
    width_hint: "Hasta dónde llegan los triángulos de un lado a otro del cordón",
};

pub const FRENCH: CouchingWords = CouchingWords {
    about: "Couchure : un fil posé le long de la ligne et retenu par de petits triangles, brodé avec le pied pour couchure (le « Y » de Brother). La machine s'arrête avant chaque ligne.",
    hint: "Brodez avec le pied pour couchure, le fil passé dedans, à 350 points par minute. La machine s'arrête avant chaque ligne.",
    spacing_hint: "La distance d'un triangle qui retient le fil au suivant",
    width_hint: "Jusqu'où les triangles s'étendent de part et d'autre du fil",
};

pub const ITALIAN: CouchingWords = CouchingWords {
    about: "Couching: un filato steso lungo la linea e fermato da piccoli triangoli, ricamato con il piedino per couching (l'«Y» di Brother). La macchina si ferma prima di ogni linea.",
    hint: "Ricama con il piedino per couching e il filato infilato al suo interno, a 350 punti al minuto. La macchina si ferma prima di ogni linea.",
    spacing_hint: "La distanza tra un triangolo che ferma il filato e il successivo",
    width_hint: "Quanto i triangoli si estendono da un lato all'altro del filato",
};

pub const DUTCH: CouchingWords = CouchingWords {
    about: "Couching: een garen dat langs de lijn wordt gelegd en met kleine driehoekjes wordt vastgezet, geborduurd met de couchingvoet (de ‘Y’ van Brother). De machine stopt vóór elke lijn.",
    hint: "Borduur met de couchingvoet en het garen erdoor geregen, met 350 steken per minuut. De machine stopt vóór elke lijn.",
    spacing_hint: "De afstand van het ene driehoekje dat het garen vasthoudt tot het volgende",
    width_hint: "Hoe ver de driehoekjes over het garen reiken",
};

pub const POLISH: CouchingWords = CouchingWords {
    about: "Couching: włóczka ułożona wzdłuż linii i przytrzymana małymi trójkątami, wyszywana stopką do couchingu („Y” firmy Brother). Maszyna zatrzymuje się przed każdą linią.",
    hint: "Wyszywaj stopką do couchingu z przewleczoną przez nią włóczką, z prędkością 350 ściegów na minutę. Maszyna zatrzymuje się przed każdą linią.",
    spacing_hint: "Odległość od jednego trójkąta przytrzymującego włóczkę do następnego",
    width_hint: "Jak daleko trójkąty sięgają w poprzek włóczki",
};

pub const TURKISH: CouchingWords = CouchingWords {
    about: "Kordon: çizgi boyunca serilen ve küçük üçgenlerle tutturulan bir iplik; kordon ayağıyla (Brother'ın “Y” ayağı) işlenir. Makine her çizgiden önce durur.",
    hint: "Kordon ayağıyla ve ipliği ayaktan geçirerek, dakikada 350 dikişle işleyin. Makine her çizgiden önce durur.",
    spacing_hint: "İpliği tutan bir üçgenden bir sonrakine olan mesafe",
    width_hint: "Üçgenlerin ipliğin bir yanından öbür yanına ne kadar uzandığı",
};
