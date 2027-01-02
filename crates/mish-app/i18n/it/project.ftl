# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = Salvare le modifiche a { $name }?
unsaved-body = Le modifiche andranno perse se non le salvi.
unsaved-save = Salva
unsaved-discard = Non salvare

copy-name = { $name } (copia)

in-use-title = { $name } è aperto in un’altra finestra
in-use-body = Due finestre sovrascriverebbero il lavoro l’una dell’altra. Puoi aprire una copia dell’ultima versione salvata; il progetto resta com’è.
in-use-copy = Apri una copia

unsaved-found-title = Progetti mai salvati
unsaved-found-body = Il programma si è chiuso prima che questi progetti fossero salvati. Tutto ciò che vi è stato fatto è qui.
unsaved-found-open = Apri
unsaved-found-delete = Elimina
unsaved-found-sure = Eliminare per sempre?
unsaved-found-later = Più tardi

versions-title = Versioni precedenti
versions-body = Una versione si apre come copia e il progetto resta com’è. Salva la copia dove preferisci.
versions-none = Non ce ne sono ancora. Ne viene conservata una a ogni salvataggio e mentre lavori.
versions-open = Apri una copia

comp-title-new = Nuova composizione
comp-title-edit = Impostazioni composizione
comp-name = Nome
comp-size = Dimensioni
comp-width = Larghezza
comp-height = Altezza
comp-rate = Frequenza fotogrammi
comp-duration = Durata
comp-frames = { $n ->
        [one] { $n } fotogramma
       *[other] { $n } fotogrammi
    }
comp-background = Sfondo
comp-start = Primo fotogramma
comp-start-hint = ore:minuti:secondi:fotogrammi
comp-blur = Effetto movimento
comp-blur-on = Sfoca i livelli in cui è attivo
comp-blur-angle = Angolo otturatore
comp-blur-phase = Fase otturatore
comp-blur-samples = Campioni, almeno

project-settings-title = Impostazioni progetto
project-depth = Profondità colore
project-depth-8 = 8 bit
project-depth-16 = 16 bit
project-depth-32 = 32 bit
project-depth-8-note = Veloce, e sufficiente per quasi tutto.
project-depth-8-managed = Troppo grossolana per la luce lineare: le sfumature scure mostreranno gradini. Meglio 16 bit.
project-depth-16-note = Sfumature e bagliori uniformi. Occupa il doppio della memoria.
project-depth-32-note = Conserva ciò che è più chiaro del bianco. Occupa il quadruplo della memoria.
project-colour = Gestione del colore
project-colour-manage = Gestisci il colore (ACES 2.0)
project-colour-space = Spazio di lavoro del colore
project-colour-on-note = Ogni file viene convertito dal proprio spazio colore a questo e infine a quello dello schermo. I colori dei livelli vengono convertiti quando attivi o disattivi l’opzione.
project-colour-off-note = I colori sono mostrati come sono nei file.
project-mixing = Miscelazione
project-mixing-linear = Miscela i colori in luce lineare
project-mixing-note = Trasparenze, bagliori e sfocature si mescolano come la luce. Le composizioni fatte senza avranno un aspetto diverso.
project-mixing-managed = Sempre attiva con la gestione del colore.
comp-default-name = Composizione { $n }

project-open-comp = Apri
project-add-to-comp = Aggiungi alla composizione
project-comp-from-footage = Nuova composizione dal metraggio
project-rename = Rinomina
project-add = Aggiungi al progetto
project-search = Cerca
project-search-clear = Cancella la ricerca
project-nothing-found = Nessun risultato
project-folder-name = Nuova cartella
drawing-shape = Forma
drawing-clip = Ritaglio
drawing-picture = Immagine
drawing-pattern = Motivo
drawing-parts = parti
drawing-not-footage = questo file diventa una composizione con livelli e non può prendere il posto di un metraggio; importalo
drawing-missed-title = Non tutto è stato trasferito
drawing-missed-body = Qui i livelli non possono contenere tutto ciò che ha il file. Il resto è nella sua composizione.
drawing-missed-times = { $n ->
        [one] Una volta
       *[other] { $n } volte
    }.
drawing-missed-at = La prima in «{ $name }».
drawing-left-text = Il testo è arrivato come contorni: i livelli di testo lo avrebbero disposto diversamente
drawing-left-font = Un font manca su questo computer: il suo testo è arrivato come contorni in un altro
drawing-left-picture = Le immagini che non sono nel file o non si possono leggere sono state tralasciate
drawing-left-pattern = Ciò che è dipinto con un motivo di troppe parti è stato tralasciato
drawing-left-mask = Una maschera non si è potuta conservare, quindi si vede ciò che nascondeva
drawing-left-filter = I filtri che nessun effetto può ripetere qui sono stati tralasciati
drawing-left-light = Nel file alcuni colori si mescolano come luce e qui nel modo consueto, quindi differiscono un po’
drawing-left-group-opacity = Un gruppo trasparente è diventato più livelli, ciascuno trasparente per conto suo
drawing-left-group-blend = Un gruppo con un metodo di fusione è diventato più livelli, ciascuno fuso per conto suo
drawing-left-isolation = Ciò che era fuso solo all’interno del suo gruppo ora è fuso anche con ciò che sta sotto il gruppo
drawing-left-focal-point = Una sfumatura radiale con la luce fuori dal centro ora parte dal centro
drawing-left-spread = Una sfumatura che si ripete ora prosegue nel suo ultimo colore
drawing-left-stretched-line = Una sfumatura ovale su una traccia ora è rotonda
drawing-left-dashes = Di trattini di più lunghezze si ripetono solo il primo trattino e il primo spazio
drawing-left-clip = Non è stato possibile mantenere un ritaglio, quindi si vede ciò che tagliava via
drawing-left-pages = È arrivata solo la prima pagina
drawing-left-shading = Una sfumatura di un tipo che qui le forme non hanno è arrivata come immagine
drawing-left-knockout = Ciò che in un gruppo bucava quello che aveva sotto ora gli sta sopra
drawing-left-adjustment = I livelli che cambiano i colori di quelli sottostanti sono omessi
drawing-left-style = Gli stili di livello, come ombre e tracce, sono omessi
drawing-left-range = Qualcosa che si vedeva solo sulle parti scure o chiare ora si vede ovunque
drawing-left-through = Un gruppo i cui livelli si fondevano con ciò che sta sotto ora viene fuso per intero
drawing-left-inside = Il riempimento di un livello era attenuato in un modo che il suo metodo di fusione qui mostra diversamente
drawing-left-lettering = Il testo è arrivato come immagine: un livello di testo lo avrebbe composto diversamente
drawing-left-typeface = Un font non è su questo computer: il suo testo è arrivato come immagine
drawing-left-painted = Una forma o un riempimento di più colori è arrivato come immagine
drawing-left-unpainted = Un riempimento di cui il file non ha i pixel è omesso
drawing-left-unknown = Ciò che qui non si legge, come una camera o un suono, è stato tralasciato
drawing-left-expression = I valori calcolati dalle espressioni hanno solo i loro fotogrammi chiave
drawing-left-animator = Il testo che si muove lettera per lettera o lungo un tracciato è arrivato come testo semplice
drawing-left-depth = I livelli ruotati nello spazio sono piatti
drawing-left-skew = I livelli inclinati sono diritti
drawing-left-paint-blend = Riempimenti e tratti con un metodo di fusione proprio stanno semplicemente sopra gli altri
drawing-left-other-font = Un font manca su questo computer: il suo testo è composto in un altro
lottie-lost-title = L’animazione non contiene tutto
lottie-lost-body = Il formato non ha posto per una parte della composizione. Il resto è nel file.
lottie-lost-expression = Le espressioni che non si sono potute calcolare hanno solo i loro fotogrammi chiave
lottie-lost-space = Camere, luci e modelli sono omessi, e i livelli nello spazio sono piatti
lottie-lost-film = Filmati e sequenze di immagini sono omessi
lottie-lost-picture = Le immagini illeggibili, o che i lettori non sanno mostrare, sono omesse
lottie-lost-sound = Il suono è omesso
lottie-lost-effect = Gli effetti che i lettori non disegnano sono omessi
lottie-lost-adjustment = I livelli di regolazione sono omessi
lottie-lost-blending = I metodi di fusione che il formato non ha sono diventati normali
lottie-lost-feather = I bordi morbidi delle maschere sono diventati netti
lottie-lost-mask-mode = Le maschere unite in un modo che il formato non ha vengono sommate
lottie-lost-motion-blur = La sfocatura di movimento è omessa
lottie-lost-emoji = Le lettere che sono immagini, come le emoji, sono omesse
lottie-lost-forms = Qualcosa cambia forma troppo spesso: non ogni fotogramma ha la sua
project-sequences-title = Immagini numerate
project-sequences-body = { $n ->
        [one] Queste immagini sembrano i fotogrammi di un video.
       *[other] Queste immagini sembrano i fotogrammi di { $n } video.
    }
project-sequences-more = e altri { $n }
project-sequences-join = { $n ->
        [one] Importa come sequenza
       *[other] Importa come sequenze
    }
project-sequences-separate = Come immagini separate
project-delete-title = Eliminare { $n ->
        [one] { $n } elemento
       *[other] { $n } elementi
    }?
project-delete-body = { $n ->
        [one] { $n } livello mostra ciò che stai eliminando e verrà eliminato anch’esso.
       *[other] { $n } livelli mostrano ciò che stai eliminando e verranno eliminati anch’essi.
    } Annulla ripristina tutto.
project-delete-all = Elimina tutto

project-missing = { $n ->
        [one] { $n } file mancante
       *[other] { $n } file mancanti
    }
project-missing-find = Trova…
project-fonts-missing = { $n ->
        [one] { $n } font mancante
       *[other] { $n } font mancanti
    }
project-fonts-show = Mostra
project-file-missing = mancante
project-proxy = proxy
project-proxy-off = Usa l’originale

footage-title = Impostazioni metraggio
footage-many = { $n } file
footage-many-hint = Solo ciò che cambi qui vale per tutti
footage-rate-file = Dal file ({ $rate })
footage-rate-set = Imposta
footage-loops = Numero di riproduzioni
footage-sounds = Tracce audio
footage-sound-track = Traccia { $n }
footage-sound-mono = mono
footage-sound-stereo = stereo
footage-sound-channels = { $n } canali
footage-sound-unreadable = non leggibile
footage-sounds-heard = Tracce che si sentono: { $n } di { $all }
footage-layer = Livello del file
footage-layer-usual = L’immagine solita
footage-alpha = Trasparenza
footage-alpha-straight = Diretta
footage-alpha-premultiplied = Premoltiplicata
footage-alpha-ignore = Ignora
footage-fields = Video interlacciato
footage-fields-off = No
footage-fields-upper = Prima il campo superiore
footage-fields-lower = Prima il campo inferiore
footage-film = Pellicola nel video (pulldown)
footage-film-off = Lascia com’è
footage-film-from = Togli, inizia dal fotogramma { $n }
footage-pixels = Forma del pixel
footage-pixels-square = Quadrato
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC largo
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL largo
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Anamorfico
footage-colour = Spazio colore
footage-colour-project = Come il progetto
footage-proxy = Proxy
footage-proxy-none = Una copia più leggera con cui lavorare. Nessuna scelta
footage-proxy-choose = Scegli…
footage-proxy-remove = Rimuovi
