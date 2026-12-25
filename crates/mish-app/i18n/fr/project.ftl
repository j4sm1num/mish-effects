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
comp-blur-samples = Échantillons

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
footage-alpha = Transparence
footage-alpha-straight = Directe
footage-alpha-premultiplied = Prémultipliée
footage-alpha-ignore = Ignorer
footage-fields = Vidéo entrelacée
footage-fields-off = Non
footage-fields-upper = Trame supérieure d’abord
footage-fields-lower = Trame inférieure d’abord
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
