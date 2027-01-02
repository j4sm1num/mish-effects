# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Sans titre

menu-file = Fichier
menu-edit = Édition
menu-tools = Outils
menu-comp = Composition
menu-layer = Calque
menu-switches = Options
menu-layer-time = Temps
menu-anim = Animation
menu-view = Affichage
menu-time = Temps
menu-window = Fenêtre
menu-workspace = Espace de travail
menu-help = Aide
menu-select-keys = Sélectionner les images clés

a11y-stopwatch = Animer { $name }
a11y-expression = Expression de { $name }
a11y-expression-value = { $name } d’après son expression : { $value }
a11y-rename = Nouveau nom de { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marqueur à l’image { $frame }
a11y-expand = Afficher les propriétés de { $name }
a11y-keyframe = Image clé de { $name } à l’image { $frame }
a11y-key-before = Image clé précédente de { $name }
a11y-key-here = Image clé de { $name } ici
a11y-key-after = Image clé suivante de { $name }
a11y-handle-in = Poignée entrante de { $name } à l’image { $frame }
a11y-handle-out = Poignée sortante de { $name } à l’image { $frame }
a11y-resize = Redimensionner { $name } ({ $where })
a11y-resize-box = Cadre de texte de { $name } ({ $where })
a11y-write-text = Texte dans l’aperçu
a11y-rotate = Faire pivoter { $name } ({ $where })
a11y-path-key = Image clé de trajectoire de { $name } à l’image { $frame }
a11y-tangent-in = Tangente entrante de { $name } à l’image { $frame }
a11y-tangent-out = Tangente sortante de { $name } à l’image { $frame }
a11y-vertex = Sommet { $n } de { $name }
a11y-vertex-in = Tangente entrante du sommet { $n } de { $name }
a11y-vertex-soft = Douceur au sommet { $n } de { $name }
a11y-vertex-out = Tangente sortante du sommet { $n } de { $name }

tip-unsaved = Modifications non enregistrées

status-recovered = { $n ->
        [one] { $n } modification non enregistrée récupérée
       *[other] { $n } modifications non enregistrées récupérées
    } depuis le journal{ $skipped ->
        [0] {""}
       *[other] {" "}({ $skipped } impossibles à appliquer)
    }
status-undone = Annulé : { $what }
status-redone = Rétabli : { $what }
status-saved = { $path } enregistré
status-save-failed = Enregistrement impossible : { $why }
status-saving = Enregistrement de { $path }…
status-save-in-use = Non enregistré : { $path } est ouvert dans une autre fenêtre
status-journal-failed = Journal de secours indisponible : { $why }
status-software-gpu = Rendu logiciel, aucune carte graphique trouvée · { $adapter }
status-no-gpu = Aucun moteur de rendu graphique
status-no-sound = Lecture sans son : { $why }
status-no-media = Impossible d’afficher le métrage : l’assistant multimédia est absent
status-version = v{ $version }  alpha
status-opening = Ouverture de { $path }…
status-new-shape-layer = Nouveau calque de forme : dessinez dessus avec les outils à côté de l’image, ou ajoutez des formes dans la timeline
status-open-failed = Impossible d’ouvrir { $path } : { $why }
status-nothing-to-paste = Ces images clés ne conviennent pas : sélectionnez un calque non verrouillé doté de la même propriété
status-all-locked = Rien n’a changé : les calques sélectionnés sont verrouillés
status-nothing-to-split = Sélectionnez un calque qui traverse l’image actuelle, puis scindez-le
status-baking = Calcul des images clés…
status-lottie = Écriture de l’animation…
status-lottie-done = Écrit : { $name }, { $size } Ko
status-lottie-failed = L’animation n’a pas pu être écrite : { $why }
status-bake-changed = Le projet a changé entre-temps, aucune image clé n’a été créée : réessayez
status-bake-failed = Aucune image clé créée : { $why }
status-looking = Recherche de fichiers à importer…
status-nothing-to-import = Rien à importer : aucun fichier vidéo, image ou audio
status-items-deleted = { $n ->
        [one] { $n } élément supprimé
       *[other] { $n } éléments supprimés
    }. Annuler les rétablit
status-deleted = Supprimé : { $names }. Annuler rétablit tout
status-importing = { $n ->
        [one] Lecture d’un fichier
       *[other] Lecture de { $n } fichiers
    }…
status-imported = { $n ->
        [one] Un fichier importé
       *[other] { $n } fichiers importés
    }
status-imported-sounds = Il y a plusieurs pistes sonores ; « { $where } » permet de choisir celles qu’on entend
status-imported-film = Un film a été trouvé dans les trames et rétabli ; « { $where } » permet de le changer
status-imported-layers = Le fichier a plusieurs calques ; « { $where } » permet de choisir celui qu’on voit
status-imported-multiplied = Les couleurs semblent prémultipliées ; « { $where } » permet de le changer
status-import-failed = { $n ->
        [one] Un fichier n’a pas pu être importé
       *[other] { $n } fichiers n’ont pas pu être importés
    } : { $why }

drop-hint = Déposez pour importer ou pour ouvrir un projet

button-close = Fermer
button-cancel = Annuler
button-ok = OK
button-save = Enregistrer
button-replace = Remplacer

size-kb = { $n } Ko

ago-now = à l’instant
ago-minutes = il y a { $n } min
ago-hours = il y a { $n } h
ago-days = { $n ->
        [one] il y a un jour
       *[other] il y a { $n } jours
    }

dialog-open-title = Ouvrir un projet
dialog-save-title = Enregistrer le projet
dialog-import-title = Importer des fichiers
dialog-import-folder-title = Importer un dossier
dialog-export-title = Exporter la composition
dialog-filter-project = Projet MISH
dialog-filter-media = Fichiers vidéo, image et audio
dialog-filter-picture = Images
dialog-filter-all = Tous les fichiers

unit-seconds = {" "}s

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Carré
size-vertical = Vertical 9:16
size-4-5 = Portrait 4:5
size-custom = Personnalisé

size-mb = { $n } Mo
size-gb = { $n } Go

dialog-replace-title = Choisir un fichier
dialog-find-title = Où chercher les fichiers manquants
dialog-table-title = Choisir une LUT
dialog-filter-table = Fichiers LUT
dialog-collect-title = Où placer le dossier du projet

status-replaced = Fichier remplacé
status-finding = Recherche des fichiers manquants…
status-found = { $n } fichiers manquants retrouvés sur { $all }
status-collecting = Copie des fichiers : { $percent } %
status-collected = { $n ->
        [one] { $n } fichier copié
       *[other] { $n } fichiers copiés
    }, { $size } : { $path }
status-collect-missing = { $n ->
        [one] { $n } fichier introuvable
       *[other] { $n } fichiers introuvables
    }
status-collect-stopped = Copie arrêtée, le nouveau dossier est supprimé
status-proxy = Création des proxys : { $percent } %
status-proxy-more = en attente : { $n }
status-proxy-made = { $name } est maintenant affiché depuis son proxy. Le rendu se fait depuis le fichier lui-même
status-proxy-lost = Images illisibles : { $n }
status-proxy-stopped = Création des proxys arrêtée, le proxy inachevé est supprimé
status-proxy-failed = Impossible de créer le proxy de { $name } : { $why }
status-collect-failed = Le projet n’a pas été rassemblé : { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = fichier ou dossier introuvable
why-denied = accès refusé
why-disk-full = il n’y a plus de place sur le disque
why-read-only = le disque est en lecture seule
why-damaged = ce n’est pas un projet MISH, ou il est endommagé ({ $detail })
why-newer = il a été enregistré avec une version plus récente de MISH Effects
why-too-large = le fichier est trop volumineux
why-no-device = aucun périphérique de sortie audio
why-device-rate = le périphérique audio fonctionne à { $rate } Hz, ce qui n’est pas pris en charge
why-helper-missing = la partie du programme qui lit les médias est absente ; réinstallez le programme
why-helper-other = la partie du programme qui lit les médias est d’une autre version ; réinstallez le programme
why-helper-stopped = la lecture des médias s’est interrompue de façon inattendue
why-file-crashes = le décodeur plante sur ce fichier, il est ignoré
why-too-slow = la lecture a pris plus de { $secs } s
why-unsupported = le format n’est pas pris en charge, ou le fichier est endommagé
why-drawing-large = le dessin dépasse { $n } Mo
why-drawing-packed = c’est un SVG compressé ; décompressez-le d’abord
why-drawing-damaged = ce n’est pas un fichier SVG, ou il est endommagé ({ $why })
why-drawing-no-size = le dessin n’a pas de taille
why-drawing-wide = le dessin dépasse { $n } pixels de côté
why-drawing-shapes = le dessin a plus de { $n } formes
why-drawing-empty = il n’y a rien dedans que des formes puissent contenir
why-drawing-pdf = ce n’est pas un fichier PDF, ou il est endommagé ({ $why })
why-drawing-locked = le fichier est verrouillé par un mot de passe
why-drawing-postscript = le fichier ne contient pas de PDF ; enregistrez-le à nouveau avec un contenu PDF
why-drawing-slow = la lecture de la page prend trop de temps
why-drawing-layers = le fichier a plus de { $n } calques
why-drawing-psd = ce n’est pas un fichier PSD, ou il est endommagé ({ $why })
why-drawing-lottie = ce n’est pas une animation Lottie, ou elle est endommagée ({ $why })
why-picture-too-large = { $w } × { $h } dépasse ce que la carte graphique peut dessiner
why-too-deep = les compositions sont imbriquées trop profondément
why-too-many-layers = il y a trop de calques dans l’image
why-no-comp = la composition n’est plus dans le projet
why-kept = { $why } ; le résultat est dans { $file }
status-no-letters = Il n’y a pas de lettres ici
text-shapes-name = { $name }, contours
text-masks-name = { $name }, masques
status-masks-plain = Les masques n’ont qu’une couleur : les contours des lettres, les autres couleurs ou les masques du texte manquent

hint-select = Clic : choisir un calque. Glisser : le déplacer. Clic droit : ce qu’on peut en faire
hint-pen = Clic : angle. Glisser : point lisse. Clic sur le premier point : fermer le tracé
hint-pick = Clic : prendre la couleur à cet endroit. Échap : la laisser telle quelle
hint-pick-objects = Clic : ajouter ou retirer l’objet. Échap : terminer
hint-figure = Glissez pour dessiner. Sur un calque choisi avec image, cela fait un masque
hint-text = Clic : ligne de texte, ou dans un texte existant. Glisser : cadre de texte
hint-ruler = Cliquer ou glisser : aller à un autre moment. Shift : aligner sur les images clés et les marqueurs
hint-bar = Glisser : déplacer le calque dans le temps. Glisser un bout : le raccourcir, avec Alt : l’étirer avec ses images clés. Shift : aligner sur les images clés et les marqueurs
hint-key = Glisser : déplacer. Shift : aligner sur d’autres images clés. Alt : étirer celles choisies. Ctrl ou Cmd : laisser une copie. Clic droit : plus
hint-ground = Glisser : choisir des images clés dans un cadre. Shift : les ajouter au choix
hint-property = Clic : choisir. Double clic : choisir ses images clés
hint-row = Clic : choisir. Glisser : changer l’ordre. Double clic : nom. Clic droit : plus
hint-navigator = Glisser : déplacer la partie visible
hint-number = Glisser de côté : changer le nombre. Clic : le saisir
hint-comp = Clic : ouvrir. Clic droit : plus
hint-footage = Double clic : ajouter à la composition. Clic droit : plus
