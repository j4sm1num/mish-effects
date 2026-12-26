# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } i/s

layers-count = { $n ->
        [one] { $n } calque
       *[other] { $n } calques
    }

timeline-layer-name = Nom du calque
timeline-type = Type
timeline-search = Rechercher des calques et des propriétés
timeline-split-how = Sélectionnez un calque qui traverse l’image actuelle
timeline-snap-on = Magnétisme activé (maintenez la touche principale pour glisser librement)
timeline-snap-off = Magnétisme désactivé (maintenez la touche principale pour aligner)
timeline-waveform = Forme d’onde
timeline-work-area = Zone de travail : faites glisser pour définir la plage à prévisualiser et à rendre
timeline-keyframes = { $n ->
        [one] une image clé
       *[other] { $n } images clés
    }
timeline-hide-shy = Masquer les calques discrets dans la liste
timeline-motion-blur = Flou de mouvement, pour les calques où il est activé
timeline-show-switches = Afficher les options des calques
timeline-show-modes = Afficher les modes de fusion, les caches et les parents
timeline-show-times = Afficher le temps de dessin de chaque calque
profile-ms = { $n } ms
profile-cpu = Préparation (décodage, texte, tracés) : { $time }
profile-gpu = Dessin : { $time }
profile-total = Tous les calques, sans le cache : { $time }
profile-error = Non mesuré : { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Animer : ajouter une image clé ici, ou les retirer toutes
timeline-graph-on = Afficher l’éditeur de graphiques
timeline-graph-off = Afficher les barres des calques

graph-value = Valeur
graph-speed = Vitesse
graph-fit = Ajuster
graph-fit-tip = Ajuster la vue aux images clés sélectionnées, ou à toutes
graph-auto-height = Hauteur automatique
graph-auto-height-tip = Garder toutes les courbes visibles (la molette déplace les valeurs, avec Alt elle les agrandit)
graph-empty = Sélectionnez une propriété ou un calque avec des images clés pour voir ses courbes

null-default-name = Nul { $n }

adjustment-default-name = Calque d’effets { $n }

solid-default-name = Uni { $n }
shape-default-name = Calque de forme { $n }
shape-numbered = { $name } { $n }
shape-group = Groupe
shape-rectangle = Rectangle
shape-ellipse = Ellipse
shape-polygon = Polygone
shape-star = Étoile
shape-path = Tracé
shape-fill = Fond
shape-stroke = Contour
shape-visible = Visible
shape-corners = Forme
shape-paint = Peinture
shape-paint-color = Couleur
shape-paint-linear = Dégradé linéaire
shape-paint-radial = Dégradé radial
shape-rule = Superpositions
shape-rule-non-zero = Remplies
shape-rule-even-odd = Remplies une sur deux
shape-cap = Extrémités
shape-cap-butt = Plates
shape-cap-round = Rondes
shape-cap-square = Carrées
shape-join = Angles
shape-join-miter = En pointe
shape-join-round = Arrondis
shape-join-bevel = Biseautés
shape-width = Épaisseur
shape-width-even = Régulière
shape-width-taper = Effilée
shape-width-wave = En ondes
shape-width-both = Effilée et en ondes
shape-trim = Réduire les tracés
shape-trim-order = Tracés
shape-trim-each = Chacun séparément
shape-trim-row = L’un après l’autre
shape-repeat = Répétition
shape-copies = Copies placées
shape-copies-below = Sous l’original
shape-copies-above = Sur l’original
shape-merge = Fusionner les tracés
shape-merge-mode = Résultat
shape-merge-add = Union
shape-merge-subtract = Le premier sans les autres
shape-merge-intersect = Là où tous se superposent
shape-merge-exclude = Là où ils ne se superposent pas
shape-merge-merge = Ensemble, tels quels
shape-offset = Décaler les tracés
shape-round-corners = Arrondir les angles
shape-zig-zag = Zigzag
shape-new-points = Nouveaux points
shape-new-corner = Angles
shape-new-smooth = Lisses
shape-pucker = Contraction et dilatation
shape-twist = Tourbillon
shape-wiggle-path = Agiter les tracés
shape-wiggle-transform = Agiter la transformation

mask-name = Masque
mask-new = Nouveau masque
mask-mode = Mode du masque
mask-inverted = Inversé
mask-none = Aucun
mask-add = Addition
mask-subtract = Soustraction
mask-intersect = Intersection
mask-lighten = Éclaircir
mask-darken = Obscurcir
mask-difference = Différence

part-rename = Renommer
part-up = Monter
part-down = Descendre
part-top = Tout en haut
part-bottom = Tout en bas
part-add = Ajouter
part-closed = Tracé fermé
part-corner = Angle
part-smooth = Lisse
part-delete-vertices = Supprimer les sommets

layer-solid = Uni
layer-footage = Métrage
layer-comp = Composition
layer-null = Nul
layer-shape = Forme
layer-text = Texte
layer-camera = Caméra
layer-light = Lumière
layer-model = Modèle 3D

switch-video = Vidéo
switch-sound = Son
switch-solo = Solo : seuls ces calques sont visibles et audibles
switch-shy = Discret : le bouton du haut masque ces calques dans la liste
switch-collapse = Réduire : les calques internes gardent leur qualité et se mélangent à ceux de l’extérieur
switch-motion-blur = Flou de mouvement
switch-adjustment = Calque d’effets : modifie ce qui est en dessous au lieu de le couvrir
switch-guide = Calque de repère : visible ici, absent des exportations
switch-lock = Verrouiller

stretch-title = Étirement temporel
stretch-factor = Facteur d’étirement
stretch-length = dure { $n } s
stretch-hold = Reste en place
stretch-hold-start = Le début du calque
stretch-hold-now = L’image actuelle
stretch-hold-end = La fin du calque
stretch-ok = Étirer

precompose-default-name = Précomp { $n }
precompose-title = Précomposer
precompose-what = Contenu de la nouvelle composition
precompose-layers = Les calques avec tous leurs réglages
precompose-layers-hint = Les images clés, les modes et les caches suivent. La nouvelle composition a la taille et la durée de celle-ci.
precompose-source = La source seule
precompose-source-hint = Pour un seul calque : ses images clés et ses réglages restent ici. La nouvelle composition a la taille et la durée de la source.
precompose-open = Ouvrir la nouvelle composition
precompose-ok = Précomposer

marker-comment = Commentaire
marker-length = Durée
marker-delete = Supprimer le marqueur

column-none = Aucun
column-blend = Mode de fusion
column-matte = Cache par suivi
column-parent = Parent
column-source = Remplacer la source

source-none = Aucun métrage ni composition à choisir

column-label = Étiquette

blend-preserve = Préserver la transparence sous-jacente
blend-preserve-tip = Le calque n’apparaît que là où ceux du dessous sont opaques

matte-alpha = Alpha
matte-luma = Luminance
matte-inverted = Inversé
matte-alpha-inverted = Alpha, inversé
matte-luma-inverted = Luminance, inversée

label-none = Aucune étiquette
label-red = Rouge
label-orange = Orange
label-yellow = Jaune
label-green = Vert
label-teal = Turquoise
label-blue = Bleu
label-purple = Violet
label-pink = Rose
label-select = Sélectionner les calques de cette étiquette

blend-normal = Normal
blend-dissolve = Fondu
blend-dancing-dissolve = Fondu dansant
blend-darken = Obscurcir
blend-multiply = Produit
blend-color-burn = Densité couleur +
blend-classic-color-burn = Densité couleur + classique
blend-linear-burn = Densité linéaire +
blend-darker-color = Couleur plus foncée
blend-add = Ajouter
blend-lighten = Éclaircir
blend-screen = Superposition
blend-color-dodge = Densité couleur -
blend-classic-color-dodge = Densité couleur - classique
blend-linear-dodge = Densité linéaire -
blend-lighter-color = Couleur plus claire
blend-overlay = Incrustation
blend-soft-light = Lumière tamisée
blend-hard-light = Lumière crue
blend-linear-light = Lumière linéaire
blend-vivid-light = Lumière vive
blend-pin-light = Lumière ponctuelle
blend-hard-mix = Mélange maximal
blend-difference = Différence
blend-classic-difference = Différence classique
blend-exclusion = Exclusion
blend-subtract = Soustraction
blend-divide = Division
blend-hue = Teinte
blend-saturation = Saturation
blend-color = Couleur
blend-luminosity = Luminosité
blend-stencil-alpha = Pochoir alpha
blend-stencil-luma = Pochoir luminance
blend-silhouette-alpha = Silhouette alpha
blend-silhouette-luma = Silhouette luminance
blend-alpha-add = Ajout alpha
blend-luminescent-premul = Prémultiplication luminescente
prop-animators = Animateurs
animator-add = Ajouter un animateur
animator-name = Animateur
animator-on = Activé
animator-range = Plage
animator-wiggle = Tremblement
animator-around = Tourne autour de
animator-per = D’après
animator-letters = Lettres
animator-letters-only = Lettres sans espaces
animator-words = Mots
animator-lines = Lignes
animator-shape = Forme
animator-square = Carré
animator-ramp-up = Montée
animator-ramp-down = Descente
animator-triangle = Triangle
animator-round = Arrondi
animator-smooth = Douce
animator-together = Avec ceux du dessus
animator-min = Le plus petit
animator-max = Le plus grand
animator-ends = Limites en
animator-percent = Pourcentage
animator-counted = Lettres, mots, lignes
animator-order = Ordre
animator-in-order = Ordre de lecture
animator-by-lot = Aléatoire
animator-directions = Directions
animator-apart = Chacune à part
animator-alike = Identiques
animator-typewriter = Machine à écrire
animator-fade-letters = Apparition par lettres
animator-fade-words = Apparition par mots
animator-fade-random = Apparition au hasard
animator-rise-letters = Montée par lettres
animator-rise-lines = Montée par lignes
animator-grow = Croissance
animator-spin-in = Entrée en rotation
animator-gather = Rassemblement
animator-wave = Vague
animator-shake = Secousse
prop-more-stroke = Contour ajouté
prop-range-start = Début
prop-range-end = Fin
prop-range-offset = Décalage
prop-range-from = Première
prop-range-to = Dernière
prop-range-shift = Déplacement
prop-range-amount = Intensité
prop-range-smoothness = Lissage
prop-range-ease-high = Ralenti en haut
prop-range-ease-low = Ralenti en bas
prop-wiggle-most = Maximum
prop-wiggle-least = Minimum
