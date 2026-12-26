# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Unbenannt

menu-file = Datei
menu-edit = Bearbeiten
menu-tools = Werkzeuge
menu-comp = Komposition
menu-layer = Ebene
menu-switches = Schalter
menu-layer-time = Zeit
menu-anim = Animation
menu-view = Ansicht
menu-time = Zeit
menu-window = Fenster
menu-workspace = Arbeitsbereich
menu-help = Hilfe

a11y-stopwatch = { $name } animieren
a11y-expression = Ausdruck von { $name }
a11y-expression-value = { $name } aus dem Ausdruck: { $value }
a11y-rename = Neuer Name für { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marke bei Frame { $frame }
a11y-expand = Eigenschaften von { $name } zeigen
a11y-keyframe = Keyframe von { $name } bei Frame { $frame }
a11y-handle-in = Eingehender Griff von { $name } bei Frame { $frame }
a11y-handle-out = Ausgehender Griff von { $name } bei Frame { $frame }
a11y-resize = Größe von { $name } ändern ({ $where })
a11y-resize-box = Textrahmen von { $name } ({ $where })
a11y-write-text = Text in der Ansicht
a11y-rotate = { $name } drehen ({ $where })
a11y-path-key = Pfad-Keyframe von { $name } bei Frame { $frame }
a11y-tangent-in = Eingehende Tangente von { $name } bei Frame { $frame }
a11y-tangent-out = Ausgehende Tangente von { $name } bei Frame { $frame }
a11y-vertex = Scheitelpunkt { $n } von { $name }
a11y-vertex-in = Eingehende Tangente am Scheitelpunkt { $n } von { $name }
a11y-vertex-soft = Weichheit am Scheitelpunkt { $n } von { $name }
a11y-vertex-out = Ausgehende Tangente am Scheitelpunkt { $n } von { $name }

tip-unsaved = Nicht gespeicherte Änderungen

status-recovered = { $n ->
        [one] { $n } nicht gespeicherte Änderung
       *[other] { $n } nicht gespeicherte Änderungen
    } aus dem Protokoll wiederhergestellt{ $skipped ->
        [0] {""}
       *[other] {" "}({ $skipped } nicht anwendbar)
    }
status-undone = Rückgängig gemacht: { $what }
status-redone = Wiederholt: { $what }
status-saved = { $path } gespeichert
status-save-failed = Speichern nicht möglich: { $why }
status-saving = { $path } wird gespeichert…
status-save-in-use = Nicht gespeichert: { $path } ist in einem anderen Fenster geöffnet
status-journal-failed = Absturzprotokoll nicht verfügbar: { $why }
status-software-gpu = Software-Rendering, keine Grafikkarte gefunden · { $adapter }
status-no-gpu = Kein Grafikkarten-Renderer
status-no-sound = Wiedergabe ohne Ton: { $why }
status-no-media = Footage kann nicht gezeigt werden: Das Medien-Hilfsprogramm fehlt
status-version = v{ $version }  pre-alpha
status-opening = { $path } wird geöffnet…
status-new-shape-layer = Neue Formebene: Zeichnen Sie darauf mit den Werkzeugen neben dem Bild oder fügen Sie Formen in der Zeitleiste hinzu
status-open-failed = { $path } konnte nicht geöffnet werden: { $why }
status-nothing-to-paste = Diese Keyframes passen nicht: Wählen Sie eine nicht gesperrte Ebene mit derselben Eigenschaft
status-all-locked = Nichts geändert: Die ausgewählten Ebenen sind gesperrt
status-nothing-to-split = Wählen Sie eine Ebene, die über den aktuellen Frame läuft, und teilen Sie sie
status-baking = Keyframes werden berechnet…
status-bake-changed = Das Projekt wurde inzwischen geändert, daher gibt es keine Keyframes: Versuchen Sie es erneut
status-bake-failed = Keine Keyframes erstellt: { $why }
status-looking = Suche nach Dateien zum Importieren…
status-nothing-to-import = Nichts zu importieren: keine Video-, Bild- oder Audiodateien
status-items-deleted = { $n ->
        [one] { $n } Element
       *[other] { $n } Elemente
    } gelöscht. Rückgängig holt alles zurück
status-importing = { $n ->
        [one] Eine Datei wird
       *[other] { $n } Dateien werden
    } gelesen…
status-imported = { $n ->
        [one] Eine Datei
       *[other] { $n } Dateien
    } importiert
status-import-failed = { $n ->
        [one] Eine Datei konnte
       *[other] { $n } Dateien konnten
    } nicht importiert werden: { $why }

drop-hint = Ablegen, um zu importieren oder ein Projekt zu öffnen

button-close = Schließen
button-cancel = Abbrechen
button-ok = OK
button-save = Speichern
button-replace = Ersetzen

size-kb = { $n } KB

ago-now = gerade eben
ago-minutes = vor { $n } Min.
ago-hours = vor { $n } Std.
ago-days = { $n ->
        [one] vor einem Tag
       *[other] vor { $n } Tagen
    }

dialog-open-title = Projekt öffnen
dialog-save-title = Projekt speichern
dialog-import-title = Dateien importieren
dialog-import-folder-title = Ordner importieren
dialog-export-title = Komposition exportieren
dialog-filter-project = MISH-Projekt
dialog-filter-media = Video-, Bild- und Audiodateien
dialog-filter-all = Alle Dateien

unit-seconds = {" "}s

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Quadrat
size-vertical = Hochformat 9:16
size-4-5 = Porträt 4:5
size-custom = Eigene

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = Datei wählen
dialog-find-title = Wo nach den fehlenden Dateien gesucht wird
dialog-table-title = LUT wählen
dialog-filter-table = LUT-Dateien
dialog-collect-title = Wohin der Ordner mit dem Projekt soll

status-replaced = Datei ersetzt
status-finding = Suche nach fehlenden Dateien…
status-found = { $n } von { $all } fehlenden Dateien gefunden
status-collecting = Dateien werden kopiert: { $percent } %
status-collected = { $n ->
        [one] { $n } Datei
       *[other] { $n } Dateien
    } kopiert, { $size }: { $path }
status-collect-missing = { $n ->
        [one] { $n } Datei wurde
       *[other] { $n } Dateien wurden
    } nicht gefunden
status-collect-stopped = Kopieren angehalten, der neue Ordner wurde entfernt
status-collect-failed = Das Projekt wurde nicht gesammelt: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = Datei oder Ordner nicht gefunden
why-denied = Zugriff verweigert
why-disk-full = auf dem Datenträger ist kein Platz mehr
why-read-only = der Datenträger ist schreibgeschützt
why-damaged = das ist kein MISH-Projekt, oder die Datei ist beschädigt ({ $detail })
why-newer = es wurde mit einer neueren Version von MISH Effects gespeichert
why-too-large = die Datei ist zu groß
why-no-device = kein Gerät für die Tonausgabe
why-device-rate = das Audiogerät läuft mit { $rate } Hz, das wird nicht unterstützt
why-helper-missing = der Programmteil, der Medien liest, fehlt; installieren Sie das Programm neu
why-helper-other = der Programmteil, der Medien liest, hat eine andere Version; installieren Sie das Programm neu
why-helper-stopped = das Lesen der Medien brach unerwartet ab
why-file-crashes = der Decoder stürzt an dieser Datei ab, sie wird übersprungen
why-too-slow = das Lesen dauerte länger als { $secs } s
why-unsupported = das Format wird nicht unterstützt, oder die Datei ist beschädigt
why-picture-too-large = { $w } × { $h } ist mehr, als die Grafikkarte zeichnen kann
why-too-deep = die Kompositionen sind zu tief verschachtelt
why-too-many-layers = das Bild hat zu viele Ebenen
status-no-letters = Hier gibt es keine Buchstaben, aus denen Formen werden können
text-shapes-name = { $name }, Umrisse
