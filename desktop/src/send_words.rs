//! What the app says of sending designs to a machine, in each of its
//! languages.

/// The words of the Send to Machine window, of its button and of its
/// place in the File menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendWords {
    /// The window's name; with its dots, what the File menu says.
    pub title: &'static str,
    /// The button's name, in the bars.
    pub send: &'static str,
    /// The kind of file the designs are sent as.
    pub file_kind: &'static str,
    /// Over the places there are to send to.
    pub send_to: &'static str,
    pub refresh: &'static str,
    /// While the network is asked for machines.
    pub looking: &'static str,
    /// Where no machine was found; and, where a drive would be listed,
    /// that none is plugged in.
    pub none_found: &'static str,
    pub no_drive: &'static str,
    /// A machine's address on the network, typed.
    pub address: &'static str,
    pub connect: &'static str,
    /// `{}`: the address typed, where no machine answered.
    pub none_at: &'static str,
    /// The ways a design goes: over the network, onto a drive, and to
    /// a machine that shows as a drive on its cable.
    pub wireless: &'static str,
    pub usb_drive: &'static str,
    pub on_cable: &'static str,
    /// `{}`: how much of a memory or a drive is free, with its unit.
    pub free: &'static str,
    pub eject: &'static str,
    /// `{}`: the drive's name.
    pub ejected: &'static str,
    pub not_ejected: &'static str,
    /// Over the designs to send; and more of them.
    pub designs: &'static str,
    pub add: &'static str,
    pub add_files: &'static str,
    pub remove: &'static str,
    /// `{}`: how many designs, counted: "3 designs".
    pub send_count: &'static str,
    /// What a design in the list is doing, or what came of it.
    pub reading: &'static str,
    pub sending: &'static str,
    /// `{}`: the file's name where it went.
    pub sent_as: &'static str,
    pub sent: &'static str,
    /// Under the button: what's missing, and what to do once they're sent.
    pub choose_where: &'static str,
    pub no_designs: &'static str,
    pub on_machine: &'static str,
    pub on_drive: &'static str,
    /// `{}`: the size the machine sews.
    pub larger_than_field: &'static str,
    /// Why a design wasn't sent.
    pub off: &'static str,
    /// `{size}`: the file's; `{most}`: the largest the machine takes.
    pub too_large: &'static str,
    /// `{size}`: the file's; `{free}`: what's free of the machine's memory.
    pub no_room: &'static str,
    /// `{}`: the file's ending.
    pub not_read: &'static str,
    pub unreached: &'static str,
    /// `{}`: the number the machine answered.
    pub refused: &'static str,
    /// `{}`: why.
    pub not_written: &'static str,
    pub unplugged: &'static str,
    /// A thousand bytes, a million, and a thousand million.
    pub units: [&'static str; 3],
}

pub const ENGLISH: SendWords = SendWords {
    title: "Send to Machine",
    send: "Send",
    file_kind: "File",
    send_to: "Send to",
    refresh: "Refresh",
    looking: "Looking for machines on the network…",
    none_found: "No machine found on the network. Turn on the machine's wireless LAN, on the same network as this computer, and press Refresh, or type its address.",
    no_drive: "None plugged in: plug one in to send to it.",
    address: "Machine's address",
    connect: "Connect",
    none_at: "No machine answered at {}.",
    wireless: "Wi-Fi",
    usb_drive: "USB drive",
    on_cable: "Machine on its USB cable",
    free: "{} free",
    eject: "Eject",
    ejected: "{} can be unplugged now.",
    not_ejected: "Couldn't eject {}",
    designs: "Designs",
    add: "Add",
    add_files: "Add Files…",
    remove: "Remove",
    send_count: "Send {}",
    reading: "Reading…",
    sending: "Sending…",
    sent_as: "Sent as {}",
    sent: "Sent",
    choose_where: "Choose where to send.",
    no_designs: "Add the designs to send.",
    on_machine: "On the machine, they're with the patterns received over the wireless network.",
    on_drive: "Eject the drive before unplugging it.",
    larger_than_field: "Larger than the machine sews: {}",
    off: "The machine isn't taking designs over the network: turn that on in its wireless LAN settings.",
    too_large: "The file is {size}; the machine takes {most} at most.",
    no_room: "The file is {size}; the machine's memory has {free} free. Delete designs on the machine.",
    not_read: "The machine doesn't read .{} files over the network.",
    unreached: "The machine didn't answer.",
    refused: "The machine refused the file ({}).",
    not_written: "Couldn't write to the drive: {}",
    unplugged: "The drive isn't plugged in any more.",
    units: ["KB", "MB", "GB"],
};

pub const PORTUGUESE: SendWords = SendWords {
    title: "Enviar para a máquina",
    send: "Enviar",
    file_kind: "Arquivo",
    send_to: "Enviar para",
    refresh: "Atualizar",
    looking: "Procurando máquinas na rede…",
    none_found: "Nenhuma máquina encontrada na rede. Ligue a rede sem fio da máquina, na mesma rede deste computador, e clique em Atualizar, ou digite o endereço dela.",
    no_drive: "Nenhuma conectada: conecte um pendrive para enviar para ele.",
    address: "Endereço da máquina",
    connect: "Conectar",
    none_at: "Nenhuma máquina respondeu em {}.",
    wireless: "Wi-Fi",
    usb_drive: "Unidade USB",
    on_cable: "Máquina no cabo USB",
    free: "{} livres",
    eject: "Ejetar",
    ejected: "{} já pode ser desconectado.",
    not_ejected: "Não foi possível ejetar {}",
    designs: "Bordados",
    add: "Adicionar",
    add_files: "Adicionar arquivos…",
    remove: "Remover",
    send_count: "Enviar {}",
    reading: "Lendo…",
    sending: "Enviando…",
    sent_as: "Enviado como {}",
    sent: "Enviado",
    choose_where: "Escolha para onde enviar.",
    no_designs: "Adicione os bordados a enviar.",
    on_machine: "Na máquina, eles estão com os bordados recebidos pela rede sem fio.",
    on_drive: "Ejete a unidade antes de desconectá-la.",
    larger_than_field: "Maior do que a máquina borda: {}",
    off: "A máquina não está aceitando bordados pela rede: ative isso nas configurações de rede sem fio dela.",
    too_large: "O arquivo tem {size}; a máquina aceita no máximo {most}.",
    no_room: "O arquivo tem {size}; a memória da máquina tem {free} livres. Apague bordados na máquina.",
    not_read: "A máquina não lê arquivos .{} pela rede.",
    unreached: "A máquina não respondeu.",
    refused: "A máquina recusou o arquivo ({}).",
    not_written: "Não foi possível gravar na unidade: {}",
    unplugged: "A unidade não está mais conectada.",
    units: ["KB", "MB", "GB"],
};

pub const GERMAN: SendWords = SendWords {
    title: "An Maschine senden",
    send: "Senden",
    file_kind: "Datei",
    send_to: "Senden an",
    refresh: "Aktualisieren",
    looking: "Maschinen im Netzwerk werden gesucht…",
    none_found: "Keine Maschine im Netzwerk gefunden. Das WLAN der Maschine einschalten, im selben Netzwerk wie dieser Computer, und „Aktualisieren“ drücken, oder ihre Adresse eingeben.",
    no_drive: "Keines angeschlossen: eines anschließen, um darauf zu senden.",
    address: "Adresse der Maschine",
    connect: "Verbinden",
    none_at: "Unter {} hat keine Maschine geantwortet.",
    wireless: "WLAN",
    usb_drive: "USB-Laufwerk",
    on_cable: "Maschine am USB-Kabel",
    free: "{} frei",
    eject: "Auswerfen",
    ejected: "{} kann jetzt abgezogen werden.",
    not_ejected: "{} konnte nicht ausgeworfen werden",
    designs: "Stickmuster",
    add: "Hinzufügen",
    add_files: "Dateien hinzufügen…",
    remove: "Entfernen",
    send_count: "{} senden",
    reading: "Wird gelesen…",
    sending: "Wird gesendet…",
    sent_as: "Gesendet als {}",
    sent: "Gesendet",
    choose_where: "Wählen, wohin gesendet wird.",
    no_designs: "Stickmuster zum Senden hinzufügen.",
    on_machine: "An der Maschine liegen sie bei den über das WLAN empfangenen Mustern.",
    on_drive: "Das Laufwerk vor dem Abziehen auswerfen.",
    larger_than_field: "Größer, als die Maschine stickt: {}",
    off: "Die Maschine nimmt keine Stickmuster über das Netzwerk an: in ihren WLAN-Einstellungen einschalten.",
    too_large: "Die Datei hat {size}; die Maschine nimmt höchstens {most}.",
    no_room: "Die Datei hat {size}; im Speicher der Maschine sind {free} frei. Stickmuster an der Maschine löschen.",
    not_read: "Die Maschine liest über das Netzwerk keine .{}-Dateien.",
    unreached: "Die Maschine hat nicht geantwortet.",
    refused: "Die Maschine hat die Datei abgelehnt ({}).",
    not_written: "Auf das Laufwerk konnte nicht geschrieben werden: {}",
    unplugged: "Das Laufwerk ist nicht mehr angeschlossen.",
    units: ["KB", "MB", "GB"],
};

pub const SPANISH: SendWords = SendWords {
    title: "Enviar a la máquina",
    send: "Enviar",
    file_kind: "Archivo",
    send_to: "Enviar a",
    refresh: "Actualizar",
    looking: "Buscando máquinas en la red…",
    none_found: "No se encontró ninguna máquina en la red. Activa la red inalámbrica de la máquina, en la misma red que este ordenador, y pulsa Actualizar, o escribe su dirección.",
    no_drive: "Ninguna conectada: conecta una para enviar a ella.",
    address: "Dirección de la máquina",
    connect: "Conectar",
    none_at: "Ninguna máquina respondió en {}.",
    wireless: "Wi-Fi",
    usb_drive: "Unidad USB",
    on_cable: "Máquina con su cable USB",
    free: "{} libres",
    eject: "Expulsar",
    ejected: "{} ya se puede desconectar.",
    not_ejected: "No se pudo expulsar {}",
    designs: "Diseños",
    add: "Añadir",
    add_files: "Añadir archivos…",
    remove: "Quitar",
    send_count: "Enviar {}",
    reading: "Leyendo…",
    sending: "Enviando…",
    sent_as: "Enviado como {}",
    sent: "Enviado",
    choose_where: "Elige adónde enviar.",
    no_designs: "Añade los diseños que quieres enviar.",
    on_machine: "En la máquina, están con los diseños recibidos por la red inalámbrica.",
    on_drive: "Expulsa la unidad antes de desconectarla.",
    larger_than_field: "Más grande de lo que borda la máquina: {}",
    off: "La máquina no acepta diseños por la red: actívalo en sus ajustes de red inalámbrica.",
    too_large: "El archivo ocupa {size}; la máquina acepta {most} como máximo.",
    no_room: "El archivo ocupa {size}; la memoria de la máquina tiene {free} libres. Borra diseños en la máquina.",
    not_read: "La máquina no lee archivos .{} por la red.",
    unreached: "La máquina no respondió.",
    refused: "La máquina rechazó el archivo ({}).",
    not_written: "No se pudo escribir en la unidad: {}",
    unplugged: "La unidad ya no está conectada.",
    units: ["KB", "MB", "GB"],
};

pub const FRENCH: SendWords = SendWords {
    title: "Envoyer à la machine",
    send: "Envoyer",
    file_kind: "Fichier",
    send_to: "Envoyer vers",
    refresh: "Actualiser",
    looking: "Recherche de machines sur le réseau…",
    none_found: "Aucune machine trouvée sur le réseau. Activez le réseau sans fil de la machine, sur le même réseau que cet ordinateur, puis cliquez sur Actualiser, ou saisissez son adresse.",
    no_drive: "Aucun branché : branchez-en un pour y envoyer.",
    address: "Adresse de la machine",
    connect: "Connecter",
    none_at: "Aucune machine n'a répondu à l'adresse {}.",
    wireless: "Wi-Fi",
    usb_drive: "Lecteur USB",
    on_cable: "Machine sur son câble USB",
    free: "{} libres",
    eject: "Éjecter",
    ejected: "{} peut maintenant être débranché.",
    not_ejected: "Impossible d'éjecter {}",
    designs: "Dessins",
    add: "Ajouter",
    add_files: "Ajouter des fichiers…",
    remove: "Retirer",
    send_count: "Envoyer {}",
    reading: "Lecture…",
    sending: "Envoi…",
    sent_as: "Envoyé sous le nom {}",
    sent: "Envoyé",
    choose_where: "Choisissez où envoyer.",
    no_designs: "Ajoutez les dessins à envoyer.",
    on_machine: "Sur la machine, ils sont avec les motifs reçus par le réseau sans fil.",
    on_drive: "Éjectez le lecteur avant de le débrancher.",
    larger_than_field: "Plus grand que ce que la machine brode : {}",
    off: "La machine n'accepte pas les dessins par le réseau : activez-le dans ses réglages de réseau sans fil.",
    too_large: "Le fichier fait {size} ; la machine accepte {most} au plus.",
    no_room: "Le fichier fait {size} ; la mémoire de la machine a {free} libres. Supprimez des dessins sur la machine.",
    not_read: "La machine ne lit pas les fichiers .{} par le réseau.",
    unreached: "La machine n'a pas répondu.",
    refused: "La machine a refusé le fichier ({}).",
    not_written: "Impossible d'écrire sur le lecteur : {}",
    unplugged: "Le lecteur n'est plus branché.",
    units: ["Ko", "Mo", "Go"],
};

pub const ITALIAN: SendWords = SendWords {
    title: "Invia alla macchina",
    send: "Invia",
    file_kind: "File",
    send_to: "Invia a",
    refresh: "Aggiorna",
    looking: "Ricerca di macchine sulla rete…",
    none_found: "Nessuna macchina trovata sulla rete. Attiva la rete wireless della macchina, sulla stessa rete di questo computer, e premi Aggiorna, oppure scrivi il suo indirizzo.",
    no_drive: "Nessuna collegata: collegane una per inviare lì.",
    address: "Indirizzo della macchina",
    connect: "Connetti",
    none_at: "Nessuna macchina ha risposto a {}.",
    wireless: "Wi-Fi",
    usb_drive: "Unità USB",
    on_cable: "Macchina sul suo cavo USB",
    free: "{} liberi",
    eject: "Espelli",
    ejected: "{} ora si può scollegare.",
    not_ejected: "Impossibile espellere {}",
    designs: "Disegni",
    add: "Aggiungi",
    add_files: "Aggiungi file…",
    remove: "Rimuovi",
    send_count: "Invia {}",
    reading: "Lettura…",
    sending: "Invio…",
    sent_as: "Inviato come {}",
    sent: "Inviato",
    choose_where: "Scegli dove inviare.",
    no_designs: "Aggiungi i disegni da inviare.",
    on_machine: "Sulla macchina, sono con i ricami ricevuti dalla rete wireless.",
    on_drive: "Espelli l'unità prima di scollegarla.",
    larger_than_field: "Più grande di quanto la macchina ricama: {}",
    off: "La macchina non accetta disegni dalla rete: attivalo nelle sue impostazioni della rete wireless.",
    too_large: "Il file è di {size}; la macchina accetta al massimo {most}.",
    no_room: "Il file è di {size}; la memoria della macchina ha {free} liberi. Elimina dei disegni sulla macchina.",
    not_read: "La macchina non legge i file .{} dalla rete.",
    unreached: "La macchina non ha risposto.",
    refused: "La macchina ha rifiutato il file ({}).",
    not_written: "Impossibile scrivere sull'unità: {}",
    unplugged: "L'unità non è più collegata.",
    units: ["KB", "MB", "GB"],
};

pub const DUTCH: SendWords = SendWords {
    title: "Naar machine sturen",
    send: "Sturen",
    file_kind: "Bestand",
    send_to: "Sturen naar",
    refresh: "Vernieuwen",
    looking: "Machines op het netwerk zoeken…",
    none_found: "Geen machine gevonden op het netwerk. Zet het draadloze netwerk van de machine aan, op hetzelfde netwerk als deze computer, en klik op Vernieuwen, of typ het adres.",
    no_drive: "Geen aangesloten: sluit er een aan om ernaar te sturen.",
    address: "Adres van de machine",
    connect: "Verbinden",
    none_at: "Geen machine antwoordde op {}.",
    wireless: "Wifi",
    usb_drive: "USB-schijf",
    on_cable: "Machine aan de USB-kabel",
    free: "{} vrij",
    eject: "Uitwerpen",
    ejected: "{} kan nu worden losgekoppeld.",
    not_ejected: "{} kon niet worden uitgeworpen",
    designs: "Ontwerpen",
    add: "Toevoegen",
    add_files: "Bestanden toevoegen…",
    remove: "Verwijderen",
    send_count: "{} sturen",
    reading: "Lezen…",
    sending: "Sturen…",
    sent_as: "Gestuurd als {}",
    sent: "Gestuurd",
    choose_where: "Kies waarheen je wilt sturen.",
    no_designs: "Voeg de ontwerpen toe die je wilt sturen.",
    on_machine: "Op de machine staan ze bij de patronen die via het draadloze netwerk zijn ontvangen.",
    on_drive: "Werp de schijf uit voordat je hem loskoppelt.",
    larger_than_field: "Groter dan de machine borduurt: {}",
    off: "De machine neemt geen ontwerpen aan via het netwerk: zet dat aan in de instellingen voor het draadloze netwerk.",
    too_large: "Het bestand is {size}; de machine neemt hoogstens {most} aan.",
    no_room: "Het bestand is {size}; het geheugen van de machine heeft {free} vrij. Verwijder ontwerpen op de machine.",
    not_read: "De machine leest geen .{}-bestanden via het netwerk.",
    unreached: "De machine antwoordde niet.",
    refused: "De machine weigerde het bestand ({}).",
    not_written: "Kon niet naar de schijf schrijven: {}",
    unplugged: "De schijf is niet meer aangesloten.",
    units: ["KB", "MB", "GB"],
};

pub const POLISH: SendWords = SendWords {
    title: "Wyślij do maszyny",
    send: "Wyślij",
    file_kind: "Plik",
    send_to: "Wyślij do",
    refresh: "Odśwież",
    looking: "Szukanie maszyn w sieci…",
    none_found: "Nie znaleziono maszyny w sieci. Włącz sieć bezprzewodową maszyny, w tej samej sieci co ten komputer, i kliknij Odśwież albo wpisz jej adres.",
    no_drive: "Żaden nie jest podłączony: podłącz dysk, aby na niego wysłać.",
    address: "Adres maszyny",
    connect: "Połącz",
    none_at: "Żadna maszyna nie odpowiedziała pod adresem {}.",
    wireless: "Wi-Fi",
    usb_drive: "Dysk USB",
    on_cable: "Maszyna na kablu USB",
    free: "{} wolne",
    eject: "Wysuń",
    ejected: "{} można już odłączyć.",
    not_ejected: "Nie udało się wysunąć {}",
    designs: "Projekty",
    add: "Dodaj",
    add_files: "Dodaj pliki…",
    remove: "Usuń",
    send_count: "Wyślij {}",
    reading: "Odczytywanie…",
    sending: "Wysyłanie…",
    sent_as: "Wysłano jako {}",
    sent: "Wysłano",
    choose_where: "Wybierz, dokąd wysłać.",
    no_designs: "Dodaj projekty do wysłania.",
    on_machine: "Na maszynie są wśród wzorów odebranych przez sieć bezprzewodową.",
    on_drive: "Wysuń dysk przed odłączeniem.",
    larger_than_field: "Większy, niż haftuje maszyna: {}",
    off: "Maszyna nie przyjmuje projektów przez sieć: włącz to w jej ustawieniach sieci bezprzewodowej.",
    too_large: "Plik ma {size}; maszyna przyjmuje najwyżej {most}.",
    no_room: "Plik ma {size}; w pamięci maszyny jest {free} wolnego miejsca. Usuń projekty na maszynie.",
    not_read: "Maszyna nie odczytuje plików .{} przez sieć.",
    unreached: "Maszyna nie odpowiedziała.",
    refused: "Maszyna odrzuciła plik ({}).",
    not_written: "Nie udało się zapisać na dysku: {}",
    unplugged: "Dysk nie jest już podłączony.",
    units: ["KB", "MB", "GB"],
};

pub const TURKISH: SendWords = SendWords {
    title: "Makineye Gönder",
    send: "Gönder",
    file_kind: "Dosya",
    send_to: "Gönderilecek yer",
    refresh: "Yenile",
    looking: "Ağdaki makineler aranıyor…",
    none_found: "Ağda makine bulunamadı. Makinenin kablosuz ağını bu bilgisayarla aynı ağda açın ve Yenile düğmesine basın ya da adresini yazın.",
    no_drive: "Takılı sürücü yok: göndermek için bir tane takın.",
    address: "Makinenin adresi",
    connect: "Bağlan",
    none_at: "{} adresinde yanıt veren makine yok.",
    wireless: "Wi-Fi",
    usb_drive: "USB sürücü",
    on_cable: "USB kablosuyla bağlı makine",
    free: "{} boş",
    eject: "Çıkar",
    ejected: "{} artık çıkarılabilir.",
    not_ejected: "{} çıkarılamadı",
    designs: "Tasarımlar",
    add: "Ekle",
    add_files: "Dosya Ekle…",
    remove: "Kaldır",
    send_count: "{} gönder",
    reading: "Okunuyor…",
    sending: "Gönderiliyor…",
    sent_as: "{} adıyla gönderildi",
    sent: "Gönderildi",
    choose_where: "Nereye gönderileceğini seçin.",
    no_designs: "Gönderilecek tasarımları ekleyin.",
    on_machine: "Makinede, kablosuz ağ üzerinden alınan desenlerin arasındalar.",
    on_drive: "Sürücüyü çıkarmadan önce Çıkar düğmesine basın.",
    larger_than_field: "Makinenin işlediğinden büyük: {}",
    off: "Makine ağ üzerinden tasarım almıyor: bunu makinenin kablosuz ağ ayarlarından açın.",
    too_large: "Dosya {size}; makine en fazla {most} alıyor.",
    no_room: "Dosya {size}; makinenin belleğinde {free} boş yer var. Makinedeki tasarımları silin.",
    not_read: "Makine ağ üzerinden .{} dosyalarını okumuyor.",
    unreached: "Makine yanıt vermedi.",
    refused: "Makine dosyayı reddetti ({}).",
    not_written: "Sürücüye yazılamadı: {}",
    unplugged: "Sürücü artık takılı değil.",
    units: ["KB", "MB", "GB"],
};

pub const RUSSIAN: SendWords = SendWords {
    title: "Отправить на машину",
    send: "Отправить",
    file_kind: "Файл",
    send_to: "Куда отправить",
    refresh: "Обновить",
    looking: "Поиск машин в сети…",
    none_found: "Машины в сети не найдены. Включите на машине беспроводную сеть (LAN), ту же, к которой подключен этот компьютер, и нажмите «Обновить» или введите адрес машины.",
    no_drive: "Ничего не подключено: подключите накопитель, чтобы отправить на него.",
    address: "Адрес машины",
    connect: "Подключить",
    none_at: "По адресу {} машина не ответила.",
    wireless: "Wi-Fi",
    usb_drive: "USB-накопитель",
    on_cable: "Машина по USB-кабелю",
    free: "Свободно {}",
    eject: "Извлечь",
    ejected: "{} теперь можно отключить.",
    not_ejected: "Не удалось извлечь {}",
    designs: "Дизайны",
    add: "Добавить",
    add_files: "Добавить файлы…",
    remove: "Убрать",
    send_count: "Отправить {}",
    reading: "Чтение…",
    sending: "Отправка…",
    sent_as: "Отправлено как {}",
    sent: "Отправлено",
    choose_where: "Выберите, куда отправить.",
    no_designs: "Добавьте дизайны для отправки.",
    on_machine: "На машине они находятся среди узоров, полученных по беспроводной сети.",
    on_drive: "Перед отключением извлеките накопитель.",
    larger_than_field: "Больше поля вышивки машины: {}",
    off: "Машина не принимает дизайны по сети: включите это в ее настройках беспроводной сети.",
    too_large: "Размер файла {size}; машина принимает не больше {most}.",
    no_room: "Размер файла {size}; в памяти машины свободно {free}. Удалите дизайны на машине.",
    not_read: "Машина не читает файлы .{} по сети.",
    unreached: "Машина не ответила.",
    refused: "Машина отклонила файл ({}).",
    not_written: "Не удалось записать на накопитель: {}",
    unplugged: "Накопитель больше не подключен.",
    units: ["KB", "MB", "GB"],
};

pub const JAPANESE: SendWords = SendWords {
    title: "ミシンに送信",
    send: "送信",
    file_kind: "ファイル",
    send_to: "送信先",
    refresh: "更新",
    looking: "ネットワーク上のミシンを探しています…",
    none_found: "ネットワーク上にミシンが見つかりません。ミシンの無線LANを、このコンピューターと同じネットワークでオンにして「更新」を押すか、ミシンのアドレスを入力してください。",
    no_drive: "接続されていません。送信するには接続してください。",
    address: "ミシンのアドレス",
    connect: "接続",
    none_at: "{}でミシンが応答しませんでした。",
    wireless: "Wi-Fi",
    usb_drive: "USBメモリ",
    on_cable: "USBケーブル接続のミシン",
    free: "空き{}",
    eject: "取り出す",
    ejected: "{}を取り外せます。",
    not_ejected: "{}を取り出せませんでした",
    designs: "デザイン",
    add: "追加",
    add_files: "ファイルを追加…",
    remove: "削除",
    send_count: "{}を送信",
    reading: "読み込み中…",
    sending: "送信中…",
    sent_as: "{}として送信しました",
    sent: "送信済み",
    choose_where: "送信先を選択してください。",
    no_designs: "送信するデザインを追加してください。",
    on_machine: "ミシンでは、無線ネットワーク経由で受信した模様の中にあります。",
    on_drive: "取り外す前に、ドライブを取り出してください。",
    larger_than_field: "ミシンで縫える範囲を超えています：{}",
    off: "ミシンがネットワーク経由でデザインを受け付けていません。ミシンの無線LAN設定でオンにしてください。",
    too_large: "ファイルは{size}ですが、ミシンが受け取れるのは{most}までです。",
    no_room: "ファイルは{size}ですが、ミシンのメモリーの空きは{free}です。ミシン上のデザインを削除してください。",
    not_read: "このミシンは、ネットワーク経由では.{}ファイルを読み込めません。",
    unreached: "ミシンが応答しませんでした。",
    refused: "ミシンがファイルを拒否しました（{}）。",
    not_written: "ドライブに書き込めませんでした：{}",
    unplugged: "ドライブはもう接続されていません。",
    units: ["KB", "MB", "GB"],
};

pub const CHINESE: SendWords = SendWords {
    title: "发送到机器",
    send: "发送",
    file_kind: "文件",
    send_to: "发送到",
    refresh: "刷新",
    looking: "正在网络上查找机器…",
    none_found: "在网络上未找到机器。请开启机器的无线局域网，使其与这台电脑处于同一网络，然后点击“刷新”，或输入其地址。",
    no_drive: "未插入 U 盘：插入后即可发送到其中。",
    address: "机器地址",
    connect: "连接",
    none_at: "{} 处没有机器响应。",
    wireless: "Wi-Fi",
    usb_drive: "U 盘",
    on_cable: "通过 USB 线连接的机器",
    free: "{} 可用",
    eject: "弹出",
    ejected: "现在可以拔出 {} 了。",
    not_ejected: "无法弹出 {}",
    designs: "设计",
    add: "添加",
    add_files: "添加文件…",
    remove: "移除",
    send_count: "发送 {}",
    reading: "正在读取…",
    sending: "正在发送…",
    sent_as: "已发送为 {}",
    sent: "已发送",
    choose_where: "请选择发送位置。",
    no_designs: "请添加要发送的设计。",
    on_machine: "在机器上，它们与通过无线网络接收的花样放在一起。",
    on_drive: "拔出驱动器前请先将其弹出。",
    larger_than_field: "超出机器的可绣范围：{}",
    off: "机器未开启通过网络接收设计：请在其无线局域网设置中开启。",
    too_large: "文件大小为 {size}；机器最多接收 {most}。",
    no_room: "文件大小为 {size}；机器内存仅剩 {free}。请删除机器上的一些设计。",
    not_read: "机器不能通过网络读取 .{} 文件。",
    unreached: "机器没有响应。",
    refused: "机器拒绝了该文件（{}）。",
    not_written: "无法写入驱动器：{}",
    unplugged: "驱动器已被拔出。",
    units: ["KB", "MB", "GB"],
};

pub const KOREAN: SendWords = SendWords {
    title: "자수기로 보내기",
    send: "보내기",
    file_kind: "파일",
    send_to: "보낼 곳",
    refresh: "새로 고침",
    looking: "네트워크에서 자수기를 찾는 중…",
    none_found: "네트워크에서 자수기를 찾지 못했습니다. 자수기의 무선 LAN을 이 컴퓨터와 같은 네트워크에서 켜고 새로 고침을 누르거나 주소를 입력하세요.",
    no_drive: "연결된 드라이브가 없습니다. 드라이브를 꽂으면 보낼 수 있습니다.",
    address: "자수기 주소",
    connect: "연결",
    none_at: "{}에서 응답하는 자수기가 없습니다.",
    wireless: "Wi-Fi",
    usb_drive: "USB 드라이브",
    on_cable: "USB 케이블로 연결된 자수기",
    free: "{} 남음",
    eject: "꺼내기",
    ejected: "이제 {} 드라이브를 뽑아도 됩니다.",
    not_ejected: "{} 드라이브를 꺼낼 수 없습니다",
    designs: "디자인",
    add: "추가",
    add_files: "파일 추가…",
    remove: "제거",
    send_count: "{} 보내기",
    reading: "읽는 중…",
    sending: "보내는 중…",
    sent_as: "보낸 파일: {}",
    sent: "보냄",
    choose_where: "보낼 곳을 선택하세요.",
    no_designs: "보낼 디자인을 추가하세요.",
    on_machine: "자수기에서는 무선 네트워크로 받은 패턴과 함께 있습니다.",
    on_drive: "드라이브를 뽑기 전에 먼저 꺼내기를 하세요.",
    larger_than_field: "자수기의 자수 범위보다 큼: {}",
    off: "자수기가 네트워크로 디자인을 받지 않고 있습니다. 자수기의 무선 LAN 설정에서 켜세요.",
    too_large: "파일은 {size}이고 자수기는 최대 {most}까지 받습니다.",
    no_room: "파일은 {size}이고 자수기 메모리의 남은 공간은 {free}입니다. 자수기에서 디자인을 삭제하세요.",
    not_read: "자수기가 네트워크로는 .{} 파일을 읽지 않습니다.",
    unreached: "자수기가 응답하지 않았습니다.",
    refused: "자수기가 파일을 거부했습니다({}).",
    not_written: "드라이브에 쓸 수 없습니다: {}",
    unplugged: "드라이브가 더 이상 연결되어 있지 않습니다.",
    units: ["KB", "MB", "GB"],
};

impl SendWords {
    /// "No machine answered at 192.168.0.23."
    pub fn none_at(&self, address: &str) -> String {
        self.none_at.replace("{}", address)
    }

    /// "3.2 MB free", of an amount already said with its unit.
    pub fn free(&self, amount: &str) -> String {
        self.free.replace("{}", amount)
    }

    /// "STICK can be unplugged now."
    pub fn ejected(&self, drive: &str) -> String {
        self.ejected.replace("{}", drive)
    }

    /// "Couldn't eject STICK".
    pub fn not_ejected(&self, drive: &str) -> String {
        self.not_ejected.replace("{}", drive)
    }

    /// "Send 3 designs", of the designs already counted.
    pub fn send_count(&self, designs: &str) -> String {
        self.send_count.replace("{}", designs)
    }

    /// "Sent as 32769.PES".
    pub fn sent_as(&self, name: &str) -> String {
        self.sent_as.replace("{}", name)
    }

    /// "Larger than the machine sews: 160 × 260 mm".
    pub fn larger_than_field(&self, field: &str) -> String {
        self.larger_than_field.replace("{}", field)
    }

    /// "The file is 3.4 MB; the machine takes 3 MB at most."
    pub fn too_large(&self, size: &str, most: &str) -> String {
        self.too_large.replace("{size}", size).replace("{most}", most)
    }

    /// "The file is 3.4 MB; the machine's memory has 1.2 MB free. …"
    pub fn no_room(&self, size: &str, free: &str) -> String {
        self.no_room.replace("{size}", size).replace("{free}", free)
    }

    /// "The machine doesn't read .jef files over the network."
    pub fn not_read(&self, ending: &str) -> String {
        self.not_read.replace("{}", ending)
    }

    /// "The machine refused the file (500)."
    pub fn refused(&self, number: u16) -> String {
        self.refused.replace("{}", &number.to_string())
    }

    /// "Couldn't write to the drive: …"
    pub fn not_written(&self, why: &str) -> String {
        self.not_written.replace("{}", why)
    }
}

#[cfg(test)]
mod tests {
    use crate::words::Language;

    #[test]
    fn every_language_fills_in_what_its_words_of_sending_leave_room_for() {
        for language in Language::ALL {
            let said = &language.words().send;
            let has = |text: String, parts: &[&str]| {
                assert!(!text.contains(['{', '}']), "{language:?}: {text}");
                for part in parts {
                    assert!(text.contains(part), "{language:?}: {part} isn't in {text}");
                }
            };
            has(said.none_at("192.168.0.23"), &["192.168.0.23"]);
            has(said.free("3.2 MB"), &["3.2 MB"]);
            has(said.ejected("STICK"), &["STICK"]);
            has(said.not_ejected("STICK"), &["STICK"]);
            has(said.send_count("3 designs"), &["3 designs"]);
            has(said.sent_as("32769.PES"), &["32769.PES"]);
            has(said.larger_than_field("160 × 260 mm"), &["160 × 260 mm"]);
            has(said.too_large("3.4 MB", "3 MB"), &["3.4 MB", "3 MB"]);
            has(said.no_room("3.4 MB", "1.2 MB"), &["3.4 MB", "1.2 MB"]);
            has(said.not_read("jef"), &[".jef"]);
            has(said.refused(500), &["500"]);
            has(said.not_written("no room"), &["no room"]);
            // And what has nothing to fill in says something, with no
            // room left in it.
            for plain in [
                said.title,
                said.send,
                said.file_kind,
                said.send_to,
                said.refresh,
                said.looking,
                said.none_found,
                said.no_drive,
                said.address,
                said.connect,
                said.wireless,
                said.usb_drive,
                said.on_cable,
                said.eject,
                said.designs,
                said.add,
                said.add_files,
                said.remove,
                said.reading,
                said.sending,
                said.sent,
                said.choose_where,
                said.no_designs,
                said.on_machine,
                said.on_drive,
                said.off,
                said.unreached,
                said.unplugged,
            ] {
                assert!(!plain.trim().is_empty(), "{language:?}: nothing said");
                assert!(!plain.contains(['{', '}']), "{language:?}: {plain}");
            }
            assert!(said.units.iter().all(|unit| unit.len() == 2), "{language:?}");
        }
    }
}
