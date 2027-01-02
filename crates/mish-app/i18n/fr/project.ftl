# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = Enregistrer les modifications de { $name } ?
unsaved-body = Vos modifications seront perdues si vous ne les enregistrez pas.
unsaved-save = Enregistrer
unsaved-discard = Ne pas enregistrer

copy-name = { $name } (copie)

in-use-title = { $name } est ouvert dans une autre fenêtre
in-use-body = Deux fenêtres écraseraient le travail l’une de l’autre. Vous pouvez ouvrir une copie de la dernière version enregistrée ; le projet lui-même reste tel quel.
in-use-copy = Ouvrir une copie

unsaved-found-title = Projets jamais enregistrés
unsaved-found-body = Le programme s’est fermé avant l’enregistrement de ces projets. Tout ce qui y a été fait est ici.
unsaved-found-open = Ouvrir
unsaved-found-delete = Supprimer
unsaved-found-sure = Supprimer définitivement ?
unsaved-found-later = Plus tard

versions-title = Versions antérieures
versions-body = Une version s’ouvre sous forme de copie et le projet reste tel quel. Enregistrez la copie où vous voulez.
versions-none = Il n’y en a pas encore. Une version est conservée à chaque enregistrement et pendant que vous travaillez.
versions-open = Ouvrir une copie

comp-title-new = Nouvelle composition
comp-title-edit = Réglages de la composition
comp-name = Nom
comp-size = Taille
comp-width = Largeur
comp-height = Hauteur
comp-rate = Cadence
comp-duration = Durée
comp-frames = { $n ->
        [one] { $n } image
       *[other] { $n } images
    }
comp-background = Arrière-plan
comp-start = Première image
comp-start-hint = heures:minutes:secondes:images
comp-blur = Flou de mouvement
comp-blur-on = Flouter les calques pour lesquels il est activé
comp-blur-angle = Angle d’obturateur
comp-blur-phase = Phase d’obturateur
comp-blur-samples = Échantillons, au moins

project-settings-title = Réglages du projet
project-depth = Profondeur de couleur
project-depth-8 = 8 bits
project-depth-16 = 16 bits
project-depth-32 = 32 bits
project-depth-8-note = Rapide, et suffisant dans la plupart des cas.
project-depth-8-managed = Trop grossier pour la lumière linéaire : des paliers apparaîtront dans les dégradés sombres. Préférez 16 bits.
project-depth-16-note = Dégradés et lueurs réguliers. Occupe deux fois plus de mémoire.
project-depth-32-note = Conserve ce qui est plus clair que le blanc. Occupe quatre fois plus de mémoire.
project-colour = Gestion des couleurs
project-colour-manage = Gérer les couleurs (ACES 2.0)
project-colour-space = Espace de travail colorimétrique
project-colour-on-note = Chaque fichier est converti de son espace colorimétrique vers celui-ci, puis vers celui de l’écran. Les couleurs des calques sont converties lorsque vous activez ou désactivez cette option.
project-colour-off-note = Les couleurs sont affichées telles qu’elles sont dans les fichiers.
project-mixing = Mélange
project-mixing-linear = Mélanger les couleurs en lumière linéaire
project-mixing-note = La transparence, les lueurs et le flou se mélangent comme la lumière. Les compositions faites sans ce réglage auront un autre aspect.
project-mixing-managed = Toujours actif avec la gestion des couleurs.
comp-default-name = Composition { $n }

project-open-comp = Ouvrir
project-add-to-comp = Ajouter à la composition
project-comp-from-footage = Nouvelle composition à partir du métrage
project-rename = Renommer
project-add = Ajouter au projet
project-search = Rechercher
project-search-clear = Effacer la recherche
project-nothing-found = Aucun résultat
project-folder-name = Nouveau dossier
drawing-shape = Forme
drawing-clip = Découpe
drawing-picture = Image
drawing-pattern = Motif
drawing-parts = parties
drawing-not-footage = ce fichier devient une composition avec des calques et ne peut pas remplacer un métrage ; importez-le
drawing-missed-title = Tout n’a pas été repris
drawing-missed-body = Les calques ne peuvent pas contenir ici tout ce que le fichier possède. Le reste est dans sa composition.
drawing-missed-times = { $n ->
        [one] Une fois
       *[other] { $n } fois
    }.
drawing-missed-at = D’abord à « { $name } ».
drawing-left-text = Le texte arrive en contours : des calques de texte l’auraient disposé autrement
drawing-left-font = Une police manque sur cet ordinateur : son texte arrive en contours dans une autre
drawing-left-picture = Les images absentes du fichier ou illisibles sont laissées de côté
drawing-left-pattern = Ce qui est peint avec un motif de trop nombreuses parties est laissé de côté
drawing-left-mask = Un masque n’a pas pu être conservé, on voit donc ce qu’il cachait
drawing-left-filter = Les filtres qu’aucun effet ne peut reproduire ici sont laissés de côté
drawing-left-light = Dans le fichier, des couleurs se mélangent comme de la lumière, ici de la façon habituelle : elles diffèrent un peu
drawing-left-group-opacity = Un groupe transparent est devenu plusieurs calques, chacun transparent pour lui-même
drawing-left-group-blend = Un groupe avec un mode de fusion est devenu plusieurs calques, chacun fusionné pour lui-même
drawing-left-isolation = Ce qui n’était fusionné qu’à l’intérieur de son groupe l’est maintenant aussi avec ce qui se trouve sous le groupe
drawing-left-focal-point = Un dégradé radial dont la lumière était décentrée commence maintenant au centre
drawing-left-spread = Un dégradé qui se répète continue maintenant dans sa dernière couleur
drawing-left-stretched-line = Un dégradé ovale sur un contour est maintenant rond
drawing-left-dashes = Des tirets de plusieurs longueurs, seuls le premier tiret et le premier espace sont répétés
drawing-left-clip = Une découpe n’a pas pu être conservée, on voit donc ce qu’elle coupait
drawing-left-pages = Seule la première page a été reprise
drawing-left-shading = Un dégradé d’un type que les formes n’ont pas ici est venu comme image
drawing-left-knockout = Ce qui, dans un groupe, évidait ce qui était dessous se trouve maintenant par-dessus
drawing-left-adjustment = Les calques qui changent les couleurs de ceux du dessous sont omis
drawing-left-style = Les styles de calque, comme les ombres et les contours, sont omis
drawing-left-range = Un élément visible seulement sur les parties sombres ou claires est maintenant visible partout
drawing-left-through = Un groupe dont les calques se fondaient avec ce qui est dessous est maintenant fondu en entier
drawing-left-inside = Le fond d’un calque était atténué d’une façon que son mode de fusion rend autrement ici
drawing-left-lettering = Le texte est arrivé en image : un calque de texte l’aurait composé autrement
drawing-left-typeface = Une police n’est pas sur cet ordinateur : son texte est arrivé en image
drawing-left-painted = Une forme ou un fond de plusieurs couleurs est arrivé en image
drawing-left-unpainted = Un fond dont le fichier n’a pas les pixels est omis
drawing-left-unknown = Ce qui n’est pas lu ici, comme une caméra ou un son, est laissé de côté
drawing-left-expression = Les valeurs calculées par des expressions n’ont que leurs images clés
drawing-left-animator = Le texte animé lettre par lettre ou le long d’un tracé est devenu un texte simple
drawing-left-depth = Les calques tournés dans l’espace sont à plat
drawing-left-skew = Les calques inclinés sont droits
drawing-left-paint-blend = Les fonds et contours ayant leur propre mode de fusion sont simplement posés sur les autres
drawing-left-other-font = Une police manque sur cet ordinateur : son texte est composé dans une autre
lottie-lost-title = L’animation ne contient pas tout
lottie-lost-body = Le format n’a pas de place pour une partie de la composition. Le reste est dans le fichier.
lottie-lost-expression = Les expressions qui n’ont pas pu être calculées n’ont que leurs images clés
lottie-lost-space = Caméras, lumières et modèles sont omis, et les calques dans l’espace sont à plat
lottie-lost-film = Les films et les séquences d’images sont omis
lottie-lost-picture = Les images illisibles, ou que les lecteurs ne savent pas montrer, sont omises
lottie-lost-sound = Le son est omis
lottie-lost-effect = Les effets que les lecteurs ne dessinent pas sont omis
lottie-lost-adjustment = Les calques d’effets sont omis
lottie-lost-blending = Les modes de fusion absents du format sont devenus normaux
lottie-lost-feather = Les bords doux des masques sont devenus nets
lottie-lost-mask-mode = Les masques combinés d’une façon absente du format sont additionnés
lottie-lost-motion-blur = Le flou de mouvement est omis
lottie-lost-emoji = Les lettres qui sont des images, comme les emoji, sont omises
lottie-lost-forms = Quelque chose change trop souvent de forme : chaque image n’a pas la sienne
project-sequences-title = Images numérotées
project-sequences-body = { $n ->
        [one] Ces images ressemblent à celles d’une même vidéo.
       *[other] Ces images ressemblent à celles de { $n } vidéos.
    }
project-sequences-more = et { $n } de plus
project-sequences-join = { $n ->
        [one] Importer comme séquence
       *[other] Importer comme séquences
    }
project-sequences-separate = Comme images séparées
project-delete-title = Supprimer { $n ->
        [one] { $n } élément
       *[other] { $n } éléments
    } ?
project-delete-body = { $n ->
        [one] { $n } calque affiche ce que vous supprimez et sera supprimé aussi.
       *[other] { $n } calques affichent ce que vous supprimez et seront supprimés aussi.
    } Annuler rétablit tout.
project-delete-all = Tout supprimer

project-missing = { $n ->
        [one] { $n } fichier manquant
       *[other] { $n } fichiers manquants
    }
project-missing-find = Rechercher…
project-fonts-missing = { $n ->
        [one] { $n } police manquante
       *[other] { $n } polices manquantes
    }
project-fonts-show = Afficher
project-file-missing = manquant
project-proxy = proxy
project-proxy-off = Utiliser l’original

footage-title = Réglages du métrage
footage-many = { $n } fichiers
footage-many-hint = Seul ce que vous modifiez ici s’applique à tous
footage-rate-file = Du fichier ({ $rate })
footage-rate-set = Définir
footage-loops = Nombre de lectures
footage-sounds = Pistes sonores
footage-sound-track = Piste { $n }
footage-sound-mono = mono
footage-sound-stereo = stéréo
footage-sound-channels = { $n } canaux
footage-sound-unreadable = illisible
footage-sounds-heard = Pistes entendues : { $n } sur { $all }
footage-layer = Calque du fichier
footage-layer-usual = L’image habituelle
footage-alpha = Transparence
footage-alpha-straight = Directe
footage-alpha-premultiplied = Prémultipliée
footage-alpha-ignore = Ignorer
footage-fields = Vidéo entrelacée
footage-fields-off = Non
footage-fields-upper = Trame supérieure d’abord
footage-fields-lower = Trame inférieure d’abord
footage-film = Film dans la vidéo (pulldown)
footage-film-off = Laisser tel quel
footage-film-from = Retirer, commence à l’image { $n }
footage-pixels = Forme des pixels
footage-pixels-square = Carrés
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC large
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL large
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Anamorphique
footage-colour = Espace colorimétrique
footage-colour-project = Comme le projet
footage-proxy = Proxy
footage-proxy-none = Une copie plus légère pour travailler. Aucune n’est choisie
footage-proxy-choose = Choisir…
footage-proxy-remove = Retirer
