# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = Blur & Sharpen
effects-category-channel = Channels
effects-category-color = Colour
effects-category-control = Expression Controls
effects-category-distort = Distort
effects-category-generate = Generate
effects-category-noise = Noise & Grain
effects-category-stylize = Stylize
effects-category-transition = Transitions

effects-search = Search effects and presets
effects-presets = My Presets
effects-apply = Apply to Selected Layers
effects-add = Add an effect
effects-on = Effect is on
effects-reset = Reset
effects-pick-layer = Select a layer with a picture
effects-none = No effects
effects-none-hint = Drag one here or add it with the plus
effects-no-picture = This layer has no picture to change, but it can have controls for expressions
effects-locked = The layer is locked
effects-unknown = This version of the program does not have this effect. It stays in the project as it is
effects-preset-title = Save Preset
effects-preset-replaces = Replaces the preset with this name
effects-preset-saved = Preset saved: { $name }
effects-preset-failed = The preset could not be changed: { $why }
effects-delete-preset = Delete Preset
effects-delete-for-good = Delete for good
effects-broken-presets = { $n ->
    [one] { $n } preset file cannot be read
   *[other] { $n } preset files cannot be read
}

curve-add = Add a point
curve-point = Point { $n }
curve-input = Input
curve-output = Output
curve-delete = Delete Point
curve-straight = Straighten

table-choose = Choose a file…
table-missing = { $file } was not found, the effect changes nothing
table-unreadable = { $file } cannot be read as a LUT, the effect changes nothing

effect-directional_blur = Directional Blur
effect-directional_blur-direction = Direction
effect-directional_blur-length = Length

effect-gaussian_blur = Gaussian Blur
effect-gaussian_blur-radius = Radius
effect-gaussian_blur-directions = Directions
effect-gaussian_blur-directions-both = Both
effect-gaussian_blur-directions-across = Horizontal
effect-gaussian_blur-directions-down = Vertical
effect-gaussian_blur-keep_shape = Keep Outline

effect-lens_blur = Lens Blur
effect-lens_blur-radius = Radius
effect-lens_blur-shape = Iris Shape
effect-lens_blur-shape-circle = Circle
effect-lens_blur-shape-three = 3 Blades
effect-lens_blur-shape-four = 4 Blades
effect-lens_blur-shape-five = 5 Blades
effect-lens_blur-shape-six = 6 Blades
effect-lens_blur-shape-seven = 7 Blades
effect-lens_blur-shape-eight = 8 Blades
effect-lens_blur-rotation = Rotation
effect-lens_blur-roundness = Roundness
effect-lens_blur-highlights = Highlight Gain
effect-lens_blur-threshold = Highlight Threshold

effect-map_blur = Blur by Map
effect-map_blur-radius = Radius
effect-map_blur-map = Map Layer
effect-map_blur-place = Map Placement
effect-map_blur-place-stretched = Stretched over the Layer
effect-map_blur-place-in_place = In Its Place
effect-map_blur-invert = Dark Is Blurred

effect-sharpen = Sharpen
effect-sharpen-amount = Amount
effect-sharpen-radius = Radius
effect-sharpen-threshold = Threshold

effect-spin_blur = Spin Blur
effect-spin_blur-center = Centre
effect-spin_blur-angle = Angle

effect-zoom_blur = Zoom Blur
effect-zoom_blur-center = Centre
effect-zoom_blur-amount = Amount

effect-color_balance = Colour Balance
effect-color_balance-shadow_red = Shadows: Red
effect-color_balance-shadow_green = Shadows: Green
effect-color_balance-shadow_blue = Shadows: Blue
effect-color_balance-middle_red = Midtones: Red
effect-color_balance-middle_green = Midtones: Green
effect-color_balance-middle_blue = Midtones: Blue
effect-color_balance-light_red = Highlights: Red
effect-color_balance-light_green = Highlights: Green
effect-color_balance-light_blue = Highlights: Blue
effect-color_balance-keep_light = Preserve Luminosity

effect-curves = Curves
effect-curves-all = All Colours
effect-curves-red = Red
effect-curves-green = Green
effect-curves-blue = Blue
effect-curves-alpha = Alpha

effect-exposure = Exposure
effect-exposure-stops = Stops
effect-exposure-offset = Offset
effect-exposure-gamma = Gamma

effect-hue_saturation = Hue/Saturation
effect-hue_saturation-range = Colours
effect-hue_saturation-range-all = All
effect-hue_saturation-range-reds = Reds
effect-hue_saturation-range-yellows = Yellows
effect-hue_saturation-range-greens = Greens
effect-hue_saturation-range-cyans = Cyans
effect-hue_saturation-range-blues = Blues
effect-hue_saturation-range-magentas = Magentas
effect-hue_saturation-hue = Hue
effect-hue_saturation-saturation = Saturation
effect-hue_saturation-lightness = Lightness
effect-hue_saturation-colorize = Colorize

effect-levels = Levels
effect-levels-channel = Channel
effect-levels-channel-all = All Colours
effect-levels-channel-red = Red
effect-levels-channel-green = Green
effect-levels-channel-blue = Blue
effect-levels-channel-alpha = Alpha
effect-levels-black = Input Black
effect-levels-white = Input White
effect-levels-gamma = Gamma
effect-levels-out_black = Output Black
effect-levels-out_white = Output White
effect-levels-clip_black = Clip Below Black
effect-levels-clip_white = Clip Above White

effect-lut = Apply LUT
effect-lut-file = File
effect-lut-amount = Amount

effect-photo_filter = Photo Filter
effect-photo_filter-color = Colour
effect-photo_filter-density = Density
effect-photo_filter-keep_light = Preserve Luminosity

effect-tint = Tint
effect-tint-black = Black Becomes
effect-tint-white = White Becomes
effect-tint-amount = Amount

effect-tritone = Tritone
effect-tritone-shadows = Shadows
effect-tritone-middle = Midtones
effect-tritone-highlights = Highlights
effect-tritone-amount = Amount

effect-fill = Fill
effect-fill-color = Colour
effect-fill-amount = Amount

effect-four_colors = Four-Colour Gradient
effect-four_colors-point_1 = Point 1
effect-four_colors-color_1 = Colour 1
effect-four_colors-point_2 = Point 2
effect-four_colors-color_2 = Colour 2
effect-four_colors-point_3 = Point 3
effect-four_colors-color_3 = Colour 3
effect-four_colors-point_4 = Point 4
effect-four_colors-color_4 = Colour 4
effect-four_colors-softness = Softness
effect-four_colors-scatter = Scatter
effect-four_colors-amount = Amount

effect-gradient = Gradient
effect-gradient-start = Start
effect-gradient-start_color = Start Colour
effect-gradient-end = End
effect-gradient-end_color = End Colour
effect-gradient-shape = Shape
effect-gradient-shape-linear = Linear
effect-gradient-shape-radial = Radial
effect-gradient-scatter = Scatter
effect-gradient-amount = Amount

effect-drop_shadow = Drop Shadow
effect-drop_shadow-color = Colour
effect-drop_shadow-opacity = Opacity
effect-drop_shadow-direction = Direction
effect-drop_shadow-distance = Distance
effect-drop_shadow-softness = Softness
effect-drop_shadow-only = Shadow Only

effect-glow = Glow
effect-glow-threshold = Threshold
effect-glow-radius = Radius
effect-glow-intensity = Intensity
effect-glow-colors = Colours
effect-glow-colors-own = Of the Layer
effect-glow-colors-chosen = Chosen
effect-glow-color = Colour
effect-glow-mode = Mode
effect-glow-mode-add = Add
effect-glow-mode-screen = Screen
effect-glow-only = Glow Only

effect-mirror = Mirror
effect-mirror-center = Centre
effect-mirror-angle = Angle

effect-offset = Offset
effect-offset-center = New Centre
effect-offset-original = Original

effect-gradient_wipe = Gradient Wipe
effect-gradient_wipe-completion = Completion
effect-gradient_wipe-softness = Softness
effect-gradient_wipe-invert = Bright First
effect-gradient_wipe-map = Map Layer
effect-gradient_wipe-place = Map Placement
effect-gradient_wipe-place-stretched = Stretched over the Layer
effect-gradient_wipe-place-in_place = In Its Place

effect-linear_wipe = Linear Wipe
effect-linear_wipe-completion = Completion
effect-linear_wipe-angle = Direction
effect-linear_wipe-feather = Feather

effect-radial_wipe = Radial Wipe
effect-radial_wipe-completion = Completion
effect-radial_wipe-start = Start Angle
effect-radial_wipe-center = Centre
effect-radial_wipe-way = Way
effect-radial_wipe-way-clockwise = Clockwise
effect-radial_wipe-way-counterclockwise = Counterclockwise
effect-radial_wipe-way-both = Both Ways
effect-radial_wipe-feather = Feather

effect-motion_tile = Motion Tile
effect-motion_tile-center = Tile Centre
effect-motion_tile-tile_width = Tile Width
effect-motion_tile-tile_height = Tile Height
effect-motion_tile-output_width = Output Width
effect-motion_tile-output_height = Output Height
effect-motion_tile-mirror = Mirror Edges
effect-motion_tile-phase = Phase
effect-motion_tile-rows = Shift Rows

effect-transform = Transform
effect-transform-anchor = Anchor Point
effect-transform-position = Position
effect-transform-uniform = Uniform Scale
effect-transform-scale = Scale
effect-transform-scale_width = Scale Width
effect-transform-skew = Skew
effect-transform-skew_axis = Skew Axis
effect-transform-rotation = Rotation
effect-transform-opacity = Opacity

effect-fractal_noise = Fractal Noise
effect-fractal_noise-kind = Type
effect-fractal_noise-kind-basic = Basic
effect-fractal_noise-kind-turbulent = Turbulent
effect-fractal_noise-kind-ridged = Ridged
effect-fractal_noise-invert = Invert
effect-fractal_noise-contrast = Contrast
effect-fractal_noise-brightness = Brightness
effect-fractal_noise-size = Size
effect-fractal_noise-stretch = Stretch
effect-fractal_noise-rotation = Rotation
effect-fractal_noise-offset = Offset
effect-fractal_noise-complexity = Complexity
effect-fractal_noise-influence = Detail Strength
effect-fractal_noise-detail = Detail Size
effect-fractal_noise-evolution = Evolution
effect-fractal_noise-cycle = Loop, Turns
effect-fractal_noise-seed = Random Seed
effect-fractal_noise-amount = Amount

effects-no-layer = None
effects-this-layer = This Layer
effects-is-on = On
effects-off = Off
effects-names-hint = One in each line

effect-angle_control = Angle Control
effect-angle_control-angle = Angle

effect-checkbox_control = Checkbox Control
effect-checkbox_control-checkbox = Checkbox

effect-color_control = Colour Control
effect-color_control-color = Colour

effect-dropdown_menu_control = Menu Control
effect-dropdown_menu_control-menu = Menu
effect-dropdown_menu_control-items = Items

effect-layer_control = Layer Control
effect-layer_control-layer = Layer

effect-point_control = Point Control
effect-point_control-point = Point

effect-slider_control = Slider Control
effect-slider_control-slider = Slider
