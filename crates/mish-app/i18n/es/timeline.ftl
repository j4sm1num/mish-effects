# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count = { $n ->
        [one] { $n } capa
       *[other] { $n } capas
    }

timeline-layer-name = Nombre de la capa
timeline-type = Tipo
timeline-search = Buscar capas y propiedades
timeline-split-how = Seleccione una capa que cruce el fotograma actual
timeline-snap-on = Ajuste activado (mantenga la tecla principal para arrastrar libremente)
timeline-snap-off = Ajuste desactivado (mantenga la tecla principal para ajustar)
timeline-waveform = Forma de onda
timeline-work-area = Área de trabajo: arrastre para definir el intervalo de vista previa y procesamiento
timeline-keyframes = { $n ->
        [one] un fotograma clave
       *[other] { $n } fotogramas clave
    }
timeline-hide-shy = Ocultar las capas tímidas de la lista
timeline-motion-blur = Desenfoque de movimiento para las capas que lo tienen activado
timeline-show-switches = Mostrar los conmutadores de las capas
timeline-show-modes = Mostrar modos de fusión, mates y capas principales
timeline-show-times = Mostrar cuánto tarda en dibujarse cada capa
profile-ms = { $n } ms
profile-cpu = Preparación (decodificación, texto, trazados): { $time }
profile-gpu = Dibujo: { $time }
profile-total = Todas las capas, sin usar la caché: { $time }
profile-error = Sin medir: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Animar: añadir un fotograma clave aquí o quitarlos todos
timeline-graph-on = Mostrar el editor de gráficos
timeline-graph-off = Mostrar las barras de las capas

graph-value = Valor
graph-speed = Velocidad
graph-fit = Ajustar
graph-fit-tip = Ajustar la vista a los fotogramas clave seleccionados, o a todos
graph-auto-height = Altura automática
graph-auto-height-tip = Mantener todas las curvas a la vista (la rueda mueve los valores y con Alt los amplía)
graph-empty = Seleccione una propiedad, o una capa con fotogramas clave, para ver sus curvas

null-default-name = Nulo { $n }

adjustment-default-name = Capa de ajuste { $n }

solid-default-name = Sólido { $n }
shape-default-name = Capa de forma { $n }
shape-numbered = { $name } { $n }
shape-group = Grupo
shape-rectangle = Rectángulo
shape-ellipse = Elipse
shape-polygon = Polígono
shape-star = Estrella
shape-path = Trazado
shape-fill = Relleno
shape-stroke = Trazo
shape-visible = Visible
shape-corners = Forma
shape-paint = Pintura
shape-paint-color = Color
shape-paint-linear = Degradado lineal
shape-paint-radial = Degradado radial
shape-rule = Solapamientos
shape-rule-non-zero = Rellenos
shape-rule-even-odd = Rellenos uno sí y uno no
shape-cap = Extremos
shape-cap-butt = Planos
shape-cap-round = Redondos
shape-cap-square = Cuadrados
shape-join = Esquinas
shape-join-miter = En inglete
shape-join-round = Redondas
shape-join-bevel = Biseladas
shape-width = Anchura
shape-width-even = Uniforme
shape-width-taper = Afinada
shape-width-wave = En ondas
shape-width-both = Afinada y en ondas
shape-trim = Recortar trazados
shape-trim-order = Trazados
shape-trim-each = Cada uno por separado
shape-trim-row = Uno tras otro
shape-repeat = Repetidor
shape-copies = Las copias van
shape-copies-below = Debajo del original
shape-copies-above = Encima del original
shape-merge = Combinar trazados
shape-merge-mode = Resultado
shape-merge-add = Unión
shape-merge-subtract = El primero sin los demás
shape-merge-intersect = Donde todos se solapan
shape-merge-exclude = Donde no se solapan
shape-merge-merge = Juntos tal como están
shape-offset = Desplazar trazados
shape-round-corners = Redondear esquinas
shape-zig-zag = Zigzag
shape-new-points = Puntos nuevos
shape-new-corner = Esquinas
shape-new-smooth = Suaves
shape-pucker = Contraer y engordar
shape-twist = Torcer
shape-wiggle-path = Ondular trazados
shape-wiggle-transform = Ondular transformación

mask-name = Máscara
mask-new = Máscara nueva
mask-mode = Modo de máscara
mask-inverted = Invertida
mask-none = Ninguno
mask-add = Sumar
mask-subtract = Restar
mask-intersect = Intersección
mask-lighten = Aclarar
mask-darken = Oscurecer
mask-difference = Diferencia

part-rename = Cambiar nombre
part-up = Subir
part-down = Bajar
part-top = Arriba del todo
part-bottom = Abajo del todo
part-add = Añadir
part-closed = Trazado cerrado
part-corner = Vértice
part-smooth = Suave
part-delete-vertices = Eliminar vértices

layer-solid = Sólido
layer-footage = Material
layer-comp = Composición
layer-null = Nulo
layer-shape = Forma
layer-text = Texto
layer-camera = Cámara
layer-light = Luz
layer-model = Modelo 3D

switch-video = Vídeo
switch-sound = Sonido
switch-solo = Solo: únicamente se ven y se oyen estas capas
switch-shy = Tímida: el botón de arriba oculta estas capas de la lista
switch-collapse = Contraer: las capas de dentro conservan su calidad y se mezclan con las de fuera
switch-motion-blur = Desenfoque de movimiento
switch-adjustment = Capa de ajuste: cambia lo que hay debajo en lugar de taparlo
switch-guide = Capa de guía: se ve aquí, pero no en las exportaciones
switch-lock = Bloquear

stretch-title = Expansión de tiempo
stretch-factor = Factor de expansión
stretch-length = dura { $n } s
stretch-hold = Permanece en su sitio
stretch-hold-start = El inicio de la capa
stretch-hold-now = El fotograma actual
stretch-hold-end = El final de la capa
stretch-ok = Expandir

precompose-default-name = Precomp { $n }
precompose-title = Precomponer
precompose-what = Qué pasa a la composición nueva
precompose-layers = Las capas con todos sus ajustes
precompose-layers-hint = Los fotogramas clave, los modos y los mates van con ellas. La composición nueva tiene el tamaño y la duración de esta.
precompose-source = Solo el origen
precompose-source-hint = Para una sola capa: sus fotogramas clave y ajustes se quedan aquí. La composición nueva tiene el tamaño y la duración del origen.
precompose-open = Abrir la composición nueva
precompose-ok = Precomponer

marker-comment = Comentario
marker-length = Duración
marker-delete = Eliminar marcador

column-none = Ninguno
column-blend = Modo de fusión
column-matte = Mate de seguimiento
column-parent = Capa principal
column-source = Reemplazar origen

source-none = No hay material ni composiciones que elegir

column-label = Etiqueta

blend-preserve = Conservar la transparencia subyacente
blend-preserve-tip = La capa solo se ve donde las de debajo son opacas

matte-alpha = Alfa
matte-luma = Luminancia
matte-inverted = Invertido
matte-alpha-inverted = Alfa, invertido
matte-luma-inverted = Luminancia, invertida

label-none = Sin etiqueta
label-red = Rojo
label-orange = Naranja
label-yellow = Amarillo
label-green = Verde
label-teal = Turquesa
label-blue = Azul
label-purple = Morado
label-pink = Rosa
label-select = Seleccionar las capas con esta etiqueta

blend-normal = Normal
blend-dissolve = Disolver
blend-dancing-dissolve = Disolvencia bailarina
blend-darken = Oscurecer
blend-multiply = Multiplicar
blend-color-burn = Subexponer color
blend-classic-color-burn = Subexponer color clásico
blend-linear-burn = Subexposición lineal
blend-darker-color = Color más oscuro
blend-add = Sumar
blend-lighten = Aclarar
blend-screen = Trama
blend-color-dodge = Sobreexponer color
blend-classic-color-dodge = Sobreexponer color clásico
blend-linear-dodge = Sobreexposición lineal
blend-lighter-color = Color más claro
blend-overlay = Superponer
blend-soft-light = Luz suave
blend-hard-light = Luz fuerte
blend-linear-light = Luz lineal
blend-vivid-light = Luz intensa
blend-pin-light = Luz focal
blend-hard-mix = Mezcla definida
blend-difference = Diferencia
blend-classic-difference = Diferencia clásica
blend-exclusion = Exclusión
blend-subtract = Restar
blend-divide = Dividir
blend-hue = Tono
blend-saturation = Saturación
blend-color = Color
blend-luminosity = Luminosidad
blend-stencil-alpha = Plantilla alfa
blend-stencil-luma = Plantilla de luminancia
blend-silhouette-alpha = Silueta alfa
blend-silhouette-luma = Silueta de luminancia
blend-alpha-add = Añadir alfa
blend-luminescent-premul = Premultiplicación luminiscente
prop-animators = Animadores
animator-add = Añadir un animador
animator-name = Animador
animator-on = Activado
animator-range = Intervalo
animator-wiggle = Temblor
animator-around = Gira alrededor de
animator-per = Según
animator-letters = Letras
animator-letters-only = Letras sin espacios
animator-words = Palabras
animator-lines = Líneas
animator-shape = Forma
animator-square = Cuadrado
animator-ramp-up = Subida
animator-ramp-down = Bajada
animator-triangle = Triángulo
animator-round = Redonda
animator-smooth = Suave
animator-together = Con los de arriba
animator-min = El menor
animator-max = El mayor
animator-ends = Límites en
animator-percent = Porcentaje
animator-counted = Letras, palabras, líneas
animator-order = Orden
animator-in-order = Como se lee
animator-by-lot = Aleatorio
animator-directions = Direcciones
animator-apart = Cada una por su cuenta
animator-alike = Iguales
animator-typewriter = Máquina de escribir
animator-fade-letters = Aparición por letras
animator-fade-words = Aparición por palabras
animator-fade-random = Aparición al azar
animator-rise-letters = Ascenso por letras
animator-rise-lines = Ascenso por líneas
animator-grow = Crecimiento
animator-spin-in = Entrada con giro
animator-gather = Reunión
animator-wave = Onda
animator-shake = Sacudida
prop-more-stroke = Trazo añadido
prop-range-start = Inicio
prop-range-end = Fin
prop-range-offset = Desfase
prop-range-from = Primera
prop-range-to = Última
prop-range-shift = Desplazamiento
prop-range-amount = Intensidad
prop-range-smoothness = Suavizado
prop-range-ease-high = Suavizar arriba
prop-range-ease-low = Suavizar abajo
prop-wiggle-most = Máximo
prop-wiggle-least = Mínimo
