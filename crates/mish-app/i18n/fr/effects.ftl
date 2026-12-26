# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = Flou et netteté
effects-category-channel = Couches
effects-category-color = Couleur
effects-category-control = Contrôles pour expressions
effects-category-distort = Distorsion
effects-category-generate = Génération
effects-category-noise = Bruit et grain
effects-category-stylize = Stylisation
effects-category-transition = Transitions

effects-search = Rechercher des effets et des préréglages
effects-presets = Mes préréglages
effects-apply = Appliquer aux calques sélectionnés
effects-add = Ajouter un effet
effects-on = L’effet est actif
effects-reset = Réinitialiser
effects-pick-layer = Sélectionnez un calque avec une image
effects-none = Aucun effet
effects-none-hint = Faites-en glisser un ici ou ajoutez-le avec le plus
effects-no-picture = Ce calque n’a pas d’image à modifier, mais il peut avoir des contrôles pour expressions
effects-locked = Le calque est verrouillé
effects-unknown = Cette version du programme n’a pas cet effet. Il reste tel quel dans le projet
effects-preset-title = Enregistrer le préréglage
effects-preset-replaces = Remplace le préréglage du même nom
effects-preset-saved = Préréglage enregistré : { $name }
effects-preset-failed = Impossible de modifier le préréglage : { $why }
effects-delete-preset = Supprimer le préréglage
effects-delete-for-good = Supprimer définitivement
effects-broken-presets = { $n ->
    [one] { $n } fichier de préréglage est illisible
   *[other] { $n } fichiers de préréglage sont illisibles
}

curve-add = Ajouter un point
curve-point = Point { $n }
curve-input = Entrée
curve-output = Sortie
curve-delete = Supprimer le point
curve-straight = Redresser

table-choose = Choisir un fichier…
table-missing = { $file } est introuvable, l’effet ne change rien
table-unreadable = { $file } n’est pas lisible comme LUT, l’effet ne change rien

effect-directional_blur = Flou directionnel
effect-directional_blur-direction = Direction
effect-directional_blur-length = Longueur

effect-gaussian_blur = Flou gaussien
effect-gaussian_blur-radius = Rayon
effect-gaussian_blur-directions = Directions
effect-gaussian_blur-directions-both = Les deux
effect-gaussian_blur-directions-across = Horizontale
effect-gaussian_blur-directions-down = Verticale
effect-gaussian_blur-keep_shape = Garder le bord

effect-lens_blur = Flou d’objectif
effect-lens_blur-radius = Rayon
effect-lens_blur-shape = Forme de l’iris
effect-lens_blur-shape-circle = Cercle
effect-lens_blur-shape-three = 3 lamelles
effect-lens_blur-shape-four = 4 lamelles
effect-lens_blur-shape-five = 5 lamelles
effect-lens_blur-shape-six = 6 lamelles
effect-lens_blur-shape-seven = 7 lamelles
effect-lens_blur-shape-eight = 8 lamelles
effect-lens_blur-rotation = Rotation
effect-lens_blur-roundness = Arrondi
effect-lens_blur-highlights = Gain des clairs
effect-lens_blur-threshold = Seuil des clairs
effect-map_blur = Flou selon une carte
effect-map_blur-radius = Rayon
effect-map_blur-map = Calque de carte
effect-map_blur-place = Place de la carte
effect-map_blur-place-stretched = Étirée sur le calque
effect-map_blur-place-in_place = À sa place
effect-map_blur-invert = Flouter le sombre

effect-sharpen = Netteté
effect-sharpen-amount = Quantité
effect-sharpen-radius = Rayon
effect-sharpen-threshold = Seuil

effect-spin_blur = Flou rotatif
effect-spin_blur-center = Centre
effect-spin_blur-angle = Angle

effect-zoom_blur = Flou de zoom
effect-zoom_blur-center = Centre
effect-zoom_blur-amount = Quantité

effect-color_balance = Balance des couleurs
effect-color_balance-shadow_red = Ombres : Rouge
effect-color_balance-shadow_green = Ombres : Vert
effect-color_balance-shadow_blue = Ombres : Bleu
effect-color_balance-middle_red = Moyens : Rouge
effect-color_balance-middle_green = Moyens : Vert
effect-color_balance-middle_blue = Moyens : Bleu
effect-color_balance-light_red = Clairs : Rouge
effect-color_balance-light_green = Clairs : Vert
effect-color_balance-light_blue = Clairs : Bleu
effect-color_balance-keep_light = Préserver la luminosité

effect-curves = Courbes
effect-curves-all = Toutes les couleurs
effect-curves-red = Rouge
effect-curves-green = Vert
effect-curves-blue = Bleu
effect-curves-alpha = Alpha

effect-exposure = Exposition
effect-exposure-stops = Diaphragmes
effect-exposure-offset = Décalage
effect-exposure-gamma = Gamma

effect-hue_saturation = Teinte/Saturation
effect-hue_saturation-range = Couleurs
effect-hue_saturation-range-all = Toutes
effect-hue_saturation-range-reds = Rouges
effect-hue_saturation-range-yellows = Jaunes
effect-hue_saturation-range-greens = Verts
effect-hue_saturation-range-cyans = Cyans
effect-hue_saturation-range-blues = Bleus
effect-hue_saturation-range-magentas = Magentas
effect-hue_saturation-hue = Teinte
effect-hue_saturation-saturation = Saturation
effect-hue_saturation-lightness = Clarté
effect-hue_saturation-colorize = Redéfinir

effect-levels = Niveaux
effect-levels-channel = Couche
effect-levels-channel-all = Toutes les couleurs
effect-levels-channel-red = Rouge
effect-levels-channel-green = Vert
effect-levels-channel-blue = Bleu
effect-levels-channel-alpha = Alpha
effect-levels-black = Noir en entrée
effect-levels-white = Blanc en entrée
effect-levels-gamma = Gamma
effect-levels-out_black = Noir en sortie
effect-levels-out_white = Blanc en sortie
effect-levels-clip_black = Écrêter le noir
effect-levels-clip_white = Écrêter le blanc

effect-lut = Appliquer une LUT
effect-lut-file = Fichier
effect-lut-amount = Quantité

effect-photo_filter = Filtre photo
effect-photo_filter-color = Couleur
effect-photo_filter-density = Densité
effect-photo_filter-keep_light = Préserver la luminosité

effect-tint = Teinter
effect-tint-black = Le noir devient
effect-tint-white = Le blanc devient
effect-tint-amount = Quantité

effect-tritone = Trois tons
effect-tritone-shadows = Tons foncés
effect-tritone-middle = Tons moyens
effect-tritone-highlights = Tons clairs
effect-tritone-amount = Quantité

effect-fill = Remplissage
effect-fill-color = Couleur
effect-fill-amount = Quantité

effect-four_colors = Dégradé à 4 couleurs
effect-four_colors-point_1 = Point 1
effect-four_colors-color_1 = Couleur 1
effect-four_colors-point_2 = Point 2
effect-four_colors-color_2 = Couleur 2
effect-four_colors-point_3 = Point 3
effect-four_colors-color_3 = Couleur 3
effect-four_colors-point_4 = Point 4
effect-four_colors-color_4 = Couleur 4
effect-four_colors-softness = Douceur
effect-four_colors-scatter = Dispersion
effect-four_colors-amount = Quantité

effect-gradient = Dégradé
effect-gradient-start = Début
effect-gradient-start_color = Couleur de début
effect-gradient-end = Fin
effect-gradient-end_color = Couleur de fin
effect-gradient-shape = Forme
effect-gradient-shape-linear = Dégradé linéaire
effect-gradient-shape-radial = Dégradé radial
effect-gradient-scatter = Dispersion
effect-gradient-amount = Quantité

effect-drop_shadow = Ombre portée
effect-drop_shadow-color = Couleur
effect-drop_shadow-opacity = Opacité
effect-drop_shadow-direction = Direction
effect-drop_shadow-distance = Distance
effect-drop_shadow-softness = Douceur
effect-drop_shadow-only = Ombre seule

effect-glow = Lueur
effect-glow-threshold = Seuil
effect-glow-radius = Rayon
effect-glow-intensity = Intensité
effect-glow-colors = Couleurs
effect-glow-colors-own = Du calque
effect-glow-colors-chosen = Choisie
effect-glow-color = Couleur
effect-glow-mode = Mode
effect-glow-mode-add = Ajouter
effect-glow-mode-screen = Superposition
effect-glow-only = Lueur seule

effect-mirror = Miroir
effect-mirror-center = Centre
effect-mirror-angle = Angle

effect-offset = Décalage
effect-offset-center = Nouveau centre
effect-offset-original = Part d’original

effect-gradient_wipe = Volet dégradé
effect-gradient_wipe-completion = Progression
effect-gradient_wipe-softness = Douceur
effect-gradient_wipe-invert = Clairs d’abord
effect-gradient_wipe-map = Calque de carte
effect-gradient_wipe-place = Place de la carte
effect-gradient_wipe-place-stretched = Étirée sur le calque
effect-gradient_wipe-place-in_place = À sa place

effect-linear_wipe = Volet linéaire
effect-linear_wipe-completion = Progression
effect-linear_wipe-angle = Direction
effect-linear_wipe-feather = Contour progressif

effect-radial_wipe = Volet radial
effect-radial_wipe-completion = Progression
effect-radial_wipe-start = Angle de départ
effect-radial_wipe-center = Centre
effect-radial_wipe-way = Sens
effect-radial_wipe-way-clockwise = Sens horaire
effect-radial_wipe-way-counterclockwise = Sens antihoraire
effect-radial_wipe-way-both = Dans les deux sens
effect-radial_wipe-feather = Contour progressif

effect-motion_tile = Pavage
effect-motion_tile-center = Centre du pavé
effect-motion_tile-tile_width = Largeur du pavé
effect-motion_tile-tile_height = Hauteur du pavé
effect-motion_tile-output_width = Largeur sortie
effect-motion_tile-output_height = Hauteur sortie
effect-motion_tile-mirror = Bords en miroir
effect-motion_tile-phase = Phase
effect-motion_tile-rows = Décaler rangées

effect-transform = Transformation
effect-transform-anchor = Point d’ancrage
effect-transform-position = Position
effect-transform-uniform = Proportionnel
effect-transform-scale = Échelle
effect-transform-scale_width = Échelle largeur
effect-transform-skew = Inclinaison
effect-transform-skew_axis = Axe d’inclinaison
effect-transform-rotation = Rotation
effect-transform-opacity = Opacité

effect-fractal_noise = Bruit fractal
effect-fractal_noise-kind = Type
effect-fractal_noise-kind-basic = Simple
effect-fractal_noise-kind-turbulent = Turbulent
effect-fractal_noise-kind-ridged = Crêtes
effect-fractal_noise-invert = Inverser
effect-fractal_noise-contrast = Contraste
effect-fractal_noise-brightness = Luminosité
effect-fractal_noise-size = Taille
effect-fractal_noise-stretch = Étirement
effect-fractal_noise-rotation = Rotation
effect-fractal_noise-offset = Décalage
effect-fractal_noise-complexity = Complexité
effect-fractal_noise-influence = Force du détail
effect-fractal_noise-detail = Taille du détail
effect-fractal_noise-evolution = Évolution
effect-fractal_noise-cycle = Boucle en tours
effect-fractal_noise-seed = Générateur aléatoire
effect-fractal_noise-amount = Quantité

effects-no-layer = Aucun
effects-this-layer = Ce calque
effects-is-on = Activé
effects-off = Désactivé
effects-names-hint = Un par ligne

effect-angle_control = Contrôle d’angle
effect-angle_control-angle = Angle

effect-checkbox_control = Contrôle de case
effect-checkbox_control-checkbox = Case à cocher

effect-color_control = Contrôle de couleur
effect-color_control-color = Couleur

effect-dropdown_menu_control = Contrôle de menu
effect-dropdown_menu_control-menu = Menu
effect-dropdown_menu_control-items = Éléments

effect-layer_control = Contrôle de calque
effect-layer_control-layer = Calque

effect-point_control = Contrôle de point
effect-point_control-point = Point

effect-slider_control = Contrôle de curseur
effect-slider_control-slider = Curseur
