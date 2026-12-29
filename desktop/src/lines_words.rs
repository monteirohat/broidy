//! What the Picture window says of a picture made lines, in each of the
//! app's languages.

use crate::words::Counted;

/// The words of Sew as's third choice and of its rows. (Detail,
/// Smoothness, Stitch length and Thread color are the app's own words.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinesWords {
    /// Sew as's third choice: the picture made lines.
    pub lines: &'static str,
    /// Where the lines are found, over its two choices: down the middle
    /// of its dark strokes, or along the borders between its colors.
    pub source: &'static str,
    pub drawn: &'static str,
    pub edges: &'static str,
    /// Of drawn lines: how dark a stroke is, to be one.
    pub threshold: &'static str,
    /// The shortest line kept.
    pub shortest: &'static str,
    /// How each line is sewn, over its three choices.
    pub stitch: &'static str,
    pub run: &'static str,
    pub bean: &'static str,
    pub satin: &'static str,
    /// A satin's width: the widest down a drawn stroke (each as wide as
    /// its stroke), or along a border.
    pub widest_satin: &'static str,
    pub satin_width: &'static str,
    /// Under the picture: "1 line", "12 lines".
    pub line: Counted,
    /// Under the rows: what drawn lines are made, and what edges are.
    pub drawn_note: &'static str,
    pub edges_note: &'static str,
}

pub const ENGLISH: LinesWords = LinesWords {
    lines: "Lines",
    source: "Source",
    drawn: "Drawn lines",
    edges: "Edges",
    threshold: "Threshold",
    shortest: "Shortest line",
    stitch: "Stitch",
    run: "Run",
    bean: "Bean",
    satin: "Satin",
    widest_satin: "Widest satin",
    satin_width: "Satin width",
    line: ["line", "lines", "lines"],
    drawn_note: "Each dark stroke of the picture is a line down its middle, all in one thread. Placed, they're lines like any others, to reshape and to sew another way.",
    edges_note: "Each border between the picture's colors is a line, all in one thread. Placed, they're lines like any others, to reshape and to sew another way.",
};

pub const PORTUGUESE: LinesWords = LinesWords {
    lines: "Traços",
    source: "Origem",
    drawn: "Desenho",
    edges: "Contornos",
    threshold: "Limiar",
    shortest: "Menor traço",
    stitch: "Ponto",
    run: "Corrido",
    bean: "Triplo",
    satin: "Cetim",
    widest_satin: "Cetim mais largo",
    satin_width: "Largura do cetim",
    line: ["traço", "traços", "traços"],
    drawn_note: "Cada traço escuro da imagem vira uma linha pelo seu meio, todas com a mesma linha de bordar. Depois de colocados, são traços como quaisquer outros: para remodelar e bordar de outro jeito.",
    edges_note: "Cada divisa entre as cores da imagem vira uma linha, todas com a mesma linha de bordar. Depois de colocados, são traços como quaisquer outros: para remodelar e bordar de outro jeito.",
};

pub const GERMAN: LinesWords = LinesWords {
    lines: "Linien",
    source: "Quelle",
    drawn: "Zeichnung",
    edges: "Kanten",
    threshold: "Schwellenwert",
    shortest: "Kürzeste Linie",
    stitch: "Stich",
    run: "Laufstich",
    bean: "Dreifach",
    satin: "Satin",
    widest_satin: "Breitester Satin",
    satin_width: "Satinbreite",
    line: ["Linie", "Linien", "Linien"],
    drawn_note: "Jeder dunkle Strich des Bildes wird eine Linie durch seine Mitte, alle in einem Garn. Platziert sind es Linien wie alle anderen, zum Umformen und anders zu sticken.",
    edges_note: "Jede Grenze zwischen den Farben des Bildes wird eine Linie, alle in einem Garn. Platziert sind es Linien wie alle anderen, zum Umformen und anders zu sticken.",
};

pub const SPANISH: LinesWords = LinesWords {
    lines: "Líneas",
    source: "Origen",
    drawn: "Trazos",
    edges: "Bordes",
    threshold: "Umbral",
    shortest: "Línea más corta",
    stitch: "Puntada",
    run: "Corrido",
    bean: "Triple",
    satin: "Satén",
    widest_satin: "Satén más ancho",
    satin_width: "Ancho del satén",
    line: ["línea", "líneas", "líneas"],
    drawn_note: "Cada trazo oscuro de la imagen es una línea por su centro, todas en un mismo hilo. Una vez colocadas, son líneas como cualquier otra, para remodelar y bordar de otra forma.",
    edges_note: "Cada borde entre los colores de la imagen es una línea, todas en un mismo hilo. Una vez colocadas, son líneas como cualquier otra, para remodelar y bordar de otra forma.",
};

pub const FRENCH: LinesWords = LinesWords {
    lines: "Lignes",
    source: "Source",
    drawn: "Traits",
    edges: "Contours",
    threshold: "Seuil",
    shortest: "Ligne la plus courte",
    stitch: "Point",
    run: "Droit",
    bean: "Triple",
    satin: "Satin",
    widest_satin: "Satin le plus large",
    satin_width: "Largeur du satin",
    line: ["ligne", "lignes", "lignes"],
    drawn_note: "Chaque trait sombre de l'image devient une ligne en son milieu, toutes d'un même fil. Placées, ce sont des lignes comme les autres, à remodeler et à broder autrement.",
    edges_note: "Chaque limite entre les couleurs de l'image devient une ligne, toutes d'un même fil. Placées, ce sont des lignes comme les autres, à remodeler et à broder autrement.",
};

pub const ITALIAN: LinesWords = LinesWords {
    lines: "Linee",
    source: "Origine",
    drawn: "Tratti",
    edges: "Bordi",
    threshold: "Soglia",
    shortest: "Linea più corta",
    stitch: "Punto",
    run: "Filza",
    bean: "Triplo",
    satin: "Raso",
    widest_satin: "Raso più largo",
    satin_width: "Larghezza del raso",
    line: ["linea", "linee", "linee"],
    drawn_note: "Ogni tratto scuro dell'immagine diventa una linea nel suo mezzo, tutte con lo stesso filo. Una volta posizionate, sono linee come le altre, da rimodellare e ricamare in altro modo.",
    edges_note: "Ogni confine tra i colori dell'immagine diventa una linea, tutte con lo stesso filo. Una volta posizionate, sono linee come le altre, da rimodellare e ricamare in altro modo.",
};

pub const DUTCH: LinesWords = LinesWords {
    lines: "Lijnen",
    source: "Bron",
    drawn: "Tekening",
    edges: "Randen",
    threshold: "Drempel",
    shortest: "Kortste lijn",
    stitch: "Steek",
    run: "Stiksteek",
    bean: "Drievoudig",
    satin: "Satijn",
    widest_satin: "Breedste satijn",
    satin_width: "Satijnbreedte",
    line: ["lijn", "lijnen", "lijnen"],
    drawn_note: "Elke donkere streek van de afbeelding wordt een lijn door het midden, allemaal in één garen. Geplaatst zijn het lijnen zoals alle andere, om te vervormen en anders te borduren.",
    edges_note: "Elke grens tussen de kleuren van de afbeelding wordt een lijn, allemaal in één garen. Geplaatst zijn het lijnen zoals alle andere, om te vervormen en anders te borduren.",
};

pub const POLISH: LinesWords = LinesWords {
    lines: "Linie",
    source: "Źródło",
    drawn: "Rysunek",
    edges: "Krawędzie",
    threshold: "Próg",
    shortest: "Najkrótsza linia",
    stitch: "Ścieg",
    run: "Prosty",
    bean: "Potrójny",
    satin: "Satyna",
    widest_satin: "Najszersza satyna",
    satin_width: "Szerokość satyny",
    line: ["linia", "linie", "linii"],
    drawn_note: "Każda ciemna kreska obrazu staje się linią przez jej środek, wszystkie jedną nicią. Po umieszczeniu to linie jak każde inne, do zmiany kształtu i wyszycia inaczej.",
    edges_note: "Każda granica między kolorami obrazu staje się linią, wszystkie jedną nicią. Po umieszczeniu to linie jak każde inne, do zmiany kształtu i wyszycia inaczej.",
};

pub const TURKISH: LinesWords = LinesWords {
    lines: "Çizgiler",
    source: "Kaynak",
    drawn: "Çizimler",
    edges: "Kenarlar",
    threshold: "Eşik",
    shortest: "En kısa çizgi",
    stitch: "Dikiş",
    run: "Düz",
    bean: "Üçlü",
    satin: "Saten",
    widest_satin: "En geniş saten",
    satin_width: "Saten genişliği",
    line: ["çizgi", "çizgi", "çizgi"],
    drawn_note: "Resmin her koyu çizgisi, ortasından geçen bir çizgi olur, hepsi tek iplikle. Yerleştirildiğinde başka çizgiler gibidir: yeniden biçimlendirmek ve başka türlü işlemek için.",
    edges_note: "Resmin renkleri arasındaki her sınır bir çizgi olur, hepsi tek iplikle. Yerleştirildiğinde başka çizgiler gibidir: yeniden biçimlendirmek ve başka türlü işlemek için.",
};

pub const RUSSIAN: LinesWords = LinesWords {
    lines: "Линии",
    source: "Источник",
    drawn: "Штрихи",
    edges: "Границы",
    threshold: "Порог",
    shortest: "Кратчайшая линия",
    stitch: "Стежок",
    run: "Строчка",
    bean: "Тройная",
    satin: "Гладь",
    widest_satin: "Самая широкая гладь",
    satin_width: "Ширина глади",
    line: ["линия", "линии", "линий"],
    drawn_note: "Каждый темный штрих изображения становится линией по его середине, все одной нитью. После размещения это обычные линии: их можно править и вышивать иначе.",
    edges_note: "Каждая граница между цветами изображения становится линией, все одной нитью. После размещения это обычные линии: их можно править и вышивать иначе.",
};

pub const JAPANESE: LinesWords = LinesWords {
    lines: "線",
    source: "線の元",
    drawn: "描かれた線",
    edges: "色の境界",
    threshold: "しきい値",
    shortest: "最短の線",
    stitch: "ステッチ",
    run: "走り縫い",
    bean: "3重縫い",
    satin: "サテン",
    widest_satin: "サテンの最大幅",
    satin_width: "サテンの幅",
    line: ["{}本の線", "{}本の線", "{}本の線"],
    drawn_note: "画像の濃い線それぞれが、その中央を通る線になります。すべて同じ1色の糸です。配置後はほかの線と同じように、形を変えたり縫い方を変えたりできます。",
    edges_note: "画像の色と色の境界それぞれが線になります。すべて同じ1色の糸です。配置後はほかの線と同じように、形を変えたり縫い方を変えたりできます。",
};

pub const CHINESE: LinesWords = LinesWords {
    lines: "线条",
    source: "来源",
    drawn: "线稿",
    edges: "边缘",
    threshold: "阈值",
    shortest: "最短线条",
    stitch: "针迹",
    run: "走针",
    bean: "豆针",
    satin: "缎纹",
    widest_satin: "最宽缎纹",
    satin_width: "缎纹宽度",
    line: ["条线", "条线", "条线"],
    drawn_note: "图片中每一道深色笔画都成为沿其中线的一条线，全部使用同一种绣线。放置后，它们与其他线条一样，可以调整形状或改用其他针迹。",
    edges_note: "图片中各颜色之间的每条分界都成为一条线，全部使用同一种绣线。放置后，它们与其他线条一样，可以调整形状或改用其他针迹。",
};

pub const KOREAN: LinesWords = LinesWords {
    lines: "선",
    source: "소스",
    drawn: "그려진 선",
    edges: "경계선",
    threshold: "임계값",
    shortest: "가장 짧은 선",
    stitch: "스티치",
    run: "러닝",
    bean: "빈",
    satin: "새틴",
    widest_satin: "가장 넓은 새틴",
    satin_width: "새틴 너비",
    line: ["선 {}개", "선 {}개", "선 {}개"],
    drawn_note: "이미지의 어두운 획마다 그 한가운데를 지나는 선이 되며, 모두 실 하나로 수놓습니다. 넣은 뒤에는 다른 선과 같아서 모양을 바꾸거나 다른 방식으로 수놓을 수 있습니다.",
    edges_note: "이미지의 색상 사이 경계마다 선이 되며, 모두 실 하나로 수놓습니다. 넣은 뒤에는 다른 선과 같아서 모양을 바꾸거나 다른 방식으로 수놓을 수 있습니다.",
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
                said.lines,
                said.source,
                said.drawn,
                said.edges,
                said.threshold,
                said.shortest,
                said.stitch,
                said.run,
                said.bean,
                said.satin,
                said.widest_satin,
                said.satin_width,
                said.drawn_note,
                said.edges_note,
            ];
            assert!(each.iter().all(|words| !words.trim().is_empty()), "{said:?}");
            assert!(said.line.iter().all(|words| !words.trim().is_empty()), "{said:?}");
            // Each choice of a row is told from the others.
            assert_ne!(said.drawn, said.edges);
            assert!(said.run != said.bean && said.bean != said.satin && said.run != said.satin);
            for note in [said.drawn_note, said.edges_note] {
                assert!(note.ends_with(['.', '。']), "{note}");
            }
        }
        // No two languages have the same words for both sources.
        for (i, one) in all.iter().enumerate() {
            assert!(
                all[i + 1..]
                    .iter()
                    .all(|other| (other.drawn, other.edges) != (one.drawn, one.edges))
            );
        }
    }
}
