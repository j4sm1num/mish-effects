# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Senza titolo

menu-file = File
menu-edit = Modifica
menu-tools = Strumenti
menu-comp = Composizione
menu-layer = Livello
menu-switches = Interruttori
menu-layer-time = Tempo
menu-anim = Animazione
menu-view = Vista
menu-time = Tempo
menu-window = Finestra
menu-workspace = Area di lavoro
menu-help = Aiuto
menu-select-keys = Seleziona fotogrammi chiave

a11y-stopwatch = Anima { $name }
a11y-expression = Espressione di { $name }
a11y-expression-value = { $name } dalla sua espressione: { $value }
a11y-rename = Nuovo nome di { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marcatore al fotogramma { $frame }
a11y-expand = Mostra le proprietà di { $name }
a11y-keyframe = Fotogramma chiave di { $name } al fotogramma { $frame }
a11y-key-before = Fotogramma chiave precedente di { $name }
a11y-key-here = Fotogramma chiave di { $name } qui
a11y-key-after = Fotogramma chiave successivo di { $name }
a11y-handle-in = Maniglia in entrata di { $name } al fotogramma { $frame }
a11y-handle-out = Maniglia in uscita di { $name } al fotogramma { $frame }
a11y-resize = Ridimensiona { $name } ({ $where })
a11y-resize-box = Riquadro di testo di { $name } ({ $where })
a11y-write-text = Testo nel visore
a11y-rotate = Ruota { $name } ({ $where })
a11y-path-key = Fotogramma chiave della traiettoria di { $name } al fotogramma { $frame }
a11y-tangent-in = Tangente in entrata di { $name } al fotogramma { $frame }
a11y-tangent-out = Tangente in uscita di { $name } al fotogramma { $frame }
a11y-vertex = Vertice { $n } di { $name }
a11y-vertex-in = Tangente in entrata del vertice { $n } di { $name }
a11y-vertex-soft = Morbidezza al vertice { $n } di { $name }
a11y-vertex-out = Tangente in uscita del vertice { $n } di { $name }

tip-unsaved = Modifiche non salvate

status-recovered = { $n ->
        [one] Recuperata { $n } modifica non salvata
       *[other] Recuperate { $n } modifiche non salvate
    } dal registro{ $skipped ->
        [0] {""}
       *[other] {" "}(impossibile applicarne { $skipped })
    }
status-undone = Annullato: { $what }
status-redone = Ripetuto: { $what }
status-saved = Salvato { $path }
status-save-failed = Impossibile salvare: { $why }
status-saving = Salvataggio di { $path }…
status-save-in-use = Non salvato: { $path } è aperto in un’altra finestra
status-journal-failed = Registro di recupero non disponibile: { $why }
status-software-gpu = Rendering software, nessuna GPU trovata · { $adapter }
status-no-gpu = Nessun motore di rendering GPU
status-no-sound = Riproduzione senza audio: { $why }
status-no-media = Impossibile mostrare il metraggio: manca l’assistente multimediale
status-version = v{ $version }  alpha
status-opening = Apertura di { $path }…
status-new-shape-layer = Nuovo livello forma: disegnaci sopra con gli strumenti accanto all’immagine, oppure aggiungi forme nella timeline
status-open-failed = Impossibile aprire { $path }: { $why }
status-nothing-to-paste = Questi fotogrammi chiave non sono adatti: seleziona un livello non bloccato con la stessa proprietà
status-all-locked = Nessuna modifica: i livelli selezionati sono bloccati
status-nothing-to-split = Seleziona un livello che attraversa il fotogramma corrente, poi dividilo
status-baking = Calcolo dei fotogrammi chiave…
status-lottie = Scrittura dell’animazione…
status-lottie-done = Scritto: { $name }, { $size } KB
status-lottie-failed = Impossibile scrivere l’animazione: { $why }
status-bake-changed = Nel frattempo il progetto è cambiato e non sono stati creati fotogrammi chiave: riprova
status-bake-failed = Nessun fotogramma chiave creato: { $why }
status-looking = Ricerca di file da importare…
status-nothing-to-import = Niente da importare: nessun file video, immagine o audio
status-items-deleted = { $n ->
        [one] { $n } elemento eliminato
       *[other] { $n } elementi eliminati
    }. Annulla per recuperarli
status-deleted = Eliminato: { $names }. Annulla per recuperare tutto
status-importing = { $n ->
        [one] Lettura di un file
       *[other] Lettura di { $n } file
    }…
status-imported = { $n ->
        [one] Importato un file
       *[other] Importati { $n } file
    }
status-imported-sounds = Ci sono più tracce audio: quali si sentono si sceglie in «{ $where }»
status-imported-film = Nei campi è stata trovata una pellicola ed è stata ricostruita; si cambia in «{ $where }»
status-imported-layers = Il file ha più livelli: quale si vede si sceglie in «{ $where }»
status-imported-multiplied = I colori sembrano premoltiplicati; si cambia in «{ $where }»
status-import-failed = { $n ->
        [one] Impossibile importare un file
       *[other] Impossibile importare { $n } file
    }: { $why }

drop-hint = Rilascia per importare o per aprire un progetto

button-close = Chiudi
button-cancel = Annulla
button-ok = OK
button-save = Salva
button-replace = Sostituisci

size-kb = { $n } KB

ago-now = proprio ora
ago-minutes = { $n } min fa
ago-hours = { $n } h fa
ago-days = { $n ->
        [one] un giorno fa
       *[other] { $n } giorni fa
    }

dialog-open-title = Apri un progetto
dialog-save-title = Salva il progetto
dialog-import-title = Importa file
dialog-import-folder-title = Importa una cartella
dialog-export-title = Esporta la composizione
dialog-filter-project = Progetto MISH
dialog-filter-media = File video, immagine e audio
dialog-filter-picture = Immagini
dialog-filter-all = Tutti i file

unit-seconds = {" "}s

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Quadrato
size-vertical = Verticale 9:16
size-4-5 = Ritratto 4:5
size-custom = Personalizzato

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = Scegli un file
dialog-find-title = Dove cercare i file mancanti
dialog-table-title = Scegli una LUT
dialog-filter-table = File LUT
dialog-collect-title = Dove mettere la cartella con il progetto

status-replaced = File sostituito
status-finding = Ricerca dei file mancanti…
status-found = Trovati { $n } di { $all } file mancanti
status-collecting = Copia dei file: { $percent } %
status-collected = { $n ->
        [one] Copiato { $n } file
       *[other] Copiati { $n } file
    }, { $size }: { $path }
status-collect-missing = { $n ->
        [one] { $n } file non è stato trovato
       *[other] { $n } file non sono stati trovati
    }
status-collect-stopped = Copia interrotta, la nuova cartella è stata rimossa
status-proxy = Creazione dei proxy: { $percent } %
status-proxy-more = in attesa: { $n }
status-proxy-made = { $name } viene ora mostrato dal proxy. Il rendering parte dal file stesso
status-proxy-lost = Fotogrammi non leggibili: { $n }
status-proxy-stopped = Creazione dei proxy interrotta, quello incompleto è stato rimosso
status-proxy-failed = Impossibile creare il proxy di { $name }: { $why }
status-collect-failed = Il progetto non è stato raccolto: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = file o cartella non trovati
why-denied = accesso negato
why-disk-full = non c’è più spazio sul disco
why-read-only = il disco è di sola lettura
why-damaged = non è un progetto MISH oppure è danneggiato ({ $detail })
why-newer = è stato salvato con una versione più recente di MISH Effects
why-too-large = il file è troppo grande
why-no-device = nessun dispositivo di uscita audio
why-device-rate = il dispositivo audio funziona a { $rate } Hz, frequenza non supportata
why-helper-missing = manca la parte del programma che legge i file multimediali; reinstalla il programma
why-helper-other = la parte del programma che legge i file multimediali è di un’altra versione; reinstalla il programma
why-helper-stopped = la lettura dei file multimediali si è interrotta inaspettatamente
why-file-crashes = il decodificatore si blocca su questo file, che viene ignorato
why-too-slow = la lettura ha richiesto più di { $secs } s
why-unsupported = il formato non è supportato oppure il file è danneggiato
why-drawing-large = il disegno supera { $n } MB
why-drawing-packed = è un SVG compresso; decomprimilo prima
why-drawing-damaged = non è un file SVG oppure è danneggiato ({ $why })
why-drawing-no-size = il disegno non ha dimensioni
why-drawing-wide = il disegno supera { $n } pixel di lato
why-drawing-shapes = il disegno ha più di { $n } forme
why-drawing-empty = non c’è nulla al suo interno che le forme possano contenere
why-drawing-pdf = non è un file PDF oppure è danneggiato ({ $why })
why-drawing-locked = il file è protetto da una password
why-drawing-postscript = il file non contiene un PDF; salvalo di nuovo con contenuto PDF
why-drawing-slow = la lettura della pagina richiede troppo tempo
why-drawing-layers = il file ha più di { $n } livelli
why-drawing-psd = non è un file PSD, oppure è danneggiato ({ $why })
why-drawing-lottie = non è un’animazione Lottie, oppure è danneggiata ({ $why })
why-picture-too-large = { $w } × { $h } è più di quanto la scheda grafica possa disegnare
why-too-deep = le composizioni sono annidate troppo in profondità
why-too-many-layers = ci sono troppi livelli nel fotogramma
why-no-comp = la composizione non è più nel progetto
why-kept = { $why }; il risultato è in { $file }
status-no-letters = Qui non ci sono lettere
text-shapes-name = { $name }, contorni
text-masks-name = { $name }, maschere
status-masks-plain = Le maschere hanno un solo colore: mancano i contorni delle lettere, altri colori o le maschere del testo

hint-select = Clic: scegli un livello. Trascina: spostalo. Clic destro: cosa puoi farne
hint-pen = Clic: angolo. Trascina: punto morbido. Clic sul primo punto: chiudi il tracciato
hint-pick = Clic: prendi il colore da lì. Esc: lascia tutto com’era
hint-pick-objects = Clic: aggiungi o togli l’oggetto. Esc: termina la scelta
hint-figure = Trascina per disegnare. Su un livello scelto con immagine diventa una maschera
hint-text = Clic: riga di testo, o dentro una che c’è già. Trascina: riquadro di testo
hint-ruler = Clic o trascina: vai a un altro momento. Shift: aggancia a fotogrammi chiave e marcatori
hint-bar = Trascina: sposta il livello nel tempo. Trascina un’estremità: accorcialo, con Alt: dilatalo con i suoi fotogrammi chiave. Shift: aggancia a fotogrammi chiave e marcatori
hint-key = Trascina: sposta. Shift: aggancia ad altri fotogrammi chiave. Alt: allunga quelli scelti. Ctrl o Cmd: lascia una copia. Clic destro: altro
hint-ground = Trascina: scegli i fotogrammi chiave in un riquadro. Shift: aggiungili a quelli scelti
hint-property = Clic: scegli. Doppio clic: scegli i suoi fotogrammi chiave
hint-row = Clic: scegli. Trascina: cambia l’ordine. Doppio clic: nome. Clic destro: altro
hint-navigator = Trascina: sposta la parte visibile
hint-number = Trascina di lato: cambia il numero. Clic: scrivilo
hint-comp = Clic: apri. Clic destro: altro
hint-footage = Doppio clic: aggiungi alla composizione. Clic destro: altro
