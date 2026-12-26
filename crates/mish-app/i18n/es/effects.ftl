# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = Desenfocar y enfocar
effects-category-channel = Canales
effects-category-color = Color
effects-category-control = Controles para expresiones
effects-category-distort = Distorsionar
effects-category-generate = Generar
effects-category-noise = Ruido y grano
effects-category-stylize = Estilizar
effects-category-transition = Transiciones

effects-search = Buscar efectos y ajustes
effects-presets = Mis ajustes
effects-apply = Aplicar a las capas seleccionadas
effects-add = Añadir un efecto
effects-on = El efecto está activado
effects-reset = Restablecer
effects-pick-layer = Seleccione una capa con imagen
effects-none = No hay efectos
effects-none-hint = Arrastre uno aquí o añádalo con el signo más
effects-no-picture = Esta capa no tiene imagen que cambiar, pero puede tener controles para expresiones
effects-locked = La capa está bloqueada
effects-unknown = Esta versión del programa no tiene este efecto. En el proyecto se queda como está
effects-preset-title = Guardar ajuste
effects-preset-replaces = Reemplaza el ajuste con este nombre
effects-preset-saved = Ajuste guardado: { $name }
effects-preset-failed = No se pudo cambiar el ajuste: { $why }
effects-delete-preset = Eliminar ajuste
effects-delete-for-good = Eliminar para siempre
effects-broken-presets = { $n ->
    [one] No se puede leer { $n } archivo de ajustes
   *[other] No se pueden leer { $n } archivos de ajustes
}

curve-add = Añadir un punto
curve-point = Punto { $n }
curve-input = Entrada
curve-output = Salida
curve-delete = Eliminar punto
curve-straight = Enderezar

table-choose = Elegir un archivo…
table-missing = No se encontró { $file }, el efecto no cambia nada
table-unreadable = No se puede leer { $file } como LUT, el efecto no cambia nada

effect-directional_blur = Desenfoque direccional
effect-directional_blur-direction = Dirección
effect-directional_blur-length = Longitud

effect-gaussian_blur = Desenfoque gaussiano
effect-gaussian_blur-radius = Radio
effect-gaussian_blur-directions = Direcciones
effect-gaussian_blur-directions-both = Ambas
effect-gaussian_blur-directions-across = Horizontal
effect-gaussian_blur-directions-down = Vertical
effect-gaussian_blur-keep_shape = Mantener borde

effect-lens_blur = Desenfoque de lente
effect-lens_blur-radius = Radio
effect-lens_blur-shape = Forma del iris
effect-lens_blur-shape-circle = Círculo
effect-lens_blur-shape-three = 3 hojas
effect-lens_blur-shape-four = 4 hojas
effect-lens_blur-shape-five = 5 hojas
effect-lens_blur-shape-six = 6 hojas
effect-lens_blur-shape-seven = 7 hojas
effect-lens_blur-shape-eight = 8 hojas
effect-lens_blur-rotation = Rotación
effect-lens_blur-roundness = Redondez
effect-lens_blur-highlights = Ganancia luces
effect-lens_blur-threshold = Umbral de luces
effect-map_blur = Desenfoque por mapa
effect-map_blur-radius = Radio
effect-map_blur-map = Capa de mapa
effect-map_blur-place = Lugar del mapa
effect-map_blur-place-stretched = Estirado sobre la capa
effect-map_blur-place-in_place = En su sitio
effect-map_blur-invert = Desenfocar lo oscuro

effect-sharpen = Enfocar
effect-sharpen-amount = Cantidad
effect-sharpen-radius = Radio
effect-sharpen-threshold = Umbral

effect-spin_blur = Desenfoque giratorio
effect-spin_blur-center = Centro
effect-spin_blur-angle = Ángulo

effect-zoom_blur = Desenfoque de zoom
effect-zoom_blur-center = Centro
effect-zoom_blur-amount = Cantidad

effect-color_balance = Equilibrio de color
effect-color_balance-shadow_red = Sombras: Rojo
effect-color_balance-shadow_green = Sombras: Verde
effect-color_balance-shadow_blue = Sombras: Azul
effect-color_balance-middle_red = Medios: Rojo
effect-color_balance-middle_green = Medios: Verde
effect-color_balance-middle_blue = Medios: Azul
effect-color_balance-light_red = Luces: Rojo
effect-color_balance-light_green = Luces: Verde
effect-color_balance-light_blue = Luces: Azul
effect-color_balance-keep_light = Conservar luminosidad

effect-curves = Curvas
effect-curves-all = Todos los colores
effect-curves-red = Rojo
effect-curves-green = Verde
effect-curves-blue = Azul
effect-curves-alpha = Alfa

effect-exposure = Exposición
effect-exposure-stops = Pasos
effect-exposure-offset = Desplazamiento
effect-exposure-gamma = Gamma

effect-hue_saturation = Tono/Saturación
effect-hue_saturation-range = Colores
effect-hue_saturation-range-all = Todos
effect-hue_saturation-range-reds = Rojos
effect-hue_saturation-range-yellows = Amarillos
effect-hue_saturation-range-greens = Verdes
effect-hue_saturation-range-cyans = Cianes
effect-hue_saturation-range-blues = Azules
effect-hue_saturation-range-magentas = Magentas
effect-hue_saturation-hue = Tono
effect-hue_saturation-saturation = Saturación
effect-hue_saturation-lightness = Claridad
effect-hue_saturation-colorize = Colorear

effect-levels = Niveles
effect-levels-channel = Canal
effect-levels-channel-all = Todos los colores
effect-levels-channel-red = Rojo
effect-levels-channel-green = Verde
effect-levels-channel-blue = Azul
effect-levels-channel-alpha = Alfa
effect-levels-black = Negro de entrada
effect-levels-white = Blanco de entrada
effect-levels-gamma = Gamma
effect-levels-out_black = Negro de salida
effect-levels-out_white = Blanco de salida
effect-levels-clip_black = Recortar negros
effect-levels-clip_white = Recortar blancos

effect-lut = Aplicar LUT
effect-lut-file = Archivo
effect-lut-amount = Cantidad

effect-photo_filter = Filtro de fotografía
effect-photo_filter-color = Color
effect-photo_filter-density = Densidad
effect-photo_filter-keep_light = Conservar luminosidad

effect-tint = Tinte
effect-tint-black = El negro pasa a
effect-tint-white = El blanco pasa a
effect-tint-amount = Cantidad

effect-tritone = Tritono
effect-tritone-shadows = Sombras
effect-tritone-middle = Medios tonos
effect-tritone-highlights = Luces
effect-tritone-amount = Cantidad

effect-fill = Relleno
effect-fill-color = Color
effect-fill-amount = Cantidad

effect-four_colors = Degradado de 4 colores
effect-four_colors-point_1 = Punto 1
effect-four_colors-color_1 = Color 1
effect-four_colors-point_2 = Punto 2
effect-four_colors-color_2 = Color 2
effect-four_colors-point_3 = Punto 3
effect-four_colors-color_3 = Color 3
effect-four_colors-point_4 = Punto 4
effect-four_colors-color_4 = Color 4
effect-four_colors-softness = Suavidad
effect-four_colors-scatter = Dispersión
effect-four_colors-amount = Cantidad

effect-gradient = Degradado
effect-gradient-start = Inicio
effect-gradient-start_color = Color inicial
effect-gradient-end = Fin
effect-gradient-end_color = Color final
effect-gradient-shape = Forma
effect-gradient-shape-linear = Degradado lineal
effect-gradient-shape-radial = Degradado radial
effect-gradient-scatter = Dispersión
effect-gradient-amount = Cantidad

effect-drop_shadow = Sombra paralela
effect-drop_shadow-color = Color
effect-drop_shadow-opacity = Opacidad
effect-drop_shadow-direction = Dirección
effect-drop_shadow-distance = Distancia
effect-drop_shadow-softness = Suavidad
effect-drop_shadow-only = Solo la sombra

effect-glow = Resplandor
effect-glow-threshold = Umbral
effect-glow-radius = Radio
effect-glow-intensity = Intensidad
effect-glow-colors = Colores
effect-glow-colors-own = De la capa
effect-glow-colors-chosen = Elegido
effect-glow-color = Color
effect-glow-mode = Modo
effect-glow-mode-add = Sumar
effect-glow-mode-screen = Trama
effect-glow-only = Solo el resplandor

effect-mirror = Espejo
effect-mirror-center = Centro
effect-mirror-angle = Ángulo

effect-offset = Desplazamiento
effect-offset-center = Centro nuevo
effect-offset-original = Mezcla original

effect-gradient_wipe = Barrido de degradado
effect-gradient_wipe-completion = Progreso
effect-gradient_wipe-softness = Suavidad
effect-gradient_wipe-invert = Claros primero
effect-gradient_wipe-map = Capa de mapa
effect-gradient_wipe-place = Lugar del mapa
effect-gradient_wipe-place-stretched = Estirado sobre la capa
effect-gradient_wipe-place-in_place = En su sitio

effect-linear_wipe = Barrido lineal
effect-linear_wipe-completion = Progreso
effect-linear_wipe-angle = Dirección
effect-linear_wipe-feather = Calado

effect-radial_wipe = Barrido radial
effect-radial_wipe-completion = Progreso
effect-radial_wipe-start = Ángulo inicial
effect-radial_wipe-center = Centro
effect-radial_wipe-way = Sentido
effect-radial_wipe-way-clockwise = Sentido horario
effect-radial_wipe-way-counterclockwise = Sentido antihorario
effect-radial_wipe-way-both = Ambos sentidos
effect-radial_wipe-feather = Calado

effect-motion_tile = Teselado
effect-motion_tile-center = Centro tesela
effect-motion_tile-tile_width = Anchura tesela
effect-motion_tile-tile_height = Altura tesela
effect-motion_tile-output_width = Anchura salida
effect-motion_tile-output_height = Altura salida
effect-motion_tile-mirror = Reflejar bordes
effect-motion_tile-phase = Fase
effect-motion_tile-rows = Desplazar filas

effect-transform = Transformar
effect-transform-anchor = Punto de anclaje
effect-transform-position = Posición
effect-transform-uniform = Proporcional
effect-transform-scale = Escala
effect-transform-scale_width = Escala anchura
effect-transform-skew = Sesgo
effect-transform-skew_axis = Eje de sesgo
effect-transform-rotation = Rotación
effect-transform-opacity = Opacidad

effect-fractal_noise = Ruido fractal
effect-fractal_noise-kind = Tipo
effect-fractal_noise-kind-basic = Básico
effect-fractal_noise-kind-turbulent = Turbulento
effect-fractal_noise-kind-ridged = Crestas
effect-fractal_noise-invert = Invertir
effect-fractal_noise-contrast = Contraste
effect-fractal_noise-brightness = Brillo
effect-fractal_noise-size = Tamaño
effect-fractal_noise-stretch = Estiramiento
effect-fractal_noise-rotation = Rotación
effect-fractal_noise-offset = Desplazamiento
effect-fractal_noise-complexity = Complejidad
effect-fractal_noise-influence = Fuerza detalle
effect-fractal_noise-detail = Tamaño detalle
effect-fractal_noise-evolution = Evolución
effect-fractal_noise-cycle = Ciclo en vueltas
effect-fractal_noise-seed = Semilla aleatoria
effect-fractal_noise-amount = Cantidad

effects-no-layer = Ninguna
effects-this-layer = Esta capa
effects-is-on = Activado
effects-off = Desactivado
effects-names-hint = Uno por línea

effect-angle_control = Control de ángulo
effect-angle_control-angle = Ángulo

effect-checkbox_control = Control de casilla
effect-checkbox_control-checkbox = Casilla

effect-color_control = Control de color
effect-color_control-color = Color

effect-dropdown_menu_control = Control de menú
effect-dropdown_menu_control-menu = Menú
effect-dropdown_menu_control-items = Elementos

effect-layer_control = Control de capa
effect-layer_control-layer = Capa

effect-point_control = Control de punto
effect-point_control-point = Punto

effect-slider_control = Control deslizante
effect-slider_control-slider = Deslizador
