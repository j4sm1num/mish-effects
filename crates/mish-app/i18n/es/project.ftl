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
comp-blur-samples = Muestras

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
footage-alpha = Transparencia
footage-alpha-straight = Directa
footage-alpha-premultiplied = Premultiplicada
footage-alpha-ignore = Ignorar
footage-fields = Vídeo entrelazado
footage-fields-off = No
footage-fields-upper = Campo superior primero
footage-fields-lower = Campo inferior primero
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
