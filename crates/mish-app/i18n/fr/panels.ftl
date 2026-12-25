# SPDX-License-Identifier: GPL-3.0-only
# Panels other than the timeline and the viewer.

panel-hide = Masquer le panneau
panel-divider = Séparateur de panneaux
panel-project = Projet
panel-composition = Composition
panel-timeline = Timeline
panel-properties = Propriétés
panel-effect-controls = Réglages des effets
panel-expression = Expression
panel-effects = Effets et préréglages
panel-render-queue = File de rendu
panel-align = Alignement
panel-character = Caractère
panel-paragraph = Paragraphe
panel-info = Infos
panel-audio = Audio
panel-preview = Aperçu

align-to = Aligner sur
align-to-comp = Composition
align-to-selection = Sélection
align-distribute = Répartir
align-left = Aligner les bords gauches
align-center = Aligner les centres horizontalement
align-right = Aligner les bords droits
align-top = Aligner les bords supérieurs
align-middle = Aligner les centres verticalement
align-bottom = Aligner les bords inférieurs

spread-left = Répartir les bords gauches
spread-center = Répartir les centres horizontalement
spread-right = Répartir les bords droits
spread-top = Répartir les bords supérieurs
spread-middle = Répartir les centres verticalement
spread-bottom = Répartir les bords inférieurs

empty-no-project = Aucun projet ouvert
empty-open-hint = Ouvrez-en un avec  mish --open project.mish
empty-project = Le projet est vide
empty-project-hint = Importez des fichiers ou déposez-les sur la fenêtre
empty-no-comp = Aucune composition sélectionnée
empty-pick-comp = Choisissez-en une dans le panneau Projet
empty-no-layers = Aucun calque
empty-no-layer-selected = Aucun calque sélectionné

info-pointer = Sous le pointeur
info-position = Position
info-color = Couleur
info-channels = Couches
info-layer = Calque sélectionné
info-in = Première image
info-out = Dernière image
info-duration = Durée

audio-output = Sortie
audio-left = G
audio-right = D
audio-layer = Calque sélectionné
audio-no-layer = Sélectionnez un calque sonore

preview-playback = Lecture
preview-range = Plage
preview-range-work-area = Zone de travail
preview-range-whole = Composition entière
preview-range-from-here = Depuis l’instant actuel
preview-loop = En boucle
preview-sound = Lire le son
preview-picture = Image
preview-resolution = Résolution
preview-resolution-tip = Les résolutions réduites se calculent plus vite. L’exportation utilise toujours la taille réelle
preview-res-auto = Automatique
preview-adaptive = Résolution réduite pendant un glissement
preview-adaptive-tip = Seulement si les images tardent à suivre le pointeur. De nouveau entière au relâchement
preview-ahead = Calculer d’avance au repos
preview-ahead-tip = Les images autour de l’image actuelle, puis toute la plage, jusqu’à ce que la mémoire des images soit presque pleine

empty-no-text-layer = Aucun calque de texte sélectionné

footage-audio = audio

prop-anchor = Point d’ancrage
prop-transform = Transformation
prop-position = Position
prop-position-x = Position X
prop-position-y = Position Y
prop-position-z = Position Z
prop-scale = Échelle
prop-rotation = Rotation
prop-opacity = Opacité
prop-layer-name = Nom du calque
prop-text = Texte
prop-font = Police
prop-font-style = Style de police
font-search = Rechercher une police
font-missing = « { $font } » n’est pas installée sur cet ordinateur. { $shown } est affichée à la place.
prop-font-size = Taille
prop-tracking = Approche
prop-time-remap = Remappage temporel
prop-audio = Audio
prop-audio-levels = Niveaux audio
prop-leading = Interligne
prop-leading-auto = Auto
prop-baseline-shift = Décalage vertical
prop-char-width = Largeur
prop-char-height = Hauteur
prop-indent-left = Retrait à gauche
prop-indent-right = Retrait à droite
prop-indent-first = Première ligne
prop-space-before = Espace avant
prop-space-after = Espace après
prop-box-size = Taille du cadre
prop-box-position = Position du cadre
prop-box-width = Largeur du cadre
prop-box-height = Hauteur du cadre
text-in-box = Dans un cadre
text-in-box-tip = Les lignes se coupent au bord du cadre. Avec l’outil Texte, ses poignées changent sa taille.
text-left-out = { $n ->
        [one] { $n } ligne ne tient pas dans le cadre
       *[other] { $n } lignes ne tiennent pas dans le cadre
    }
prop-fill = Fond
prop-stroke-color = Couleur du contour
text-stroke-above = Contour au-dessus du fond
values-mixed = Divers
prop-justify = Alignement
prop-solid = Uni
prop-color = Couleur
prop-masks = Masques
prop-effects = Effets
prop-contents = Contenu
prop-path = Tracé
prop-path-vertices = { $n ->
        [one] { $n } sommet
       *[other] { $n } sommets
    }
prop-feather = Contour progressif
prop-expansion = Expansion
prop-size = Taille
prop-roundness = Arrondi
prop-points = Branches
prop-outer-radius = Rayon externe
prop-inner-radius = Rayon interne
prop-outer-roundness = Arrondi externe
prop-inner-roundness = Arrondi interne
prop-skew = Inclinaison
prop-skew-axis = Axe d’inclinaison
prop-gradient = Couleurs
prop-gradient-start = Point de départ
prop-gradient-end = Point d’arrivée
prop-stroke-width = Épaisseur du contour
prop-miter-limit = Limite de pointe
prop-dash = Tiret
prop-gap = Espace
prop-dash-offset = Décalage du tiret
prop-taper-start = Longueur du début
prop-taper-start-width = Largeur au début
prop-taper-start-ease = Lissage du début
prop-taper-end = Longueur de la fin
prop-taper-end-width = Largeur à la fin
prop-taper-end-ease = Lissage de la fin
prop-wave-amount = Force de l’onde
prop-wave-length = Longueur d’onde
prop-wave-phase = Phase de l’onde
prop-vertices = Sommets
vertices-x = Sommets, X
vertices-y = Sommets, Y
vertices-width = Sommets, largeur
vertices-height = Sommets, hauteur
vertices-feather = Sommets, contour progressif
vertices-turn = Faire pivoter les sommets de
prop-trim-start = Début
prop-trim-end = Fin
prop-trim-offset = Décalage
prop-copies = Copies
prop-copy-offset = Décalage des copies
prop-start-opacity = Opacité de départ
prop-end-opacity = Opacité d’arrivée
prop-radius = Rayon
prop-amount = Quantité
prop-wave-size = Taille
prop-ridges = Pointes par segment
prop-detail = Points par segment
prop-pucker = Force
prop-angle = Angle
prop-center = Centre
prop-wiggles = Ondulations par seconde
prop-correlation = Corrélation
prop-time-phase = Phase dans le temps
prop-space-phase = Phase le long du tracé
prop-seed = Générateur aléatoire

gradient-add = Cliquez pour ajouter une couleur
gradient-stop = Couleur { $n }
gradient-place = Position
gradient-delete = Supprimer la couleur

justify-left = À gauche
justify-center = Au centre
justify-right = À droite
justify-last-left = Justifier, dernière ligne à gauche
justify-last-center = Justifier, dernière ligne au centre
justify-last-right = Justifier, dernière ligne à droite
justify-all = Justifier toutes les lignes

text-default = Titre

colour-shade = Saturation et luminosité
colour-hue = Teinte
colour-hex = Couleur sous forme de texte, par exemple #FF8000

expression-button = Expression. Faites glisser sur une autre propriété pour les lier
expression-none = Aucune propriété choisie
expression-none-hint = Cliquez sur = à côté d’une propriété pour lui écrire une expression
expression-hint = wiggle(2, 30)
expression-on = L’expression est activée
expression-is-off = L’expression est désactivée
expression-link = Faites glisser sur une propriété ou un calque pour écrire son nom
expression-insert = Insérer
expression-remove = Retirer l’expression
expression-apply = Appliquer
expression-gives = Résultat : { $value }
expression-wrong-at = Ligne { $line }, colonne { $column } : { $why }
expression-problems = { $n ->
    [one] { $n } expression ne fonctionne pas
   *[other] { $n } expressions ne fonctionnent pas
}
expression-menu-property = Propriété
expression-menu-layer = Calque
expression-menu-transform = Transformation
expression-menu-comp = Composition
expression-menu-functions = Fonctions
