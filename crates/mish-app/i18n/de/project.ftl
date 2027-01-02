# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = Änderungen an { $name } speichern?
unsaved-body = Ihre Änderungen gehen verloren, wenn Sie sie nicht speichern.
unsaved-save = Speichern
unsaved-discard = Nicht speichern

copy-name = { $name } (Kopie)

in-use-title = { $name } ist in einem anderen Fenster geöffnet
in-use-body = Zwei Fenster würden sich gegenseitig überschreiben. Sie können eine Kopie des zuletzt gespeicherten Stands öffnen; das Projekt selbst bleibt, wie es ist.
in-use-copy = Kopie öffnen

unsaved-found-title = Nie gespeicherte Projekte
unsaved-found-body = Das Programm wurde beendet, bevor diese Projekte gespeichert waren. Alles, was darin gemacht wurde, ist hier.
unsaved-found-open = Öffnen
unsaved-found-delete = Löschen
unsaved-found-sure = Endgültig löschen?
unsaved-found-later = Später

versions-title = Frühere Versionen
versions-body = Eine Version öffnet sich als Kopie, und das Projekt bleibt, wie es ist. Speichern Sie die Kopie, wo Sie möchten.
versions-none = Es gibt noch keine. Eine wird bei jedem Speichern und während der Arbeit aufgehoben.
versions-open = Kopie öffnen

comp-title-new = Neue Komposition
comp-title-edit = Kompositionseinstellungen
comp-name = Name
comp-size = Größe
comp-width = Breite
comp-height = Höhe
comp-rate = Bildrate
comp-duration = Dauer
comp-frames = { $n ->
        [one] { $n } Frame
       *[other] { $n } Frames
    }
comp-background = Hintergrund
comp-start = Erster Frame
comp-start-hint = Stunden:Minuten:Sekunden:Frames
comp-blur = Bewegungsunschärfe
comp-blur-on = Ebenen weichzeichnen, bei denen sie eingeschaltet ist
comp-blur-angle = Verschlusswinkel
comp-blur-phase = Verschlussphase
comp-blur-samples = Samples, mindestens

project-settings-title = Projekteinstellungen
project-depth = Farbtiefe
project-depth-8 = 8 Bit
project-depth-16 = 16 Bit
project-depth-32 = 32 Bit
project-depth-8-note = Schnell und für die meisten Arbeiten genug.
project-depth-8-managed = Zu grob für lineares Licht: Dunkle Verläufe zeigen Stufen. 16 Bit sind besser.
project-depth-16-note = Glatte Verläufe und Leuchten. Braucht doppelt so viel Speicher.
project-depth-32-note = Behält, was heller als Weiß ist. Braucht viermal so viel Speicher.
project-colour = Farbmanagement
project-colour-manage = Farben verwalten (ACES 2.0)
project-colour-space = Arbeitsfarbraum
project-colour-on-note = Jede Datei wird aus ihrem Farbraum in diesen umgerechnet und am Ende in den des Bildschirms. Die Farben der Ebenen werden beim Ein- und Ausschalten umgerechnet.
project-colour-off-note = Farben werden so gezeigt, wie sie in den Dateien sind.
project-mixing = Mischen
project-mixing-linear = Farben in linearem Licht mischen
project-mixing-note = Transparenz, Leuchten und Unschärfe mischen sich wie Licht. Ohne dies erstellte Kompositionen sehen dann anders aus.
project-mixing-managed = Mit Farbmanagement ist das immer so.
comp-default-name = Komposition { $n }

project-open-comp = Öffnen
project-add-to-comp = Zur Komposition hinzufügen
project-comp-from-footage = Neue Komposition aus Footage
project-rename = Umbenennen
project-add = Zum Projekt hinzufügen
project-search = Suchen
project-search-clear = Suche leeren
project-nothing-found = Nichts gefunden
project-folder-name = Neuer Ordner
drawing-shape = Form
drawing-clip = Beschneidung
drawing-picture = Bild
drawing-pattern = Muster
drawing-parts = Teile
drawing-not-footage = diese Datei wird zu einer Komposition mit Ebenen und kann kein Footage ersetzen; importieren Sie sie
drawing-missed-title = Nicht alles wurde übernommen
drawing-missed-body = Ebenen können hier nicht alles aufnehmen, was die Datei enthält. Der Rest ist in ihrer Komposition.
drawing-missed-times = { $n ->
        [one] Einmal
       *[other] { $n }-mal
    }.
drawing-missed-at = Zuerst bei „{ $name }“.
drawing-left-text = Text kam als Umrisse an: Textebenen hätten ihn anders gesetzt
drawing-left-font = Eine Schrift fehlt auf diesem Computer: ihr Text kam als Umrisse in einer anderen an
drawing-left-picture = Bilder, die nicht in der Datei sind oder sich nicht lesen lassen, wurden ausgelassen
drawing-left-pattern = Was mit einem Muster aus zu vielen Teilen gefüllt ist, wurde ausgelassen
drawing-left-mask = Eine Maske konnte nicht erhalten werden, daher ist zu sehen, was sie verdeckt hat
drawing-left-filter = Filter, die kein Effekt hier nachbilden kann, wurden ausgelassen
drawing-left-light = In der Datei mischen sich Farben an einer Stelle als Licht, hier auf übliche Weise, daher weichen sie etwas ab
drawing-left-group-opacity = Eine transparente Gruppe wurde zu mehreren Ebenen, jede für sich transparent
drawing-left-group-blend = Eine Gruppe mit Füllmethode wurde zu mehreren Ebenen, jede für sich gemischt
drawing-left-isolation = Was nur innerhalb seiner Gruppe gemischt wurde, wird jetzt auch mit dem gemischt, was unter der Gruppe liegt
drawing-left-focal-point = Ein radialer Verlauf, dessen Licht neben der Mitte lag, beginnt jetzt in der Mitte
drawing-left-spread = Ein Verlauf, der sich wiederholt, läuft jetzt in seiner letzten Farbe weiter
drawing-left-stretched-line = Ein ovaler Verlauf auf einer Kontur ist jetzt rund
drawing-left-dashes = Von Strichen verschiedener Länge werden nur der erste Strich und die erste Lücke wiederholt
drawing-left-clip = Eine Beschneidung ließ sich nicht erhalten, daher ist zu sehen, was sie abgeschnitten hat
drawing-left-pages = Nur die erste Seite wurde übernommen
drawing-left-shading = Ein Verlauf einer Art, die Formen hier nicht kennen, kam als Bild
drawing-left-knockout = Was in einer Gruppe das Darunterliegende ausstanzte, liegt jetzt darüber
drawing-left-adjustment = Ebenen, die die Farben der darunterliegenden ändern, fehlen
drawing-left-style = Ebenenstile wie Schatten und Konturen fehlen
drawing-left-range = Etwas war nur über dunklen oder hellen Stellen zu sehen und ist jetzt überall zu sehen
drawing-left-through = Eine Gruppe, deren Ebenen sich mit dem darunter mischten, wird jetzt als Ganzes gemischt
drawing-left-inside = Die Füllung einer Ebene war so abgeschwächt, dass es mit ihrer Füllmethode hier anders aussieht
drawing-left-lettering = Text kam als Bild: eine Textebene hätte ihn anders gesetzt
drawing-left-typeface = Eine Schrift ist nicht auf diesem Computer: ihr Text kam als Bild
drawing-left-painted = Eine Form oder Füllung mit mehr als einer Farbe kam als Bild
drawing-left-unpainted = Eine Füllung, von der die Datei keine Pixel hat, fehlt
drawing-left-unknown = Was hier nicht gelesen wird, etwa Kameras oder Ton, wurde ausgelassen
drawing-left-expression = Werte aus Expressions haben nur ihre Keyframes
drawing-left-animator = Text, der sich Buchstabe für Buchstabe oder entlang eines Pfads bewegt, kam als einfacher Text an
drawing-left-depth = Im Raum gedrehte Ebenen liegen flach
drawing-left-skew = Geneigte Ebenen stehen gerade
drawing-left-paint-blend = Füllungen und Linien mit eigenem Mischmodus liegen einfach über den anderen
drawing-left-other-font = Eine Schrift fehlt auf diesem Computer: ihr Text ist in einer anderen gesetzt
lottie-lost-title = Die Animation enthält nicht alles
lottie-lost-body = Für einen Teil der Komposition hat das Format keinen Platz. Der Rest ist in der Datei.
lottie-lost-expression = Expressions, die sich nicht berechnen ließen, haben nur ihre Keyframes
lottie-lost-space = Kameras, Lichter und Modelle fehlen, und Ebenen im Raum liegen flach
lottie-lost-film = Filme und Bildsequenzen fehlen
lottie-lost-picture = Bilder, die sich nicht lesen lassen oder die Player nicht zeigen können, fehlen
lottie-lost-sound = Der Ton fehlt
lottie-lost-effect = Effekte, die Player nicht zeichnen, fehlen
lottie-lost-adjustment = Einstellungsebenen fehlen
lottie-lost-blending = Mischmodi, die das Format nicht hat, wurden normal
lottie-lost-feather = Weiche Maskenkanten wurden hart
lottie-lost-mask-mode = Masken, die auf eine dem Format fremde Art verbunden sind, werden addiert
lottie-lost-motion-blur = Bewegungsunschärfe fehlt
lottie-lost-emoji = Buchstaben, die Bilder sind, etwa Emojis, fehlen
lottie-lost-forms = Etwas ändert seine Form zu oft: nicht jedes Bild hat seine eigene
project-sequences-title = Nummerierte Bilder
project-sequences-body = { $n ->
        [one] Diese Bilder sehen aus wie die Frames eines Videos.
       *[other] Diese Bilder sehen aus wie die Frames von { $n } Videos.
    }
project-sequences-more = und { $n } weitere
project-sequences-join = { $n ->
        [one] Als Sequenz importieren
       *[other] Als Sequenzen importieren
    }
project-sequences-separate = Als einzelne Bilder
project-delete-title = { $n ->
        [one] { $n } Element
       *[other] { $n } Elemente
    } löschen?
project-delete-body = { $n ->
        [one] { $n } Ebene zeigt, was Sie löschen, und wird ebenfalls gelöscht.
       *[other] { $n } Ebenen zeigen, was Sie löschen, und werden ebenfalls gelöscht.
    } Rückgängig holt alles zurück.
project-delete-all = Alle löschen

project-missing = { $n ->
        [one] { $n } Datei fehlt
       *[other] { $n } Dateien fehlen
    }
project-missing-find = Suchen…
project-fonts-missing = { $n ->
        [one] { $n } Schrift fehlt
       *[other] { $n } Schriften fehlen
    }
project-fonts-show = Zeigen
project-file-missing = fehlt
project-proxy = Proxy
project-proxy-off = Original verwenden

footage-title = Footage-Einstellungen
footage-many = { $n } Dateien
footage-many-hint = Nur was Sie hier ändern, gilt für alle
footage-rate-file = Aus der Datei ({ $rate })
footage-rate-set = Festlegen
footage-loops = Anzahl der Durchläufe
footage-sounds = Tonspuren
footage-sound-track = Spur { $n }
footage-sound-mono = Mono
footage-sound-stereo = Stereo
footage-sound-channels = { $n } Kanäle
footage-sound-unreadable = nicht lesbar
footage-sounds-heard = Hörbare Tonspuren: { $n } von { $all }
footage-layer = Ebene der Datei
footage-layer-usual = Das übliche Bild
footage-alpha = Transparenz
footage-alpha-straight = Direkt
footage-alpha-premultiplied = Vormultipliziert
footage-alpha-ignore = Ignorieren
footage-fields = Video mit Zeilensprung
footage-fields-off = Nein
footage-fields-upper = Oberes Halbbild zuerst
footage-fields-lower = Unteres Halbbild zuerst
footage-film = Film im Video (Pulldown)
footage-film-off = So lassen
footage-film-from = Entfernen, beginnt mit Bild { $n }
footage-pixels = Pixelform
footage-pixels-square = Quadratisch
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC breit
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL breit
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Anamorph
footage-colour = Farbraum
footage-colour-project = Wie das Projekt
footage-proxy = Proxy
footage-proxy-none = Eine leichtere Kopie zum Arbeiten. Keine gewählt
footage-proxy-choose = Wählen…
footage-proxy-remove = Entfernen
