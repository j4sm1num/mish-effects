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
menu-select-keys = Seleccionar fotogramas clave

a11y-stopwatch = Animar { $name }
a11y-expression = Expresión de { $name }
a11y-expression-value = { $name } según su expresión: { $value }
a11y-rename = Nombre nuevo de { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marcador en el fotograma { $frame }
a11y-expand = Mostrar las propiedades de { $name }
a11y-keyframe = Fotograma clave de { $name } en el fotograma { $frame }
a11y-key-before = Fotograma clave anterior de { $name }
a11y-key-here = Fotograma clave de { $name } aquí
a11y-key-after = Fotograma clave siguiente de { $name }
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
status-version = v{ $version }  alpha
status-opening = Abriendo { $path }…
status-new-shape-layer = Capa de forma nueva: dibuje en ella con las herramientas junto a la imagen, o añada formas en la línea de tiempo
status-open-failed = No se pudo abrir { $path }: { $why }
status-nothing-to-paste = Estos fotogramas clave no encajan: seleccione una capa no bloqueada con la misma propiedad
status-all-locked = No cambió nada: las capas seleccionadas están bloqueadas
status-nothing-to-split = Seleccione una capa que cruce el fotograma actual y divídala
status-baking = Calculando fotogramas clave…
status-lottie = Escribiendo la animación…
status-lottie-done = Escrito: { $name }, { $size } KB
status-lottie-failed = No se pudo escribir la animación: { $why }
status-bake-changed = El proyecto cambió mientras tanto y no se crearon fotogramas clave: inténtelo de nuevo
status-bake-failed = No se crearon fotogramas clave: { $why }
status-looking = Buscando archivos para importar…
status-nothing-to-import = No hay nada que importar: ningún archivo de vídeo, imagen o audio
status-items-deleted = { $n ->
        [one] Se eliminó { $n } elemento
       *[other] Se eliminaron { $n } elementos
    }. Deshacer los recupera
status-deleted = Eliminado: { $names }. Deshacer lo recupera todo
status-importing = { $n ->
        [one] Leyendo un archivo
       *[other] Leyendo { $n } archivos
    }…
status-imported = { $n ->
        [one] Se importó un archivo
       *[other] Se importaron { $n } archivos
    }
status-imported-sounds = Hay varias pistas de sonido; en «{ $where }» se elige cuáles suenan
status-imported-film = Se encontró cine en los campos y se recuperó; se cambia en «{ $where }»
status-imported-layers = El archivo tiene varias capas; en «{ $where }» se elige cuál se ve
status-imported-multiplied = Parece que los colores están premultiplicados; se cambia en «{ $where }»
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
dialog-filter-picture = Imágenes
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
status-proxy = Creando proxies: { $percent } %
status-proxy-more = en espera: { $n }
status-proxy-made = { $name } se muestra ahora desde su proxy. El procesado se hace desde el propio archivo
status-proxy-lost = Fotogramas que no se pudieron leer: { $n }
status-proxy-stopped = Creación de proxies detenida, el inacabado se ha eliminado
status-proxy-failed = No se pudo crear el proxy de { $name }: { $why }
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
why-drawing-large = el dibujo ocupa más de { $n } MB
why-drawing-packed = es un SVG comprimido; descomprímalo primero
why-drawing-damaged = no es un archivo SVG o está dañado ({ $why })
why-drawing-no-size = el dibujo no tiene tamaño
why-drawing-wide = el dibujo mide más de { $n } píxeles de lado
why-drawing-shapes = el dibujo tiene más de { $n } formas
why-drawing-empty = no hay nada en él que las formas puedan contener
why-drawing-pdf = no es un archivo PDF o está dañado ({ $why })
why-drawing-locked = el archivo está bloqueado con una contraseña
why-drawing-postscript = el archivo no contiene un PDF; guárdelo de nuevo con contenido PDF
why-drawing-slow = la lectura de la página tarda demasiado
why-drawing-layers = el archivo tiene más de { $n } capas
why-drawing-psd = no es un archivo PSD, o está dañado ({ $why })
why-drawing-lottie = no es una animación Lottie, o está dañada ({ $why })
why-picture-too-large = { $w } × { $h } es más de lo que puede dibujar la tarjeta gráfica
why-too-deep = las composiciones están anidadas a demasiada profundidad
why-too-many-layers = hay demasiadas capas en el fotograma
why-no-comp = la composición ya no está en el proyecto
why-kept = { $why }; el resultado está en { $file }
status-no-letters = Aquí no hay letras
text-shapes-name = { $name }, contornos
text-masks-name = { $name }, máscaras
status-masks-plain = Las máscaras tienen un solo color: faltan los contornos de las letras, otros colores o las máscaras del texto

hint-select = Clic: elegir una capa. Arrastrar: moverla. Clic derecho: qué se puede hacer
hint-pen = Clic: esquina. Arrastrar: punto suave. Clic en el primer punto: cerrar el trazado
hint-pick = Clic: tomar el color de ahí. Esc: dejarlo como estaba
hint-pick-objects = Clic: añadir o quitar el objeto. Esc: terminar
hint-figure = Arrastre para dibujar. En una capa elegida con imagen será una máscara
hint-text = Clic: línea de texto, o dentro de una que ya hay. Arrastrar: cuadro de texto
hint-ruler = Clic o arrastrar: ir a otro momento. Shift: ajustar a fotogramas clave y marcadores
hint-bar = Arrastrar: mover la capa en el tiempo. Arrastrar un extremo: recortarla, con Alt: expandirla con sus fotogramas clave. Shift: ajustar a fotogramas clave y marcadores
hint-key = Arrastrar: mover. Shift: ajustar a otros fotogramas clave. Alt: estirar los elegidos. Ctrl o Cmd: dejar una copia. Clic derecho: más
hint-ground = Arrastrar: elegir fotogramas clave con un recuadro. Shift: añadirlos a los elegidos
hint-property = Clic: elegir. Doble clic: elegir sus fotogramas clave
hint-row = Clic: elegir. Arrastrar: cambiar el orden. Doble clic: nombre. Clic derecho: más
hint-navigator = Arrastrar: mover la parte visible
hint-number = Arrastrar de lado: cambiar el número. Clic: escribirlo
hint-comp = Clic: abrir. Clic derecho: más
hint-footage = Doble clic: añadir a la composición. Clic derecho: más
