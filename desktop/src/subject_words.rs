//! What the Picture window says of a picture's subject, found to remove
//! its background, in each of the app's languages.

/// The words of Remove background's method, and of finding the subject.
/// (Download, Cancel, Try again and how far a download is are the app's
/// own words.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectWords {
    /// The row under Remove background: how the background is told from
    /// what's kept, over its two choices, the color round the picture's
    /// edge or all but its subject.
    pub method: &'static str,
    pub edge_color: &'static str,
    pub subject: &'static str,
    /// While the subject is being found.
    pub finding: &'static str,
    /// What finding it takes, where that's a model to download: its name
    /// (`{model}`), its megabytes (`{size}`) and where from (`{place}`).
    pub needs_model: &'static str,
    /// Why the model isn't there to use: it couldn't be downloaded; what
    /// came, or what was kept, isn't it; it couldn't be kept (with why).
    pub unreached: &'static str,
    pub damaged: &'static str,
    pub unkept: &'static str,
    /// The model, or the system, couldn't find it.
    pub failed: &'static str,
}

impl SubjectWords {
    /// "Finding the subject takes BiRefNet, a model of 224 MB,
    /// downloaded once from github.com/ZhengPeng7/BiRefNet."
    pub fn needs_model(&self, model: &str, size: &str, place: &str) -> String {
        (self.needs_model.replace("{model}", model))
            .replace("{size}", size)
            .replace("{place}", place)
    }

    /// "The model couldn't be kept: …".
    pub fn unkept(&self, why: &str) -> String {
        self.unkept.replace("{}", why)
    }
}

pub const ENGLISH: SubjectWords = SubjectWords {
    method: "Method",
    edge_color: "Edge color",
    subject: "Subject",
    finding: "Finding the subject…",
    needs_model: "Finding the subject takes {model}, a model of {size} MB, downloaded once from {place}.",
    unreached: "The model couldn't be downloaded.",
    damaged: "What was downloaded isn't the model it should be, so it wasn't kept.",
    unkept: "The model couldn't be kept: {}",
    failed: "The subject couldn't be found.",
};

pub const PORTUGUESE: SubjectWords = SubjectWords {
    method: "Método",
    edge_color: "Cor da borda",
    subject: "Sujeito",
    finding: "Encontrando o sujeito…",
    needs_model: "Encontrar o sujeito usa o {model}, um modelo de {size} MB, baixado uma vez de {place}.",
    unreached: "Não foi possível baixar o modelo.",
    damaged: "O que foi baixado não é o modelo esperado, então não foi guardado.",
    unkept: "Não foi possível guardar o modelo: {}",
    failed: "Não foi possível encontrar o sujeito.",
};

pub const GERMAN: SubjectWords = SubjectWords {
    method: "Methode",
    edge_color: "Randfarbe",
    subject: "Motiv",
    finding: "Motiv wird gesucht…",
    needs_model: "Das Motiv findet {model}, ein Modell von {size} MB, das einmal von {place} geladen wird.",
    unreached: "Das Modell konnte nicht geladen werden.",
    damaged: "Das Geladene ist nicht das erwartete Modell und wurde nicht behalten.",
    unkept: "Das Modell konnte nicht gespeichert werden: {}",
    failed: "Das Motiv wurde nicht gefunden.",
};

pub const SPANISH: SubjectWords = SubjectWords {
    method: "Método",
    edge_color: "Color del borde",
    subject: "Sujeto",
    finding: "Buscando el sujeto…",
    needs_model: "El sujeto se busca con {model}, un modelo de {size} MB que se descarga una vez de {place}.",
    unreached: "No se pudo descargar el modelo.",
    damaged: "Lo descargado no es el modelo esperado, así que no se guardó.",
    unkept: "No se pudo guardar el modelo: {}",
    failed: "No se pudo encontrar el sujeto.",
};

pub const FRENCH: SubjectWords = SubjectWords {
    method: "Méthode",
    edge_color: "Couleur du bord",
    subject: "Sujet",
    finding: "Recherche du sujet…",
    needs_model: "Le sujet est trouvé par {model}, un modèle de {size} Mo, téléchargé une fois depuis {place}.",
    unreached: "Le modèle n'a pas pu être téléchargé.",
    damaged: "Le fichier téléchargé n'est pas le modèle attendu : il n'a pas été gardé.",
    unkept: "Le modèle n'a pas pu être enregistré : {}",
    failed: "Le sujet n'a pas pu être trouvé.",
};

pub const ITALIAN: SubjectWords = SubjectWords {
    method: "Metodo",
    edge_color: "Colore del bordo",
    subject: "Soggetto",
    finding: "Ricerca del soggetto…",
    needs_model: "Il soggetto si trova con {model}, un modello di {size} MB, scaricato una volta da {place}.",
    unreached: "Non è stato possibile scaricare il modello.",
    damaged: "Il file scaricato non è il modello previsto, quindi non è stato tenuto.",
    unkept: "Non è stato possibile salvare il modello: {}",
    failed: "Non è stato possibile trovare il soggetto.",
};

pub const DUTCH: SubjectWords = SubjectWords {
    method: "Methode",
    edge_color: "Randkleur",
    subject: "Onderwerp",
    finding: "Onderwerp zoeken…",
    needs_model: "Het onderwerp wordt gevonden met {model}, een model van {size} MB, eenmalig gedownload van {place}.",
    unreached: "Het model kon niet worden gedownload.",
    damaged: "Wat is gedownload is niet het verwachte model en is niet bewaard.",
    unkept: "Het model kon niet worden bewaard: {}",
    failed: "Het onderwerp kon niet worden gevonden.",
};

pub const POLISH: SubjectWords = SubjectWords {
    method: "Metoda",
    edge_color: "Kolor krawędzi",
    subject: "Obiekt",
    finding: "Szukanie obiektu…",
    needs_model: "Obiekt znajduje {model}, model o rozmiarze {size} MB, pobierany jednorazowo z {place}.",
    unreached: "Nie udało się pobrać modelu.",
    damaged: "Pobrany plik nie jest oczekiwanym modelem, więc nie został zachowany.",
    unkept: "Nie udało się zapisać modelu: {}",
    failed: "Nie udało się znaleźć obiektu.",
};

pub const TURKISH: SubjectWords = SubjectWords {
    method: "Yöntem",
    edge_color: "Kenar rengi",
    subject: "Özne",
    finding: "Özne bulunuyor…",
    needs_model: "Özneyi {model} bulur: {place} adresinden bir kez indirilen {size} MB'lık bir model.",
    unreached: "Model indirilemedi.",
    damaged: "İndirilen dosya beklenen model değil, bu yüzden saklanmadı.",
    unkept: "Model saklanamadı: {}",
    failed: "Özne bulunamadı.",
};

pub const RUSSIAN: SubjectWords = SubjectWords {
    method: "Способ",
    edge_color: "Цвет края",
    subject: "Предмет",
    finding: "Поиск предмета…",
    needs_model: "Для поиска предмета нужна {model}, модель размером {size} MB, которая загружается один раз с {place}.",
    unreached: "Не удалось загрузить модель.",
    damaged: "Загруженный файл оказался не той моделью, поэтому он не сохранен.",
    unkept: "Не удалось сохранить модель: {}",
    failed: "Не удалось найти предмет.",
};

pub const JAPANESE: SubjectWords = SubjectWords {
    method: "方法",
    edge_color: "縁の色",
    subject: "被写体",
    finding: "被写体を検出中…",
    needs_model: "被写体の検出には{model}が必要です。{size} MBのモデルで、{place}から一度だけダウンロードされます。",
    unreached: "モデルをダウンロードできませんでした。",
    damaged: "ダウンロードしたものが正しいモデルではないため、保存されませんでした。",
    unkept: "モデルを保存できませんでした：{}",
    failed: "被写体を検出できませんでした。",
};

pub const CHINESE: SubjectWords = SubjectWords {
    method: "方法",
    edge_color: "边缘颜色",
    subject: "主体",
    finding: "正在查找主体…",
    needs_model: "查找主体需要 {model}，这是一个 {size} MB 的模型，只需从 {place} 下载一次。",
    unreached: "无法下载该模型。",
    damaged: "下载的内容不是应有的模型，因此未保留。",
    unkept: "无法保存该模型：{}",
    failed: "无法找到主体。",
};

pub const KOREAN: SubjectWords = SubjectWords {
    method: "방법",
    edge_color: "가장자리 색상",
    subject: "피사체",
    finding: "피사체 찾는 중…",
    needs_model: "피사체를 찾으려면 {model} 모델({size} MB)이 필요하며, {place}에서 한 번만 다운로드합니다.",
    unreached: "모델을 다운로드할 수 없습니다.",
    damaged: "다운로드한 파일이 올바른 모델이 아니어서 보관하지 않았습니다.",
    unkept: "모델을 보관할 수 없습니다: {}",
    failed: "피사체를 찾을 수 없습니다.",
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
                said.method,
                said.edge_color,
                said.subject,
                said.finding,
                said.needs_model,
                said.unreached,
                said.damaged,
                said.unkept,
                said.failed,
            ];
            assert!(each.iter().all(|words| !words.trim().is_empty()), "{said:?}");
            // What it takes says which model, how large, and from where.
            let needs = said.needs_model("BiRefNet", "224", "github.com/ZhengPeng7/BiRefNet");
            for part in ["BiRefNet", "224", "github.com/ZhengPeng7/BiRefNet"] {
                assert!(needs.contains(part), "{needs}");
            }
            assert!(!needs.contains('{') && said.unkept("why").ends_with("why"));
            // What's said is a sentence; what's being done ends in dots.
            for sentence in [said.unreached, said.damaged, said.failed, needs.as_str()] {
                assert!(sentence.ends_with(['.', '。']), "{sentence}");
            }
            assert!(said.finding.ends_with('…'));
        }
        // No two languages have the same words for both choices.
        for (i, one) in all.iter().enumerate() {
            assert!(
                all[i + 1..]
                    .iter()
                    .all(|other| (other.edge_color, other.subject) != (one.edge_color, one.subject))
            );
        }
    }
}
