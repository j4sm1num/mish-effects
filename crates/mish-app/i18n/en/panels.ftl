# SPDX-License-Identifier: GPL-3.0-only
# Panels other than the timeline and the viewer.

panel-hide = Hide Panel
panel-divider = Panel divider
panel-project = Project
panel-composition = Composition
panel-timeline = Timeline
panel-properties = Properties
panel-effect-controls = Effect Controls
panel-expression = Expression
panel-effects = Effects & Presets
panel-render-queue = Render Queue
panel-align = Align
panel-character = Character
panel-paragraph = Paragraph
panel-info = Info
panel-audio = Audio
panel-preview = Preview

align-to = Align to
align-to-comp = Composition
align-to-selection = Selection
align-distribute = Distribute
align-left = Align left edges
align-center = Align centers horizontally
align-right = Align right edges
align-top = Align top edges
align-middle = Align centers vertically
align-bottom = Align bottom edges

spread-left = Distribute left edges
spread-center = Distribute centers horizontally
spread-right = Distribute right edges
spread-top = Distribute top edges
spread-middle = Distribute centers vertically
spread-bottom = Distribute bottom edges

empty-no-project = No project open
empty-open-hint = Open one with  mish --open project.mish
empty-project = The project is empty
empty-project-hint = Import files, or drop them on the window
empty-no-comp = No composition selected
empty-pick-comp = Choose one in the Project panel
empty-no-layers = No layers
empty-no-layer-selected = No layer selected

info-pointer = Under the pointer
info-position = Position
info-color = Colour
info-channels = Channels
info-layer = Selected layer
info-in = First frame
info-out = Last frame
info-duration = Duration

audio-output = Output
audio-left = L
audio-right = R
audio-layer = Selected layer
audio-no-layer = Select a layer with sound

preview-playback = Playback
preview-range = Range
preview-range-work-area = Work area
preview-range-whole = Whole composition
preview-range-from-here = From the current time
preview-loop = Loop
preview-sound = Play sound
preview-picture = Picture
preview-resolution = Resolution
preview-resolution-tip = Lower resolutions render faster. Exports always use the full size
preview-res-auto = Automatic
preview-adaptive = Lower resolution while dragging
preview-adaptive-tip = Only if frames take too long to follow the pointer. Full again when you let go
preview-ahead = Render ahead when idle
preview-ahead-tip = Frames around the current one, then the whole range, until the memory for frames is nearly full

empty-no-text-layer = No text layer selected

footage-audio = audio

prop-anchor = Anchor Point
prop-transform = Transform
prop-position = Position
prop-position-x = X Position
prop-position-y = Y Position
prop-position-z = Z Position
prop-scale = Scale
prop-rotation = Rotation
prop-opacity = Opacity
prop-layer-name = Layer name
prop-text = Text
prop-font = Font
prop-font-style = Font style
font-search = Find a font
font-missing = “{ $font }” is not on this computer. { $shown } is shown instead.
prop-font-size = Size
prop-tracking = Tracking
prop-time-remap = Time Remap
prop-audio = Audio
prop-audio-levels = Audio Levels
prop-leading = Leading
prop-leading-auto = Auto
prop-baseline-shift = Baseline
prop-char-width = Width
prop-char-height = Height
prop-indent-left = Left indent
prop-indent-right = Right indent
prop-indent-first = First line
prop-space-before = Space before
prop-space-after = Space after
prop-box-size = Box Size
prop-box-position = Box Position
prop-box-width = Box width
prop-box-height = Box height
text-in-box = In a box
text-in-box-tip = Lines break at the sides of the box. With the text tool its handles change its size.
text-left-out = { $n ->
        [one] { $n } line does not fit into the box
       *[other] { $n } lines do not fit into the box
    }
prop-fill = Fill
prop-stroke-color = Stroke Colour
text-stroke-above = Stroke above the fill
text-vertical = Lines go down, from the right
text-animate = Animate the text
prop-source-text = Source Text
text-path = Along a mask
text-path-none = Straight
text-path-no-mask = Draw a mask on the text with the pen or another figure first
text-path-straight-first = Not for a text along a mask: set it to “Straight” first
text-path-reversed = From its end
text-path-upright = Letters stay upright
text-path-spread = Over the whole length
prop-first-margin = First margin
prop-last-margin = Last margin
text-capitals = All capitals
text-small-capitals = Small capitals
text-superscript = Superscript
text-subscript = Subscript
text-features = OpenType
text-features-tip = Ligatures, figures and other letters that the font has
text-features-none = The font has no such features
text-axes-reset = As in the style
text-axes-reset-tip = Take the axes back to where the font style has them, keyframes included
prop-axis-weight = Weight
prop-axis-width = Font Width
prop-axis-optical-size = Optical Size
prop-axis-slant = Slant
prop-axis-italic = Italic
feature-liga = Ligatures
feature-clig = Contextual ligatures
feature-dlig = Rare ligatures
feature-hlig = Historical ligatures
feature-calt = Contextual letters
feature-kern = Kerning
feature-swsh = Swashes
feature-cswh = Contextual swashes
feature-salt = Other letters
feature-titl = Titling letters
feature-hist = Historical letters
feature-lnum = Lining figures
feature-onum = Old-style figures
feature-pnum = Proportional figures
feature-tnum = Figures of one width
feature-frac = Fractions
feature-afrc = Stacked fractions
feature-zero = Zero with a mark
feature-ordn = Ordinals
feature-sups = Superscript of the font
feature-subs = Subscript of the font
feature-sinf = Scientific subscript
feature-case = Signs for capitals
feature-set = Set { $n }
feature-variant = Variant { $n }
values-mixed = Mixed
prop-justify = Alignment
prop-solid = Solid
prop-color = Colour
prop-masks = Masks
prop-effects = Effects
prop-contents = Contents
prop-path = Path
prop-path-vertices = { $n ->
        [one] { $n } vertex
       *[other] { $n } vertices
    }
prop-feather = Feather
prop-expansion = Expansion
prop-size = Size
prop-roundness = Roundness
prop-points = Points
prop-outer-radius = Outer Radius
prop-inner-radius = Inner Radius
prop-outer-roundness = Outer Roundness
prop-inner-roundness = Inner Roundness
prop-skew = Skew
prop-skew-axis = Skew Axis
prop-gradient = Colours
prop-gradient-start = Start Point
prop-gradient-end = End Point
prop-stroke-width = Stroke Width
prop-miter-limit = Miter Limit
prop-dash = Dash
prop-gap = Gap
prop-dash-offset = Dash Offset
prop-taper-start = Start Length
prop-taper-start-width = Start Width
prop-taper-start-ease = Start Ease
prop-taper-end = End Length
prop-taper-end-width = End Width
prop-taper-end-ease = End Ease
prop-wave-amount = Wave Amount
prop-wave-length = Wavelength
prop-wave-phase = Wave Phase
prop-vertices = Vertices
vertices-x = Vertices, X
vertices-y = Vertices, Y
vertices-width = Vertices, width
vertices-height = Vertices, height
vertices-feather = Vertices, feather
vertices-turn = Turn vertices by
prop-trim-start = Start
prop-trim-end = End
prop-trim-offset = Offset
prop-copies = Copies
prop-copy-offset = Copy Offset
prop-start-opacity = Start Opacity
prop-end-opacity = End Opacity
prop-radius = Radius
prop-amount = Amount
prop-wave-size = Size
prop-ridges = Ridges per Segment
prop-detail = Points per Segment
prop-pucker = Strength
prop-angle = Angle
prop-center = Centre
prop-wiggles = Wiggles per Second
prop-correlation = Correlation
prop-time-phase = Phase in Time
prop-space-phase = Phase along the Path
prop-seed = Random Seed

gradient-add = Click to add a colour
gradient-stop = Colour { $n }
gradient-place = Position
gradient-delete = Delete Colour

justify-left = Left
justify-center = Centre
justify-right = Right
justify-last-left = Justify, last line left
justify-last-center = Justify, last line centred
justify-last-right = Justify, last line right
justify-all = Justify all lines

text-default = Title

colour-shade = Saturation and brightness
colour-hue = Hue
colour-hex = Colour as text, like #FF8000

expression-button = Expression. Drag onto another property to link to it
expression-none = No property chosen
expression-none-hint = Click = next to a property to write an expression for it
expression-hint = wiggle(2, 30)
expression-on = Expression is on
expression-is-off = The expression is off
expression-link = Drag onto a property or a layer to write its name
expression-insert = Insert
expression-remove = Remove the expression
expression-apply = Apply
expression-gives = Gives: { $value }
expression-wrong-at = Line { $line }, column { $column }: { $why }
expression-problems = { $n ->
    [one] { $n } expression does not work
   *[other] { $n } expressions do not work
}
expression-menu-property = Property
expression-menu-layer = Layer
expression-menu-transform = Transform
expression-menu-comp = Composition
expression-menu-functions = Functions

full-view-leave = Leave Full Screen
full-view-time = Time
