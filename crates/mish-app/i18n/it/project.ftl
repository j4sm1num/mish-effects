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
comp-blur-samples = Campioni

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
footage-alpha = Trasparenza
footage-alpha-straight = Diretta
footage-alpha-premultiplied = Premoltiplicata
footage-alpha-ignore = Ignora
footage-fields = Video interlacciato
footage-fields-off = No
footage-fields-upper = Prima il campo superiore
footage-fields-lower = Prima il campo inferiore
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
