# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = ¿Guardar los cambios de { $name }?
unsaved-body = Los cambios se perderán si no los guarda.
unsaved-save = Guardar
unsaved-discard = No guardar

copy-name = { $name } (copia)

in-use-title = { $name } está abierto en otra ventana
in-use-body = Dos ventanas sobrescribirían el trabajo la una de la otra. Puede abrir una copia de la última versión guardada; el proyecto en sí queda como está.
in-use-copy = Abrir una copia

unsaved-found-title = Proyectos que nunca se guardaron
unsaved-found-body = El programa se cerró antes de guardar estos proyectos. Todo lo que se hizo en ellos está aquí.
unsaved-found-open = Abrir
unsaved-found-delete = Eliminar
unsaved-found-sure = ¿Eliminar para siempre?
unsaved-found-later = Más tarde

versions-title = Versiones anteriores
versions-body = Una versión se abre como copia y el proyecto queda como está. Guarde la copia donde quiera.
versions-none = Todavía no hay ninguna. Se conserva una cada vez que guarda y mientras trabaja.
versions-open = Abrir una copia

comp-title-new = Composición nueva
comp-title-edit = Ajustes de composición
comp-name = Nombre
comp-size = Tamaño
comp-width = Anchura
comp-height = Altura
comp-rate = Velocidad de fotogramas
comp-duration = Duración
comp-frames = { $n ->
        [one] { $n } fotograma
       *[other] { $n } fotogramas
    }
comp-background = Fondo
comp-start = Primer fotograma
comp-start-hint = horas:minutos:segundos:fotogramas
comp-blur = Desenfoque de movimiento
comp-blur-on = Desenfocar las capas que lo tienen activado
comp-blur-angle = Ángulo del obturador
comp-blur-phase = Fase del obturador
comp-blur-samples = Muestras, mínimo

project-settings-title = Ajustes del proyecto
project-depth = Profundidad de color
project-depth-8 = 8 bits
project-depth-16 = 16 bits
project-depth-32 = 32 bits
project-depth-8-note = Rápido y suficiente para casi todo.
project-depth-8-managed = Demasiado basto para la luz lineal: los degradados oscuros mostrarán escalones. Es mejor 16 bits.
project-depth-16-note = Degradados y resplandores suaves. Ocupa el doble de memoria.
project-depth-32-note = Conserva lo que es más brillante que el blanco. Ocupa cuatro veces más memoria.
project-colour = Gestión del color
project-colour-manage = Gestionar el color (ACES 2.0)
project-colour-space = Espacio de trabajo de color
project-colour-on-note = Cada archivo se convierte de su espacio de color a este y, al final, al de la pantalla. Los colores de las capas se convierten al activar o desactivar esta opción.
project-colour-off-note = Los colores se muestran tal como están en los archivos.
project-mixing = Mezcla
project-mixing-linear = Mezclar los colores en luz lineal
project-mixing-note = La transparencia, los resplandores y el desenfoque se mezclan como la luz. Las composiciones hechas sin esto se verán distintas.
project-mixing-managed = Siempre es así con la gestión del color.
comp-default-name = Composición { $n }

project-open-comp = Abrir
project-add-to-comp = Añadir a la composición
project-comp-from-footage = Composición nueva a partir del material
project-rename = Cambiar nombre
project-add = Añadir al proyecto
project-search = Buscar
project-search-clear = Borrar la búsqueda
project-nothing-found = No se encontró nada
project-folder-name = Carpeta nueva
drawing-shape = Forma
drawing-clip = Recorte
drawing-picture = Imagen
drawing-pattern = Motivo
drawing-parts = partes
drawing-not-footage = este archivo se convierte en una composición con capas y no puede ocupar el lugar de un metraje; impórtelo
drawing-missed-title = No todo se ha trasladado
drawing-missed-body = Las capas no pueden contener aquí todo lo que tiene el archivo. El resto está en su composición.
drawing-missed-times = { $n ->
        [one] Una vez
       *[other] { $n } veces
    }.
drawing-missed-at = Primero en «{ $name }».
drawing-left-text = El texto ha llegado como contornos: las capas de texto lo habrían colocado de otro modo
drawing-left-font = Falta una fuente en este equipo: su texto ha llegado como contornos en otra
drawing-left-picture = Las imágenes que no están en el archivo o no se pueden leer se han omitido
drawing-left-pattern = Lo que está pintado con un motivo de demasiadas partes se ha omitido
drawing-left-mask = Una máscara no se ha podido conservar, así que se ve lo que ocultaba
drawing-left-filter = Los filtros que ningún efecto puede repetir aquí se han omitido
drawing-left-light = En el archivo algunos colores se mezclan como luz y aquí del modo habitual, así que difieren un poco
drawing-left-group-opacity = Un grupo transparente se ha convertido en varias capas, cada una transparente por sí misma
drawing-left-group-blend = Un grupo con modo de fusión se ha convertido en varias capas, cada una fusionada por sí misma
drawing-left-isolation = Lo que solo se fusionaba dentro de su grupo ahora se fusiona también con lo que hay debajo del grupo
drawing-left-focal-point = Un degradado radial con la luz fuera del centro ahora empieza en el centro
drawing-left-spread = Un degradado que se repite ahora continúa con su último color
drawing-left-stretched-line = Un degradado ovalado sobre un trazo ahora es redondo
drawing-left-dashes = De guiones de varias longitudes solo se repiten el primer guion y el primer hueco
drawing-left-clip = No se ha podido conservar un recorte, así que se ve lo que cortaba
drawing-left-pages = Solo se ha traído la primera página
drawing-left-shading = Un degradado de un tipo que las formas no tienen aquí ha llegado como imagen
drawing-left-knockout = Lo que en un grupo recortaba lo que tenía debajo ahora queda encima
drawing-left-adjustment = Se omiten las capas que cambian los colores de las que tienen debajo
drawing-left-style = Se omiten los estilos de capa, como sombras y trazos
drawing-left-range = Algo que solo se veía sobre partes oscuras o claras ahora se ve en todas partes
drawing-left-through = Un grupo cuyas capas se fusionaban con lo que hay debajo ahora se fusiona entero
drawing-left-inside = El relleno de una capa estaba atenuado de un modo que con su modo de fusión aquí se ve distinto
drawing-left-lettering = El texto llegó como imagen: una capa de texto lo habría compuesto de otra forma
drawing-left-typeface = Una fuente no está en este equipo: su texto llegó como imagen
drawing-left-painted = Una forma o un relleno de más de un color llegó como imagen
drawing-left-unpainted = Se omite un relleno del que el archivo no tiene píxeles
drawing-left-unknown = Lo que aquí no se lee, como una cámara o un sonido, se ha omitido
drawing-left-expression = Los valores que calculan las expresiones solo tienen sus fotogramas clave
drawing-left-animator = El texto que se mueve letra a letra o por un trazado ha llegado como texto simple
drawing-left-depth = Las capas giradas en el espacio están planas
drawing-left-skew = Las capas inclinadas están rectas
drawing-left-paint-blend = Los rellenos y trazos con modo de fusión propio quedan simplemente encima de los demás
drawing-left-other-font = Falta una fuente en este equipo: su texto está compuesto en otra
lottie-lost-title = La animación no lo contiene todo
lottie-lost-body = El formato no tiene sitio para parte de la composición. El resto está en el archivo.
lottie-lost-expression = Las expresiones que no se pudieron calcular solo tienen sus fotogramas clave
lottie-lost-space = Las cámaras, las luces y los modelos se omiten, y las capas en el espacio quedan planas
lottie-lost-film = Las películas y las secuencias de imágenes se omiten
lottie-lost-picture = Las imágenes que no se pueden leer o que los reproductores no muestran se omiten
lottie-lost-sound = El sonido se omite
lottie-lost-effect = Los efectos que los reproductores no dibujan se omiten
lottie-lost-adjustment = Las capas de ajuste se omiten
lottie-lost-blending = Los modos de fusión que el formato no tiene pasan a ser normales
lottie-lost-feather = Los bordes suaves de las máscaras son ahora duros
lottie-lost-mask-mode = Las máscaras unidas de un modo que el formato no tiene se suman
lottie-lost-motion-blur = El desenfoque de movimiento se omite
lottie-lost-emoji = Las letras que son imágenes, como los emoji, se omiten
lottie-lost-forms = Algo cambia de forma con demasiada frecuencia: no cada fotograma tiene la suya
project-sequences-title = Imágenes numeradas
project-sequences-body = { $n ->
        [one] Estas imágenes parecen los fotogramas de un vídeo.
       *[other] Estas imágenes parecen los fotogramas de { $n } vídeos.
    }
project-sequences-more = y { $n } más
project-sequences-join = { $n ->
        [one] Importar como secuencia
       *[other] Importar como secuencias
    }
project-sequences-separate = Como imágenes sueltas
project-delete-title = ¿Eliminar { $n ->
        [one] { $n } elemento
       *[other] { $n } elementos
    }?
project-delete-body = { $n ->
        [one] { $n } capa muestra lo que va a eliminar y también se eliminará.
       *[other] { $n } capas muestran lo que va a eliminar y también se eliminarán.
    } Deshacer lo recupera todo.
project-delete-all = Eliminar todo

project-missing = { $n ->
        [one] Falta { $n } archivo
       *[other] Faltan { $n } archivos
    }
project-missing-find = Buscar…
project-fonts-missing = { $n ->
        [one] Falta { $n } fuente
       *[other] Faltan { $n } fuentes
    }
project-fonts-show = Mostrar
project-file-missing = no está
project-proxy = proxy
project-proxy-off = Usar el original

footage-title = Ajustes del material
footage-many = { $n } archivos
footage-many-hint = Solo lo que cambie aquí se aplica a todos
footage-rate-file = Del archivo ({ $rate })
footage-rate-set = Definir
footage-loops = Veces que se reproduce
footage-sounds = Pistas de sonido
footage-sound-track = Pista { $n }
footage-sound-mono = mono
footage-sound-stereo = estéreo
footage-sound-channels = { $n } canales
footage-sound-unreadable = no se puede leer
footage-sounds-heard = Pistas que suenan: { $n } de { $all }
footage-layer = Capa del archivo
footage-layer-usual = La imagen habitual
footage-alpha = Transparencia
footage-alpha-straight = Directa
footage-alpha-premultiplied = Premultiplicada
footage-alpha-ignore = Ignorar
footage-fields = Vídeo entrelazado
footage-fields-off = No
footage-fields-upper = Campo superior primero
footage-fields-lower = Campo inferior primero
footage-film = Cine en el vídeo (pulldown)
footage-film-off = Dejar como está
footage-film-from = Quitar, empieza en el fotograma { $n }
footage-pixels = Forma del píxel
footage-pixels-square = Cuadrado
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC panorámico
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL panorámico
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Anamórfico
footage-colour = Espacio de color
footage-colour-project = Como el proyecto
footage-proxy = Proxy
footage-proxy-none = Una copia más ligera para trabajar. No se ha elegido ninguna
footage-proxy-choose = Elegir…
footage-proxy-remove = Quitar
