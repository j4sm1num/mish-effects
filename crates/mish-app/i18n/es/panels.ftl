# SPDX-License-Identifier: GPL-3.0-only
# Panels other than the timeline and the viewer.

panel-hide = Ocultar panel
panel-divider = Divisor de paneles
panel-project = Proyecto
panel-composition = Composición
panel-timeline = Línea de tiempo
panel-properties = Propiedades
panel-effect-controls = Controles de efectos
panel-expression = Expresión
panel-effects = Efectos y ajustes
panel-render-queue = Cola de procesamiento
panel-align = Alinear
panel-character = Carácter
panel-paragraph = Párrafo
panel-info = Información
panel-audio = Audio
panel-preview = Vista previa

align-to = Alinear con
align-to-comp = Composición
align-to-selection = Selección
align-distribute = Distribuir
align-left = Alinear bordes izquierdos
align-center = Alinear centros en horizontal
align-right = Alinear bordes derechos
align-top = Alinear bordes superiores
align-middle = Alinear centros en vertical
align-bottom = Alinear bordes inferiores

spread-left = Distribuir bordes izquierdos
spread-center = Distribuir centros en horizontal
spread-right = Distribuir bordes derechos
spread-top = Distribuir bordes superiores
spread-middle = Distribuir centros en vertical
spread-bottom = Distribuir bordes inferiores

empty-no-project = No hay ningún proyecto abierto
empty-open-hint = Abra uno con  mish --open project.mish
empty-project = El proyecto está vacío
empty-project-hint = Importe archivos o suéltelos en la ventana
empty-no-comp = Ninguna composición seleccionada
empty-pick-comp = Elija una en el panel Proyecto
empty-no-layers = No hay capas
empty-no-layer-selected = Ninguna capa seleccionada

info-pointer = Bajo el puntero
info-position = Posición
info-color = Color
info-channels = Canales
info-layer = Capa seleccionada
info-in = Primer fotograma
info-out = Último fotograma
info-duration = Duración

audio-output = Salida
audio-left = I
audio-right = D
audio-layer = Capa seleccionada
audio-no-layer = Seleccione una capa con sonido

preview-playback = Reproducción
preview-range = Intervalo
preview-range-work-area = Área de trabajo
preview-range-whole = Toda la composición
preview-range-from-here = Desde el tiempo actual
preview-loop = En bucle
preview-sound = Reproducir sonido
preview-picture = Imagen
preview-resolution = Resolución
preview-resolution-tip = Las resoluciones bajas se procesan más rápido. La exportación siempre usa el tamaño completo
preview-res-auto = Automática
preview-adaptive = Menor resolución al arrastrar
preview-adaptive-tip = Solo si los fotogramas tardan en seguir al puntero. Vuelve a ser completa al soltar
preview-ahead = Procesar por adelantado en reposo
preview-ahead-tip = Los fotogramas cercanos al actual y luego todo el intervalo, hasta que la memoria de fotogramas esté casi llena

empty-no-text-layer = Ninguna capa de texto seleccionada

footage-audio = audio

prop-anchor = Punto de anclaje
prop-transform = Transformar
prop-position = Posición
prop-position-x = Posición X
prop-position-y = Posición Y
prop-position-z = Posición Z
prop-scale = Escala
prop-rotation = Rotación
prop-opacity = Opacidad
prop-layer-name = Nombre de la capa
prop-text = Texto
prop-font = Fuente
prop-font-style = Estilo de fuente
font-search = Buscar una fuente
font-missing = «{ $font }» no está en este equipo. En su lugar se muestra { $shown }.
prop-font-size = Tamaño
prop-tracking = Tracking
prop-time-remap = Reasignación de tiempo
prop-audio = Audio
prop-audio-levels = Niveles de audio
prop-leading = Interlineado
prop-leading-auto = Auto
prop-baseline-shift = Línea base
prop-char-width = Anchura
prop-char-height = Altura
prop-indent-left = Sangría izquierda
prop-indent-right = Sangría derecha
prop-indent-first = Primera línea
prop-space-before = Espacio anterior
prop-space-after = Espacio posterior
prop-box-size = Tamaño del cuadro
prop-box-position = Posición del cuadro
prop-box-width = Anchura del cuadro
prop-box-height = Altura del cuadro
text-in-box = En un cuadro
text-in-box-tip = Las líneas se parten en los lados del cuadro. Con la herramienta Texto, sus tiradores cambian el tamaño.
text-left-out = { $n ->
        [one] { $n } línea no cabe en el cuadro
       *[other] { $n } líneas no caben en el cuadro
    }
prop-fill = Relleno
prop-stroke-color = Color del trazo
text-stroke-above = Trazo sobre el relleno
values-mixed = Varios
prop-justify = Alineación
prop-solid = Sólido
prop-color = Color
prop-masks = Máscaras
prop-effects = Efectos
prop-contents = Contenido
prop-path = Trazado
prop-path-vertices = { $n ->
        [one] { $n } vértice
       *[other] { $n } vértices
    }
prop-feather = Calado
prop-expansion = Expansión
prop-size = Tamaño
prop-roundness = Redondez
prop-points = Puntas
prop-outer-radius = Radio exterior
prop-inner-radius = Radio interior
prop-outer-roundness = Redondez exterior
prop-inner-roundness = Redondez interior
prop-skew = Sesgo
prop-skew-axis = Eje de sesgo
prop-gradient = Colores
prop-gradient-start = Punto inicial
prop-gradient-end = Punto final
prop-stroke-width = Anchura del trazo
prop-miter-limit = Límite de inglete
prop-dash = Guion
prop-gap = Hueco
prop-dash-offset = Desplazamiento del guion
prop-taper-start = Longitud inicial
prop-taper-start-width = Anchura inicial
prop-taper-start-ease = Suavizado inicial
prop-taper-end = Longitud final
prop-taper-end-width = Anchura final
prop-taper-end-ease = Suavizado final
prop-wave-amount = Intensidad de la onda
prop-wave-length = Longitud de onda
prop-wave-phase = Fase de la onda
prop-vertices = Vértices
vertices-x = Vértices, X
vertices-y = Vértices, Y
vertices-width = Vértices, anchura
vertices-height = Vértices, altura
vertices-feather = Vértices, calado
vertices-turn = Girar los vértices
prop-trim-start = Inicio
prop-trim-end = Fin
prop-trim-offset = Desplazamiento
prop-copies = Copias
prop-copy-offset = Desplazamiento de copias
prop-start-opacity = Opacidad inicial
prop-end-opacity = Opacidad final
prop-radius = Radio
prop-amount = Cantidad
prop-wave-size = Tamaño
prop-ridges = Crestas por segmento
prop-detail = Puntos por segmento
prop-pucker = Fuerza
prop-angle = Ángulo
prop-center = Centro
prop-wiggles = Oscilaciones por segundo
prop-correlation = Correlación
prop-time-phase = Fase en el tiempo
prop-space-phase = Fase a lo largo del trazado
prop-seed = Semilla aleatoria

gradient-add = Haga clic para añadir un color
gradient-stop = Color { $n }
gradient-place = Posición
gradient-delete = Eliminar color

justify-left = Izquierda
justify-center = Centro
justify-right = Derecha
justify-last-left = Justificar, última línea a la izquierda
justify-last-center = Justificar, última línea centrada
justify-last-right = Justificar, última línea a la derecha
justify-all = Justificar todas las líneas

text-default = Título

colour-shade = Saturación y brillo
colour-hue = Tono
colour-hex = Color como texto, por ejemplo #FF8000

expression-button = Expresión. Arrastre hasta otra propiedad para vincularlas
expression-none = Ninguna propiedad elegida
expression-none-hint = Haga clic en = junto a una propiedad para escribirle una expresión
expression-hint = wiggle(2, 30)
expression-on = La expresión está activada
expression-is-off = La expresión está desactivada
expression-link = Arrastre hasta una propiedad o una capa para escribir su nombre
expression-insert = Insertar
expression-remove = Quitar la expresión
expression-apply = Aplicar
expression-gives = Resultado: { $value }
expression-wrong-at = Línea { $line }, columna { $column }: { $why }
expression-problems = { $n ->
    [one] { $n } expresión no funciona
   *[other] { $n } expresiones no funcionan
}
expression-menu-property = Propiedad
expression-menu-layer = Capa
expression-menu-transform = Transformar
expression-menu-comp = Composición
expression-menu-functions = Funciones
