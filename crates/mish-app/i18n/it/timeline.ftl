# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count = { $n ->
        [one] { $n } livello
       *[other] { $n } livelli
    }

timeline-layer-name = Nome del livello
timeline-type = Tipo
timeline-search = Cerca livelli e proprietà
timeline-split-how = Seleziona un livello che attraversa il fotogramma corrente
timeline-snap-on = Aggancio attivo (tieni premuto il tasto principale per trascinare liberamente)
timeline-snap-off = Aggancio disattivato (tieni premuto il tasto principale per agganciare)
timeline-waveform = Forma d’onda
timeline-work-area = Intervallo di lavoro: trascina per definire l’intervallo di anteprima e rendering
timeline-keyframes = { $n ->
        [one] un fotogramma chiave
       *[other] { $n } fotogrammi chiave
    }
timeline-hide-shy = Nascondi i livelli timidi dall’elenco
timeline-motion-blur = Effetto movimento, per i livelli in cui è attivo
timeline-show-switches = Mostra gli interruttori dei livelli
timeline-show-modes = Mostra metodi di fusione, mascherini e livelli principali
timeline-show-times = Mostra quanto tempo richiede il disegno di ogni livello
profile-ms = { $n } ms
profile-cpu = Preparazione (decodifica, testo, tracciati): { $time }
profile-gpu = Disegno: { $time }
profile-total = Tutti i livelli, niente dalla cache: { $time }
profile-error = Non misurato: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Anima: aggiungi qui un fotogramma chiave o rimuovili tutti
timeline-graph-on = Mostra l’editor grafico
timeline-graph-off = Mostra le barre dei livelli

graph-value = Valore
graph-speed = Velocità
graph-fit = Adatta
graph-fit-tip = Adatta la vista ai fotogrammi chiave selezionati, o a tutti
graph-auto-height = Altezza automatica
graph-auto-height-tip = Tieni in vista tutte le curve (lo scorrimento sposta i valori, con Alt li ingrandisce)
graph-empty = Seleziona una proprietà, o un livello con fotogrammi chiave, per vederne le curve

null-default-name = Nullo { $n }

adjustment-default-name = Livello di regolazione { $n }

solid-default-name = Tinta unita { $n }
shape-default-name = Livello forma { $n }
shape-numbered = { $name } { $n }
shape-group = Gruppo
shape-rectangle = Rettangolo
shape-ellipse = Ellisse
shape-polygon = Poligono
shape-star = Stella
shape-path = Tracciato
shape-fill = Riempimento
shape-stroke = Traccia
shape-visible = Visibile
shape-corners = Forma
shape-paint = Colorazione
shape-paint-color = Colore
shape-paint-linear = Sfumatura lineare
shape-paint-radial = Sfumatura radiale
shape-rule = Sovrapposizioni
shape-rule-non-zero = Riempite
shape-rule-even-odd = Riempite in modo alterno
shape-cap = Estremità
shape-cap-butt = Piatte
shape-cap-round = Arrotondate
shape-cap-square = Quadrate
shape-join = Angoli
shape-join-miter = A spigolo
shape-join-round = Arrotondati
shape-join-bevel = Smussati
shape-width = Spessore
shape-width-even = Uniforme
shape-width-taper = Rastremato
shape-width-wave = A onde
shape-width-both = Rastremato e a onde
shape-trim = Taglia tracciati
shape-trim-order = Tracciati
shape-trim-each = Ognuno per sé
shape-trim-row = Uno dopo l’altro
shape-repeat = Ripetitore
shape-copies = Le copie vanno
shape-copies-below = Sotto l’originale
shape-copies-above = Sopra l’originale
shape-merge = Unisci tracciati
shape-merge-mode = Risultato
shape-merge-add = Unione
shape-merge-subtract = Il primo senza gli altri
shape-merge-intersect = Dove tutti si sovrappongono
shape-merge-exclude = Dove non si sovrappongono
shape-merge-merge = Insieme così come sono
shape-offset = Sposta tracciati
shape-round-corners = Arrotonda angoli
shape-zig-zag = Zig zag
shape-new-points = Nuovi punti
shape-new-corner = Angoli
shape-new-smooth = Curvi
shape-pucker = Contrai e gonfia
shape-twist = Torsione
shape-wiggle-path = Tracciati oscillanti
shape-wiggle-transform = Trasformazione oscillante

mask-name = Maschera
mask-new = Nuova maschera
mask-mode = Modalità maschera
mask-inverted = Invertita
mask-none = Nessuna
mask-add = Aggiungi
mask-subtract = Sottrai
mask-intersect = Interseca
mask-lighten = Schiarisci
mask-darken = Scurisci
mask-difference = Differenza

part-rename = Rinomina
part-up = Sposta in su
part-down = Sposta in giù
part-top = Sposta in cima
part-bottom = Sposta in fondo
part-add = Aggiungi
part-closed = Tracciato chiuso
part-corner = Angolo
part-smooth = Curvo
part-delete-vertices = Elimina vertici

layer-solid = Tinta unita
layer-footage = Metraggio
layer-comp = Composizione
layer-null = Nullo
layer-shape = Forma
layer-text = Testo
layer-camera = Videocamera
layer-light = Luce
layer-model = Modello 3D

switch-video = Video
switch-sound = Audio
switch-solo = Assolo: si vedono e si sentono solo questi livelli
switch-shy = Timido: il pulsante in alto nasconde questi livelli dall’elenco
switch-collapse = Comprimi: i livelli interni mantengono la qualità e si fondono con quelli esterni
switch-motion-blur = Effetto movimento
switch-adjustment = Livello di regolazione: modifica ciò che sta sotto invece di coprirlo
switch-guide = Livello guida: visibile qui, escluso dalle esportazioni
switch-lock = Blocca

stretch-title = Dilatazione tempo
stretch-factor = Fattore di dilatazione
stretch-length = dura { $n } s
stretch-hold = Resta al suo posto
stretch-hold-start = L’inizio del livello
stretch-hold-now = Il fotogramma corrente
stretch-hold-end = La fine del livello
stretch-ok = Dilata

precompose-default-name = Precomp { $n }
precompose-title = Precomponi
precompose-what = Che cosa va nella nuova composizione
precompose-layers = I livelli con tutte le impostazioni
precompose-layers-hint = Fotogrammi chiave, metodi e mascherini li seguono. La nuova composizione ha le dimensioni e la durata di questa.
precompose-source = Solo l’origine
precompose-source-hint = Per un livello: i suoi fotogrammi chiave e le impostazioni restano qui. La nuova composizione ha le dimensioni e la durata dell’origine.
precompose-open = Apri la nuova composizione
precompose-ok = Precomponi

marker-comment = Commento
marker-length = Durata
marker-delete = Elimina marcatore

column-none = Nessuno
column-blend = Metodo di fusione
column-matte = Mascherino
column-parent = Principale
column-source = Sostituisci origine

source-none = Nessun metraggio o composizione da scegliere

column-label = Etichetta

blend-preserve = Mantieni la trasparenza sottostante
blend-preserve-tip = Il livello si vede solo dove quelli sotto sono opachi

matte-alpha = Alfa
matte-luma = Luminanza
matte-inverted = Invertito
matte-alpha-inverted = Alfa, invertito
matte-luma-inverted = Luminanza, invertita

label-none = Nessuna etichetta
label-red = Rosso
label-orange = Arancione
label-yellow = Giallo
label-green = Verde
label-teal = Turchese
label-blue = Blu
label-purple = Viola
label-pink = Rosa
label-select = Seleziona i livelli con questa etichetta

blend-normal = Normale
blend-dissolve = Dissolvi
blend-dancing-dissolve = Dissolvenza animata
blend-darken = Scurisci
blend-multiply = Moltiplica
blend-color-burn = Colore brucia
blend-classic-color-burn = Colore brucia classico
blend-linear-burn = Brucia lineare
blend-darker-color = Colore più scuro
blend-add = Aggiungi
blend-lighten = Schiarisci
blend-screen = Scolora
blend-color-dodge = Colore scherma
blend-classic-color-dodge = Colore scherma classico
blend-linear-dodge = Scherma lineare
blend-lighter-color = Colore più chiaro
blend-overlay = Sovrapponi
blend-soft-light = Luce soffusa
blend-hard-light = Luce intensa
blend-linear-light = Luce lineare
blend-vivid-light = Luce vivida
blend-pin-light = Luce puntiforme
blend-hard-mix = Miscela dura
blend-difference = Differenza
blend-classic-difference = Differenza classica
blend-exclusion = Esclusione
blend-subtract = Sottrai
blend-divide = Dividi
blend-hue = Tonalità
blend-saturation = Saturazione
blend-color = Colore
blend-luminosity = Luminosità
blend-stencil-alpha = Stencil alfa
blend-stencil-luma = Stencil luminanza
blend-silhouette-alpha = Silhouette alfa
blend-silhouette-luma = Silhouette luminanza
blend-alpha-add = Aggiungi alfa
blend-luminescent-premul = Premoltiplicazione luminescente
prop-animators = Animatori
animator-add = Aggiungi un animatore
animator-name = Animatore
animator-on = Attivo
animator-range = Intervallo
animator-wiggle = Oscillazione
animator-around = Ruota attorno a
animator-per = In base a
animator-letters = Lettere
animator-letters-only = Lettere senza spazi
animator-words = Parole
animator-lines = Righe
animator-shape = Forma
animator-square = Quadrato
animator-ramp-up = Salita
animator-ramp-down = Discesa
animator-triangle = Triangolo
animator-round = Tonda
animator-smooth = Morbida
animator-together = Con quelli sopra
animator-min = Il minore
animator-max = Il maggiore
animator-ends = Limiti in
animator-percent = Percentuale
animator-counted = Lettere, parole, righe
animator-order = Ordine
animator-in-order = Come si legge
animator-by-lot = Casuale
animator-directions = Direzioni
animator-apart = Ognuna per sé
animator-alike = Uguali
animator-typewriter = Macchina per scrivere
animator-fade-letters = Comparsa per lettere
animator-fade-words = Comparsa per parole
animator-fade-random = Comparsa casuale
animator-rise-letters = Salita per lettere
animator-rise-lines = Salita per righe
animator-grow = Crescita
animator-spin-in = Entrata con rotazione
animator-gather = Raduno
animator-wave = Onda
animator-shake = Tremolio
prop-more-stroke = Traccia aggiunta
prop-range-start = Inizio
prop-range-end = Fine
prop-range-offset = Scostamento
prop-range-from = Prima
prop-range-to = Ultima
prop-range-shift = Spostamento
prop-range-amount = Intensità
prop-range-smoothness = Levigatezza
prop-range-ease-high = Rallenta in alto
prop-range-ease-low = Rallenta in basso
prop-wiggle-most = Massimo
prop-wiggle-least = Minimo
