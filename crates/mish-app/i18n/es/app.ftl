# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Sin título

menu-file = Archivo
menu-edit = Edición
menu-tools = Herramientas
menu-comp = Composición
menu-layer = Capa
menu-switches = Conmutadores
menu-layer-time = Tiempo
menu-anim = Animación
menu-view = Ver
menu-time = Tiempo
menu-window = Ventana
menu-workspace = Espacio de trabajo
menu-help = Ayuda

a11y-stopwatch = Animar { $name }
a11y-expression = Expresión de { $name }
a11y-expression-value = { $name } según su expresión: { $value }
a11y-rename = Nombre nuevo de { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marcador en el fotograma { $frame }
a11y-expand = Mostrar las propiedades de { $name }
a11y-keyframe = Fotograma clave de { $name } en el fotograma { $frame }
a11y-handle-in = Tirador de entrada de { $name } en el fotograma { $frame }
a11y-handle-out = Tirador de salida de { $name } en el fotograma { $frame }
a11y-resize = Cambiar el tamaño de { $name } ({ $where })
a11y-resize-box = Cuadro de texto de { $name } ({ $where })
a11y-write-text = Texto en el visor
a11y-rotate = Girar { $name } ({ $where })
a11y-path-key = Fotograma clave de trayectoria de { $name } en el fotograma { $frame }
a11y-tangent-in = Tangente de entrada de { $name } en el fotograma { $frame }
a11y-tangent-out = Tangente de salida de { $name } en el fotograma { $frame }
a11y-vertex = Vértice { $n } de { $name }
a11y-vertex-in = Tangente de entrada del vértice { $n } de { $name }
a11y-vertex-soft = Suavidad en el vértice { $n } de { $name }
a11y-vertex-out = Tangente de salida del vértice { $n } de { $name }

tip-unsaved = Cambios sin guardar

status-recovered = { $n ->
        [one] Se recuperó { $n } cambio sin guardar
       *[other] Se recuperaron { $n } cambios sin guardar
    } del registro{ $skipped ->
        [0] {""}
       *[other] {" "}(no se pudieron aplicar { $skipped })
    }
status-undone = Deshecho: { $what }
status-redone = Rehecho: { $what }
status-saved = Se guardó { $path }
status-save-failed = No se pudo guardar: { $why }
status-saving = Guardando { $path }…
status-save-in-use = No se guardó: { $path } está abierto en otra ventana
status-journal-failed = El registro de recuperación no está disponible: { $why }
status-software-gpu = Procesamiento por software, no se encontró ninguna GPU · { $adapter }
status-no-gpu = No hay procesador gráfico
status-no-sound = Reproducción sin sonido: { $why }
status-no-media = No se puede mostrar el material: falta el asistente multimedia
status-version = v{ $version }  pre-alpha
status-opening = Abriendo { $path }…
status-new-shape-layer = Capa de forma nueva: dibuje en ella con las herramientas junto a la imagen, o añada formas en la línea de tiempo
status-open-failed = No se pudo abrir { $path }: { $why }
status-nothing-to-paste = Estos fotogramas clave no encajan: seleccione una capa no bloqueada con la misma propiedad
status-all-locked = No cambió nada: las capas seleccionadas están bloqueadas
status-nothing-to-split = Seleccione una capa que cruce el fotograma actual y divídala
status-baking = Calculando fotogramas clave…
status-bake-changed = El proyecto cambió mientras tanto y no se crearon fotogramas clave: inténtelo de nuevo
status-bake-failed = No se crearon fotogramas clave: { $why }
status-looking = Buscando archivos para importar…
status-nothing-to-import = No hay nada que importar: ningún archivo de vídeo, imagen o audio
status-items-deleted = { $n ->
        [one] Se eliminó { $n } elemento
       *[other] Se eliminaron { $n } elementos
    }. Deshacer los recupera
status-importing = { $n ->
        [one] Leyendo un archivo
       *[other] Leyendo { $n } archivos
    }…
status-imported = { $n ->
        [one] Se importó un archivo
       *[other] Se importaron { $n } archivos
    }
status-import-failed = { $n ->
        [one] No se pudo importar un archivo
       *[other] No se pudieron importar { $n } archivos
    }: { $why }

drop-hint = Suelte para importar o para abrir un proyecto

button-close = Cerrar
button-cancel = Cancelar
button-ok = Aceptar
button-save = Guardar
button-replace = Reemplazar

size-kb = { $n } KB

ago-now = ahora mismo
ago-minutes = hace { $n } min
ago-hours = hace { $n } h
ago-days = { $n ->
        [one] hace un día
       *[other] hace { $n } días
    }

dialog-open-title = Abrir un proyecto
dialog-save-title = Guardar el proyecto
dialog-import-title = Importar archivos
dialog-import-folder-title = Importar una carpeta
dialog-export-title = Exportar la composición
dialog-filter-project = Proyecto de MISH
dialog-filter-media = Archivos de vídeo, imagen y audio
dialog-filter-all = Todos los archivos

unit-seconds = {" "}s

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Cuadrado
size-vertical = Vertical 9:16
size-4-5 = Retrato 4:5
size-custom = Personalizado

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = Elija un archivo
dialog-find-title = Dónde buscar los archivos que faltan
dialog-table-title = Elija una LUT
dialog-filter-table = Archivos LUT
dialog-collect-title = Dónde poner la carpeta con el proyecto

status-replaced = Archivo reemplazado
status-finding = Buscando los archivos que faltan…
status-found = Se encontraron { $n } de { $all } archivos que faltaban
status-collecting = Copiando archivos: { $percent } %
status-collected = { $n ->
        [one] Se copió { $n } archivo
       *[other] Se copiaron { $n } archivos
    }, { $size }: { $path }
status-collect-missing = { $n ->
        [one] No se encontró { $n } archivo
       *[other] No se encontraron { $n } archivos
    }
status-collect-stopped = Copia detenida, la carpeta nueva se ha eliminado
status-collect-failed = No se reunió el proyecto: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = no se encontró el archivo o la carpeta
why-denied = acceso denegado
why-disk-full = no queda espacio en el disco
why-read-only = el disco es de solo lectura
why-damaged = no es un proyecto de MISH o está dañado ({ $detail })
why-newer = se guardó con una versión más reciente de MISH Effects
why-too-large = el archivo es demasiado grande
why-no-device = no hay ningún dispositivo de sonido
why-device-rate = el dispositivo de sonido funciona a { $rate } Hz, que no se admite
why-helper-missing = falta la parte del programa que lee los medios; vuelva a instalar el programa
why-helper-other = la parte del programa que lee los medios es de otra versión; vuelva a instalar el programa
why-helper-stopped = la lectura de medios se interrumpió de forma inesperada
why-file-crashes = el decodificador falla con este archivo y se omite
why-too-slow = la lectura tardó más de { $secs } s
why-unsupported = el formato no se admite o el archivo está dañado
why-picture-too-large = { $w } × { $h } es más de lo que puede dibujar la tarjeta gráfica
why-too-deep = las composiciones están anidadas a demasiada profundidad
why-too-many-layers = hay demasiadas capas en el fotograma
status-no-letters = No hay letras con las que hacer formas
text-shapes-name = { $name }, contornos
