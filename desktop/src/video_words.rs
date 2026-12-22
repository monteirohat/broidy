//! What the app says of a lesson's video, in each of its languages.

pub struct VideoWords {
    /// On the lesson's bar, and on a kept lesson's card.
    pub video: &'static str,
    pub video_hint: &'static str,
    /// While one is made, with how far it has come.
    pub making: &'static str,
    pub cancel_hint: &'static str,
    /// How much longer: said after how far it has come.
    pub left_few: &'static str,
    /// `{}`: how many.
    pub left_seconds: &'static str,
    pub left_minute: &'static str,
    pub left_minutes: &'static str,
    /// `{}`: the file's name.
    pub saved: &'static str,
    /// `{}`: why.
    pub not_saved: &'static str,
    /// Why: a step (`{}`, which) couldn't be shown.
    pub step_not_shown: &'static str,
    /// Why: nothing here draws without a window.
    pub no_screen: &'static str,
    pub too_long: &'static str,
    /// The kinds of file, in the dialog that asks where.
    pub mp4: &'static str,
    pub gif: &'static str,
}

pub const ENGLISH: VideoWords = VideoWords {
    video: "Video…",
    video_hint: "Save this lesson as a video",
    making: "Making the video",
    cancel_hint: "Stop making the video",
    left_few: "a few seconds left",
    left_seconds: "about {} seconds left",
    left_minute: "about a minute left",
    left_minutes: "about {} minutes left",
    saved: "Saved as {}",
    not_saved: "The video couldn't be saved: {}",
    step_not_shown: "step {} couldn't be shown",
    no_screen: "this computer can't draw it out of sight",
    too_long: "it took too long",
    mp4: "MP4 video",
    gif: "Animated GIF",
};

pub const PORTUGUESE: VideoWords = VideoWords {
    video: "Vídeo…",
    video_hint: "Salvar esta aula como vídeo",
    making: "Criando o vídeo",
    cancel_hint: "Parar de criar o vídeo",
    left_few: "faltam alguns segundos",
    left_seconds: "faltam cerca de {} segundos",
    left_minute: "falta cerca de um minuto",
    left_minutes: "faltam cerca de {} minutos",
    saved: "Salvo como {}",
    not_saved: "Não foi possível salvar o vídeo: {}",
    step_not_shown: "o passo {} não pôde ser mostrado",
    no_screen: "este computador não consegue desenhá-lo fora da vista",
    too_long: "demorou demais",
    mp4: "Vídeo MP4",
    gif: "GIF animado",
};

pub const GERMAN: VideoWords = VideoWords {
    video: "Video…",
    video_hint: "Diese Lektion als Video speichern",
    making: "Video wird erstellt",
    cancel_hint: "Das Video nicht weiter erstellen",
    left_few: "noch ein paar Sekunden",
    left_seconds: "noch etwa {} Sekunden",
    left_minute: "noch etwa eine Minute",
    left_minutes: "noch etwa {} Minuten",
    saved: "Gespeichert als {}",
    not_saved: "Das Video konnte nicht gespeichert werden: {}",
    step_not_shown: "Schritt {} konnte nicht gezeigt werden",
    no_screen: "dieser Computer kann es nicht im Hintergrund zeichnen",
    too_long: "es hat zu lange gedauert",
    mp4: "MP4-Video",
    gif: "Animiertes GIF",
};

pub const SPANISH: VideoWords = VideoWords {
    video: "Vídeo…",
    video_hint: "Guardar esta lección como vídeo",
    making: "Creando el vídeo",
    cancel_hint: "Dejar de crear el vídeo",
    left_few: "quedan unos segundos",
    left_seconds: "quedan unos {} segundos",
    left_minute: "queda alrededor de un minuto",
    left_minutes: "quedan unos {} minutos",
    saved: "Guardado como {}",
    not_saved: "No se pudo guardar el vídeo: {}",
    step_not_shown: "el paso {} no se pudo mostrar",
    no_screen: "este ordenador no puede dibujarlo fuera de la vista",
    too_long: "tardó demasiado",
    mp4: "Vídeo MP4",
    gif: "GIF animado",
};

pub const FRENCH: VideoWords = VideoWords {
    video: "Vidéo…",
    video_hint: "Enregistrer cette leçon en vidéo",
    making: "Création de la vidéo",
    cancel_hint: "Arrêter la création de la vidéo",
    left_few: "encore quelques secondes",
    left_seconds: "encore environ {} secondes",
    left_minute: "encore environ une minute",
    left_minutes: "encore environ {} minutes",
    saved: "Enregistrée sous {}",
    not_saved: "La vidéo n'a pas pu être enregistrée : {}",
    step_not_shown: "l'étape {} n'a pas pu être montrée",
    no_screen: "cet ordinateur ne peut pas la dessiner hors de vue",
    too_long: "cela a pris trop de temps",
    mp4: "Vidéo MP4",
    gif: "GIF animé",
};

pub const ITALIAN: VideoWords = VideoWords {
    video: "Video…",
    video_hint: "Salva questa lezione come video",
    making: "Creazione del video",
    cancel_hint: "Interrompi la creazione del video",
    left_few: "mancano pochi secondi",
    left_seconds: "mancano circa {} secondi",
    left_minute: "manca circa un minuto",
    left_minutes: "mancano circa {} minuti",
    saved: "Salvato come {}",
    not_saved: "Non è stato possibile salvare il video: {}",
    step_not_shown: "il passo {} non è stato mostrato",
    no_screen: "questo computer non riesce a disegnarlo fuori vista",
    too_long: "ci è voluto troppo tempo",
    mp4: "Video MP4",
    gif: "GIF animata",
};

pub const DUTCH: VideoWords = VideoWords {
    video: "Video…",
    video_hint: "Deze les als video opslaan",
    making: "De video wordt gemaakt",
    cancel_hint: "Stoppen met het maken van de video",
    left_few: "nog een paar seconden",
    left_seconds: "nog ongeveer {} seconden",
    left_minute: "nog ongeveer een minuut",
    left_minutes: "nog ongeveer {} minuten",
    saved: "Opgeslagen als {}",
    not_saved: "De video kon niet worden opgeslagen: {}",
    step_not_shown: "stap {} kon niet worden getoond",
    no_screen: "deze computer kan hem niet buiten beeld tekenen",
    too_long: "het duurde te lang",
    mp4: "MP4-video",
    gif: "Geanimeerde GIF",
};

pub const POLISH: VideoWords = VideoWords {
    video: "Wideo…",
    video_hint: "Zapisz tę lekcję jako wideo",
    making: "Tworzenie wideo",
    cancel_hint: "Przerwij tworzenie wideo",
    left_few: "jeszcze kilka sekund",
    left_seconds: "jeszcze około {} sekund",
    left_minute: "jeszcze około minuty",
    left_minutes: "jeszcze około {} minut",
    saved: "Zapisano jako {}",
    not_saved: "Nie udało się zapisać wideo: {}",
    step_not_shown: "nie udało się pokazać kroku {}",
    no_screen: "ten komputer nie potrafi narysować go poza widokiem",
    too_long: "trwało to zbyt długo",
    mp4: "Wideo MP4",
    gif: "Animowany GIF",
};

pub const TURKISH: VideoWords = VideoWords {
    video: "Video…",
    video_hint: "Bu dersi video olarak kaydet",
    making: "Video hazırlanıyor",
    cancel_hint: "Video hazırlamayı durdur",
    left_few: "birkaç saniye kaldı",
    left_seconds: "yaklaşık {} saniye kaldı",
    left_minute: "yaklaşık bir dakika kaldı",
    left_minutes: "yaklaşık {} dakika kaldı",
    saved: "{} olarak kaydedildi",
    not_saved: "Video kaydedilemedi: {}",
    step_not_shown: "{}. adım gösterilemedi",
    no_screen: "bu bilgisayar onu ekran dışında çizemiyor",
    too_long: "çok uzun sürdü",
    mp4: "MP4 video",
    gif: "Hareketli GIF",
};
