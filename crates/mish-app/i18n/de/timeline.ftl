# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count = { $n ->
        [one] { $n } Ebene
       *[other] { $n } Ebenen
    }

timeline-layer-name = Name der Ebene
timeline-type = Typ
timeline-search = Ebenen und Eigenschaften suchen
timeline-split-how = Wählen Sie eine Ebene, die über den aktuellen Frame läuft
timeline-snap-on = Einrasten an (Haupttaste halten, um frei zu ziehen)
timeline-snap-off = Einrasten aus (Haupttaste halten, um einzurasten)
timeline-waveform = Wellenform
timeline-work-area = Arbeitsbereich: Ziehen legt fest, was in der Vorschau läuft und gerendert wird
timeline-keyframes = { $n ->
        [one] ein Keyframe
       *[other] { $n } Keyframes
    }
timeline-hide-shy = Verborgene Ebenen in der Liste ausblenden
timeline-motion-blur = Bewegungsunschärfe für Ebenen, bei denen sie an ist
timeline-show-switches = Ebenenschalter zeigen
timeline-show-modes = Füllmethoden, Masken und übergeordnete Ebenen zeigen
timeline-show-times = Zeigen, wie lange jede Ebene zum Zeichnen braucht
profile-ms = { $n } ms
profile-cpu = Vorbereitung (Dekodieren, Text, Pfade): { $time }
profile-gpu = Zeichnen: { $time }
profile-total = Alle Ebenen, nichts aus dem Cache: { $time }
profile-error = Nicht gemessen: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Animieren: hier ein Keyframe setzen oder alle entfernen
timeline-graph-on = Diagrammeditor zeigen
timeline-graph-off = Ebenenbalken zeigen

graph-value = Wert
graph-speed = Geschwindigkeit
graph-fit = Einpassen
graph-fit-tip = Ausgewählte oder alle Keyframes in die Ansicht einpassen
graph-auto-height = Automatische Höhe
graph-auto-height-tip = Alle Kurven sichtbar halten (Scrollen verschiebt die Werte, mit Alt wird gezoomt)
graph-empty = Wählen Sie eine Eigenschaft oder eine Ebene mit Keyframes, um ihre Kurven zu sehen

null-default-name = Null { $n }

adjustment-default-name = Einstellungsebene { $n }

solid-default-name = Farbfläche { $n }
shape-default-name = Formebene { $n }
shape-numbered = { $name } { $n }
shape-group = Gruppe
shape-rectangle = Rechteck
shape-ellipse = Ellipse
shape-polygon = Polygon
shape-star = Stern
shape-path = Pfad
shape-fill = Füllung
shape-stroke = Kontur
shape-visible = Sichtbar
shape-corners = Form
shape-paint = Farbauftrag
shape-paint-color = Farbe
shape-paint-linear = Linearer Verlauf
shape-paint-radial = Radialer Verlauf
shape-rule = Überlappungen
shape-rule-non-zero = Gefüllt
shape-rule-even-odd = Jede zweite gefüllt
shape-cap = Enden
shape-cap-butt = Flach
shape-cap-round = Rund
shape-cap-square = Quadratisch
shape-join = Ecken
shape-join-miter = Gehrung
shape-join-round = Rund
shape-join-bevel = Abgeflacht
shape-width = Stärke
shape-width-even = Gleichmäßig
shape-width-taper = Verjüngt
shape-width-wave = In Wellen
shape-width-both = Verjüngt und in Wellen
shape-trim = Pfade trimmen
shape-trim-order = Pfade
shape-trim-each = Jeder für sich
shape-trim-row = Einer nach dem anderen
shape-repeat = Wiederholung
shape-copies = Kopien liegen
shape-copies-below = Unter dem Original
shape-copies-above = Über dem Original
shape-merge = Pfade zusammenfügen
shape-merge-mode = Ergebnis
shape-merge-add = Vereinigung
shape-merge-subtract = Erster ohne die anderen
shape-merge-intersect = Wo alle überlappen
shape-merge-exclude = Wo sie nicht überlappen
shape-merge-merge = Zusammen, wie sie sind
shape-offset = Pfade versetzen
shape-round-corners = Ecken abrunden
shape-zig-zag = Zickzack
shape-new-points = Neue Punkte
shape-new-corner = Ecken
shape-new-smooth = Glatt
shape-pucker = Zusammenziehen und aufblasen
shape-twist = Verdrehen
shape-wiggle-path = Pfade wackeln
shape-wiggle-transform = Transformation wackeln

mask-name = Maske
mask-new = Neue Maske
mask-mode = Maskenmodus
mask-inverted = Umgekehrt
mask-none = Keine
mask-add = Addieren
mask-subtract = Subtrahieren
mask-intersect = Schnittmenge
mask-lighten = Aufhellen
mask-darken = Abdunkeln
mask-difference = Differenz

part-rename = Umbenennen
part-up = Nach oben
part-down = Nach unten
part-top = Ganz nach oben
part-bottom = Ganz nach unten
part-add = Hinzufügen
part-closed = Geschlossener Pfad
part-corner = Ecke
part-smooth = Glatt
part-delete-vertices = Scheitelpunkte löschen

layer-solid = Farbfläche
layer-footage = Footage
layer-comp = Komposition
layer-null = Null
layer-shape = Form
layer-text = Text
layer-camera = Kamera
layer-light = Licht
layer-model = 3D-Modell

switch-video = Video
switch-sound = Ton
switch-solo = Solo: Nur diese Ebenen sind zu sehen und zu hören
switch-shy = Verborgen: Der Knopf oben blendet solche Ebenen in der Liste aus
switch-collapse = Falten: Ebenen darin behalten ihre Qualität und mischen sich mit denen außerhalb
switch-motion-blur = Bewegungsunschärfe
switch-adjustment = Einstellungsebene: verändert, was darunter liegt, statt es zu verdecken
switch-guide = Hilfsebene: hier sichtbar, nicht in Exporten
switch-lock = Sperren

stretch-title = Zeitdehnung
stretch-factor = Dehnungsfaktor
stretch-length = dauert { $n } s
stretch-hold = Bleibt an seinem Platz
stretch-hold-start = Der Anfang der Ebene
stretch-hold-now = Der aktuelle Frame
stretch-hold-end = Das Ende der Ebene
stretch-ok = Dehnen

precompose-default-name = Unterkomposition { $n }
precompose-title = Unterkomposition erstellen
precompose-what = Was in die neue Komposition kommt
precompose-layers = Die Ebenen mit allen Einstellungen
precompose-layers-hint = Keyframes, Füllmethoden und Masken kommen mit. Die neue Komposition hat Größe und Dauer dieser.
precompose-source = Nur die Quelle
precompose-source-hint = Für eine Ebene: Ihre Keyframes und Einstellungen bleiben hier. Die neue Komposition hat Größe und Dauer der Quelle.
precompose-open = Neue Komposition öffnen
precompose-ok = Erstellen

marker-comment = Kommentar
marker-length = Länge
marker-delete = Marke löschen

column-none = Keine
column-blend = Füllmethode
column-matte = Bewegte Maske
column-parent = Übergeordnet
column-source = Quelle ersetzen

source-none = Kein Footage und keine Kompositionen zur Auswahl

column-label = Etikett

blend-preserve = Transparenz darunter erhalten
blend-preserve-tip = Die Ebene ist nur zu sehen, wo die Ebenen darunter deckend sind

matte-alpha = Alpha
matte-luma = Luma
matte-inverted = Umgekehrt
matte-alpha-inverted = Alpha, umgekehrt
matte-luma-inverted = Luma, umgekehrt

label-none = Kein Etikett
label-red = Rot
label-orange = Orange
label-yellow = Gelb
label-green = Grün
label-teal = Türkis
label-blue = Blau
label-purple = Violett
label-pink = Rosa
label-select = Ebenen mit diesem Etikett auswählen

blend-normal = Normal
blend-dissolve = Streuen
blend-dancing-dissolve = Sprenkeln
blend-darken = Abdunkeln
blend-multiply = Multiplizieren
blend-color-burn = Farbig nachbelichten
blend-classic-color-burn = Farbig nachbelichten (klassisch)
blend-linear-burn = Linear nachbelichten
blend-darker-color = Dunklere Farbe
blend-add = Addieren
blend-lighten = Aufhellen
blend-screen = Negativ multiplizieren
blend-color-dodge = Farbig abwedeln
blend-classic-color-dodge = Farbig abwedeln (klassisch)
blend-linear-dodge = Linear abwedeln
blend-lighter-color = Hellere Farbe
blend-overlay = Ineinanderkopieren
blend-soft-light = Weiches Licht
blend-hard-light = Hartes Licht
blend-linear-light = Lineares Licht
blend-vivid-light = Strahlendes Licht
blend-pin-light = Lichtpunkt
blend-hard-mix = Hart mischen
blend-difference = Differenz
blend-classic-difference = Differenz (klassisch)
blend-exclusion = Ausschluss
blend-subtract = Subtrahieren
blend-divide = Dividieren
blend-hue = Farbton
blend-saturation = Sättigung
blend-color = Farbe
blend-luminosity = Luminanz
blend-stencil-alpha = Alphaschablone
blend-stencil-luma = Lumaschablone
blend-silhouette-alpha = Alphasilhouette
blend-silhouette-luma = Lumasilhouette
blend-alpha-add = Alpha addieren
blend-luminescent-premul = Leuchtend vormultipliziert
prop-animators = Animatoren
animator-add = Animator hinzufügen
animator-name = Animator
animator-on = Ein
animator-range = Bereich
animator-wiggle = Wackeln
animator-around = Drehen um
animator-per = Basierend auf
animator-letters = Buchstaben
animator-letters-only = Buchstaben ohne Leerzeichen
animator-words = Wörter
animator-lines = Zeilen
animator-shape = Form
animator-square = Rechteck
animator-ramp-up = Ansteigend
animator-ramp-down = Abfallend
animator-triangle = Dreieck
animator-round = Rund
animator-smooth = Weich
animator-together = Mit denen darüber
animator-min = Kleinerer Wert
animator-max = Größerer Wert
animator-ends = Grenzen in
animator-percent = Prozent
animator-counted = Buchstaben, Wörter, Zeilen
animator-order = Reihenfolge
animator-in-order = Wie gelesen
animator-by-lot = Zufällig
animator-directions = Richtungen
animator-apart = Jede für sich
animator-alike = Gleich
animator-typewriter = Schreibmaschine
animator-fade-letters = Einblenden nach Buchstaben
animator-fade-words = Einblenden nach Wörtern
animator-fade-random = Zufällig einblenden
animator-rise-letters = Aufsteigen nach Buchstaben
animator-rise-lines = Aufsteigen nach Zeilen
animator-grow = Wachsen
animator-spin-in = Hineindrehen
animator-gather = Zusammenfinden
animator-wave = Welle
animator-shake = Zittern
prop-more-stroke = Zusätzliche Kontur
prop-range-start = Anfang
prop-range-end = Ende
prop-range-offset = Versatz
prop-range-from = Erster
prop-range-to = Letzter
prop-range-shift = Verschiebung
prop-range-amount = Stärke
prop-range-smoothness = Glättung
prop-range-ease-high = Abbremsen oben
prop-range-ease-low = Abbremsen unten
prop-wiggle-most = Höchstens
prop-wiggle-least = Mindestens
