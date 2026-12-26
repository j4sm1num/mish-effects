# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count =
    { $n ->
        [one] { $n } layer
       *[other] { $n } layers
    }

timeline-layer-name = Layer name
timeline-type = Type
timeline-search = Find layers and properties
timeline-split-how = Select a layer that crosses the current frame
timeline-snap-on = Snapping on (hold the primary key to drag freely)
timeline-snap-off = Snapping off (hold the primary key to snap)
timeline-waveform = Waveform
timeline-work-area = Work area: drag to set the range that previews and renders
timeline-keyframes = { $n ->
        [one] one keyframe
       *[other] { $n } keyframes
    }
timeline-hide-shy = Hide shy layers from the list
timeline-motion-blur = Motion blur, for the layers that have it on
timeline-show-switches = Show the layer switches
timeline-show-modes = Show blending modes, mattes and parents
timeline-show-times = Show how long each layer takes to draw
profile-ms = { $n } ms
profile-cpu = Preparation (decoding, text, paths): { $time }
profile-gpu = Drawing: { $time }
profile-total = All layers, nothing from the cache: { $time }
profile-error = Not measured: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Animate: add a keyframe here, or remove all keyframes
timeline-graph-on = Show the graph editor
timeline-graph-off = Show the layer bars

graph-value = Value
graph-speed = Speed
graph-fit = Fit
graph-fit-tip = Fit the selected keyframes, or all of them, in view
graph-auto-height = Auto height
graph-auto-height-tip = Keep every curve in view (scroll moves the values, Alt with scroll zooms them)
graph-empty = Select a property, or a layer with keyframes, to see its curves

null-default-name = Null { $n }

adjustment-default-name = Adjustment Layer { $n }

solid-default-name = Solid { $n }
shape-default-name = Shape Layer { $n }
shape-numbered = { $name } { $n }
shape-group = Group
shape-rectangle = Rectangle
shape-ellipse = Ellipse
shape-polygon = Polygon
shape-star = Star
shape-path = Path
shape-fill = Fill
shape-stroke = Stroke
shape-visible = Visible
shape-corners = Form
shape-paint = Paint
shape-paint-color = Colour
shape-paint-linear = Linear Gradient
shape-paint-radial = Radial Gradient
shape-rule = Overlaps
shape-rule-non-zero = Filled
shape-rule-even-odd = Every Other One Filled
shape-cap = Ends
shape-cap-butt = Butt
shape-cap-round = Round
shape-cap-square = Square
shape-join = Corners
shape-join-miter = Miter
shape-join-round = Round
shape-join-bevel = Bevel
shape-width = Width
shape-width-even = Even
shape-width-taper = Tapered
shape-width-wave = In Waves
shape-width-both = Tapered and in Waves
shape-trim = Trim Paths
shape-trim-order = Paths
shape-trim-each = Each by Itself
shape-trim-row = One after Another
shape-repeat = Repeater
shape-copies = Copies Go
shape-copies-below = Below the Original
shape-copies-above = Above the Original
shape-merge = Merge Paths
shape-merge-mode = Result
shape-merge-add = Union
shape-merge-subtract = First without the Others
shape-merge-intersect = Where All Overlap
shape-merge-exclude = Where They Do Not Overlap
shape-merge-merge = Together as They Are
shape-offset = Offset Paths
shape-round-corners = Round Corners
shape-zig-zag = Zig Zag
shape-new-points = New Points
shape-new-corner = Corners
shape-new-smooth = Smooth
shape-pucker = Pucker and Bloat
shape-twist = Twist
shape-wiggle-path = Wiggle Paths
shape-wiggle-transform = Wiggle Transform

mask-name = Mask
mask-new = New mask
mask-mode = Mask Mode
mask-inverted = Inverted
mask-none = None
mask-add = Add
mask-subtract = Subtract
mask-intersect = Intersect
mask-lighten = Lighten
mask-darken = Darken
mask-difference = Difference

part-rename = Rename
part-up = Move Up
part-down = Move Down
part-top = Move to Top
part-bottom = Move to Bottom
part-add = Add
part-closed = Closed Path
part-corner = Corner
part-smooth = Smooth
part-delete-vertices = Delete Vertices

layer-solid = Solid
layer-footage = Footage
layer-comp = Composition
layer-null = Null
layer-shape = Shape
layer-text = Text
layer-camera = Camera
layer-light = Light
layer-model = 3D Model

switch-video = Video
switch-sound = Sound
switch-solo = Solo: only soloed layers are shown and heard
switch-shy = Shy: the button above hides such layers from the list
switch-collapse = Collapse: layers inside keep their quality and blend with those outside
switch-motion-blur = Motion blur
switch-adjustment = Adjustment layer: changes what is below it instead of covering it
switch-guide = Guide layer: seen here, left out of exports
switch-lock = Lock

stretch-title = Time Stretch
stretch-factor = Stretch factor
stretch-length = lasts { $n } s
stretch-hold = Stays in place
stretch-hold-start = The start of the layer
stretch-hold-now = The current frame
stretch-hold-end = The end of the layer
stretch-ok = Stretch

precompose-default-name = Precomp { $n }
precompose-title = Precompose
precompose-what = What goes into the new composition
precompose-layers = The layers with all their settings
precompose-layers-hint = Keyframes, modes and mattes go along. The new composition has the size and length of this one.
precompose-source = Only the source
precompose-source-hint = For one layer: its keyframes and settings stay here. The new composition has the size and length of the source.
precompose-open = Open the new composition
precompose-ok = Precompose

marker-comment = Comment
marker-length = Length
marker-delete = Delete Marker

column-none = None
column-blend = Blending Mode
column-matte = Track Matte
column-parent = Parent
column-source = Replace Source

source-none = No footage or compositions to choose from

column-label = Label

blend-preserve = Preserve underlying transparency
blend-preserve-tip = The layer shows only where the layers below are opaque

matte-alpha = Alpha
matte-luma = Luma
matte-inverted = Inverted
matte-alpha-inverted = Alpha, inverted
matte-luma-inverted = Luma, inverted

label-none = No label
label-red = Red
label-orange = Orange
label-yellow = Yellow
label-green = Green
label-teal = Teal
label-blue = Blue
label-purple = Purple
label-pink = Pink
label-select = Select layers with this label

blend-normal = Normal
blend-dissolve = Dissolve
blend-dancing-dissolve = Dancing Dissolve
blend-darken = Darken
blend-multiply = Multiply
blend-color-burn = Color Burn
blend-classic-color-burn = Classic Color Burn
blend-linear-burn = Linear Burn
blend-darker-color = Darker Color
blend-add = Add
blend-lighten = Lighten
blend-screen = Screen
blend-color-dodge = Color Dodge
blend-classic-color-dodge = Classic Color Dodge
blend-linear-dodge = Linear Dodge
blend-lighter-color = Lighter Color
blend-overlay = Overlay
blend-soft-light = Soft Light
blend-hard-light = Hard Light
blend-linear-light = Linear Light
blend-vivid-light = Vivid Light
blend-pin-light = Pin Light
blend-hard-mix = Hard Mix
blend-difference = Difference
blend-classic-difference = Classic Difference
blend-exclusion = Exclusion
blend-subtract = Subtract
blend-divide = Divide
blend-hue = Hue
blend-saturation = Saturation
blend-color = Color
blend-luminosity = Luminosity
blend-stencil-alpha = Stencil Alpha
blend-stencil-luma = Stencil Luma
blend-silhouette-alpha = Silhouette Alpha
blend-silhouette-luma = Silhouette Luma
blend-alpha-add = Alpha Add
blend-luminescent-premul = Luminescent Premul

prop-animators = Animators
animator-add = Add an animator
animator-name = Animator
animator-on = On
animator-range = Range
animator-wiggle = Wiggle
animator-around = Turns around
animator-per = Based on
animator-letters = Letters
animator-letters-only = Letters without spaces
animator-words = Words
animator-lines = Lines
animator-shape = Shape
animator-square = Square
animator-ramp-up = Ramp up
animator-ramp-down = Ramp down
animator-triangle = Triangle
animator-round = Round
animator-smooth = Smooth
animator-together = With those above
animator-min = Smaller
animator-max = Larger
animator-ends = Ends in
animator-percent = Percent
animator-counted = Letters, words, lines
animator-order = Order
animator-in-order = As it is read
animator-by-lot = Random
animator-directions = Directions
animator-apart = Each by itself
animator-alike = Alike
animator-typewriter = Typewriter
animator-fade-letters = Fade in by letters
animator-fade-words = Fade in by words
animator-fade-random = Fade in at random
animator-rise-letters = Rise by letters
animator-rise-lines = Rise by lines
animator-grow = Grow
animator-spin-in = Spin in
animator-gather = Gather
animator-wave = Wave
animator-shake = Shake
prop-more-stroke = Added stroke
prop-range-start = Start
prop-range-end = End
prop-range-offset = Offset
prop-range-from = First
prop-range-to = Last
prop-range-shift = Shift
prop-range-amount = Amount
prop-range-smoothness = Smoothness
prop-range-ease-high = Ease high
prop-range-ease-low = Ease low
prop-wiggle-most = Most
prop-wiggle-least = Least
