# SPDX-License-Identifier: GPL-3.0-only
# MISH Effects interface text, English. Project Fluent syntax: https://projectfluent.org
# Every key here must also be in ru.ftl (a test checks it).

app-name = MISH Effects
lang-en = English
lang-ru = Русский
untitled = Untitled

## Menus

menu-file = File
menu-edit = Edit
menu-comp = Composition
menu-layer = Layer
menu-switches = Switches
menu-layer-time = Time
menu-anim = Animation
menu-view = View
menu-time = Time
menu-window = Window
menu-workspace = Workspace
menu-help = Help

## Actions

action-save = Save
action-new-project = New Project
action-open = Open Project
action-save-as = Save As
action-versions = Recover an Earlier Version
action-import = Import
action-export = Export
action-new-comp = New Composition
action-comp-settings = Composition Settings
action-new-text = New Text Layer
action-new-solid = New Solid Layer
action-rename-layer = Rename Layer
action-layer-up = Move Layer Up
action-layer-down = Move Layer Down
action-layer-top = Move Layer to Top
action-layer-bottom = Move Layer to Bottom
action-new-adjustment = New Adjustment Layer
action-new-null = New Null Layer
action-precompose = Precompose
action-open-layer = Open Composition of Layer
action-replace-source = Replace Source with Project Selection
action-split-layer = Split Layer at Current Frame
action-stretch-layer = Time Stretch
action-reverse-layer = Reverse Layer
action-time-remap = Time Remap
action-freeze-frame = Freeze Frame
action-toggle-video = Show or Hide Layer
action-toggle-sound = Mute or Unmute Layer
action-toggle-solo = Solo
action-toggle-lock = Lock or Unlock Layer
action-toggle-shy = Shy
action-toggle-collapse = Collapse Transformations
action-toggle-motion-blur = Motion Blur
action-toggle-adjustment = Adjustment Layer
action-toggle-guide = Guide Layer
action-hide-shy = Hide Shy Layers
action-comp-motion-blur = Motion Blur in Composition
action-key-ease = Ease In and Out
action-key-ease-in = Ease In
action-key-ease-out = Ease Out
action-key-linear = Linear
action-key-hold = Hold
action-layer-above = Select Layer Above
action-layer-below = Select Layer Below
action-start-here = Move Layer Start to Current Time
action-end-here = Move Layer End to Current Time
action-trim-start = Trim Layer Start to Current Time
action-trim-end = Trim Layer End to Current Time
action-key-path-linear = Corner on the Path
action-key-path-auto = Smooth on the Path
action-key-roving = Rove in Time
action-separate-position = Separate X and Y Position
action-auto-orient = Orient Along Path
action-prev-key = Previous Keyframe
action-next-key = Next Keyframe
action-keys-earlier = Move Keyframes a Frame Earlier
action-keys-later = Move Keyframes a Frame Later
action-next-panel = Next Panel
action-prev-panel = Previous Panel
action-key-ease-strong = Strong Ease
action-key-auto = Auto Bezier
action-undo = Undo
action-redo = Redo
action-undo-what = Undo { $what }
action-redo-what = Redo { $what }
action-cut = Cut
action-copy = Copy
action-paste = Paste
action-duplicate = Duplicate
action-delete = Delete
action-select-all = Select All
action-deselect = Deselect All
action-settings = Settings
action-palette = Command Palette
action-graph-editor = Graph Editor
action-transparency = Transparency Grid
action-grid = Grid
action-safe-zones = Safe Zones
action-rulers = Rulers and Guides
action-region = Region of Interest
action-workspace-standard = Standard Workspace
action-workspace-animation = Animation Workspace
action-workspace-text = Text Workspace
action-workspace-review = Review Workspace
action-workspace-reset = Reset Workspace
action-workspace-save = Save Workspace As
workspace-standard = Standard
workspace-animation = Animation
workspace-text = Text
workspace-review = Review
workspace-delete = Delete Workspace
workspace-title = Save Workspace
workspace-name = Name
workspace-replaces = Replaces the workspace with this name
panel-hide = Hide Panel
action-snapshot = Take Snapshot
action-compare = Compare with Snapshot
action-shortcuts = Keyboard Shortcuts
action-check-updates = Check for Updates
action-zoom-in = Zoom In
action-zoom-out = Zoom Out
action-zoom-fit = Fit in View
action-zoom-100 = Actual Pixels
action-mark = Add Marker
action-mark-comp = Add Marker to Composition
action-prev-marker = Previous Marker
action-next-marker = Next Marker
action-work-area-start = Start Work Area Here
action-work-area-end = End Work Area Here
action-work-area-layers = Work Area to Selected Layers
action-work-area-whole = Work Area to Whole Composition
action-play = Play or Stop
action-prev-frame = Previous Frame
action-next-frame = Next Frame
action-back-10 = Back 10 Frames
action-forward-10 = Forward 10 Frames
action-first-frame = First Frame
action-last-frame = Last Frame

## Undo history: names of changes

cmd-add-property = Add Property
cmd-auto-orient = Auto-Orient
cmd-batch = Several Changes
cmd-blending-mode = Blending Mode
cmd-change-value = Change Value
cmd-composition-settings = Composition Settings
cmd-cut = Cut
cmd-delete-item = Delete Item
cmd-delete-keyframe = Delete Keyframe
cmd-delete-layer = Delete Layer
cmd-duplicate-layers = Duplicate Layers
cmd-freeze-frame = Freeze Frame
cmd-find-missing-footage = Find Missing Footage
cmd-import = Import
cmd-interpret-footage = Interpret Footage
cmd-keyframe = Keyframe
cmd-label = Label
cmd-layer-switch = Layer Switch
cmd-layer-timing = Layer Timing
cmd-markers = Markers
cmd-move-item = Move Item
cmd-move-keyframes = Move Keyframes
cmd-keyframe-interpolation = Keyframe Interpolation
cmd-scale-keyframes = Scale Keyframes
cmd-guides = Guides
cmd-transform-layer = Transform Layer
cmd-align-layers = Align Layers
cmd-text-style = Text Style
cmd-distribute-layers = Distribute Layers
cmd-new-composition = New Composition
cmd-new-folder = New Folder
cmd-new-layer = New Layer
cmd-parent = Parent
cmd-paste = Paste
cmd-precompose = Precompose
cmd-preserve-transparency = Preserve Transparency
cmd-project-settings = Project Settings
cmd-remove-property = Remove Property
cmd-rename = Rename
cmd-reorder-layers = Reorder Layers
cmd-split-layer = Split Layer
cmd-replace-source = Replace Source
cmd-reverse = Reverse
cmd-separate-dimensions = Separate Dimensions
cmd-time-remap = Time Remap
cmd-time-stretch = Time Stretch
cmd-track-matte = Track Matte
cmd-work-area = Work Area

## Errors of changes

err-no-item = No item { $id }
err-not-comp = Item { $id } is not a composition
err-not-folder = Item { $id } is not a folder
err-not-footage = Item { $id } is not footage
err-no-layer = No layer { $id } in composition { $comp }
err-id-in-use = Id { $id } is already in use
err-no-property = No property { $name }
err-property-exists = Property { $name } already exists
err-wrong-kind = The value has the wrong type for this property
err-invalid = Invalid: { $why }
err-cycle = This change would create a cycle
err-in-use = Item { $id } is used by a layer
err-folder-not-empty = Folder { $id } is not empty
err-locked = Layer { $id } is locked

## Panels

panel-project = Project
panel-composition = Composition
panel-timeline = Timeline
panel-properties = Properties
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
empty-no-text-layer = No text layer selected
viewer-error = Cannot render: { $why }
viewer-frame = frame { $n }
viewer-res-full = Full
viewer-res-part = 1/{ $d }
viewer-rendering = Rendering…
viewer-stopped = The picture cannot be rendered any more. Save the project and start the program again.
viewer-no-frame = No frame on screen to take a snapshot of yet
viewer-channel = Channel
viewer-channel-is = Channel: { $channel }
viewer-ch-rgb = Colour (RGB)
viewer-ch-red = Red
viewer-ch-green = Green
viewer-ch-blue = Blue
viewer-ch-alpha = Alpha
viewer-ch-short-rgb = RGB
viewer-ch-short-red = R
viewer-ch-short-green = G
viewer-ch-short-blue = B
viewer-ch-short-alpha = A
viewer-exposure = Exposure, in stops
viewer-exposure-reset = Reset exposure
viewer-no-snapshot = Compare with Snapshot: take a snapshot first
viewer-ruler-tip = Drag onto the image for a guide; drag a guide off the image to remove it
viewer-ruler-top = Ruler along the top
viewer-ruler-left = Ruler along the left
viewer-region-draw = Drag a rectangle to render only that part
viewer-region-handle = Region of interest: { $where }
viewer-handle-tl = top left
viewer-handle-t = top
viewer-handle-tr = top right
viewer-handle-r = right
viewer-handle-br = bottom right
viewer-handle-b = bottom
viewer-handle-bl = bottom left
viewer-handle-l = left

footage-audio = audio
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
timeline-stopwatch = Animate: add a keyframe here, or remove all keyframes
timeline-graph-on = Show the graph editor
timeline-graph-off = Show the layer bars
a11y-stopwatch = Animate { $name }
a11y-rename = New name of { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marker at frame { $frame }
a11y-expand = Show the properties of { $name }
a11y-keyframe = { $name } keyframe at frame { $frame }
a11y-handle-in = Incoming handle of { $name } at frame { $frame }
a11y-handle-out = Outgoing handle of { $name } at frame { $frame }
a11y-resize = Resize { $name } ({ $where })
a11y-rotate = Rotate { $name } ({ $where })
a11y-path-key = Path keyframe of { $name } at frame { $frame }
a11y-tangent-in = Incoming tangent of { $name } at frame { $frame }
a11y-tangent-out = Outgoing tangent of { $name } at frame { $frame }
graph-value = Value
graph-speed = Speed
graph-fit = Fit
graph-fit-tip = Fit the selected keyframes, or all of them, in view
graph-auto-height = Auto height
graph-auto-height-tip = Keep every curve in view (scroll moves the values, Alt with scroll zooms them)
graph-empty = Select a property, or a layer with keyframes, to see its curves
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
prop-fill = Fill
prop-justify = Alignment
prop-solid = Solid
prop-color = Colour
justify-left = Left
justify-center = Centre
justify-right = Right
text-default = Title
null-default-name = Null { $n }
adjustment-default-name = Adjustment Layer { $n }
solid-default-name = Solid { $n }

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

## Window

tip-unsaved = Unsaved changes
status-recovered =
    Recovered { $n ->
        [one] { $n } unsaved change
       *[other] { $n } unsaved changes
    } from the journal{ $skipped ->
        [0] {""}
       *[other] {" "}({ $skipped } could not be applied)
    }
status-undone = Undone: { $what }
status-redone = Redone: { $what }
status-saved = Saved { $path }
status-save-failed = Could not save: { $why }
status-saving = Saving { $path }…
status-save-in-use = Not saved: { $path } is open in another window
status-journal-failed = Crash journal unavailable: { $why }
status-software-gpu = Software rendering, no hardware GPU found · { $adapter }
status-no-gpu = No GPU renderer
status-no-sound = Playing without sound: { $why }
status-no-media = Footage cannot be shown: the media helper is missing
status-version = v{ $version }  pre-alpha
status-opening = Opening { $path }…
status-open-failed = Could not open { $path }: { $why }
status-nothing-to-paste = These keyframes do not fit: select a layer with the same property, not locked
status-all-locked = Nothing changed: the selected layers are locked
status-nothing-to-split = Select a layer that crosses the current frame, then split it
status-importing = Reading { $n ->
        [one] one file
       *[other] { $n } files
    }…
status-imported = Imported { $n ->
        [one] one file
       *[other] { $n } files
    }
status-import-failed = { $n ->
        [one] One file
       *[other] { $n } files
    } could not be imported: { $why }
drop-hint = Drop to import, or to open a project

## Dialogs

button-close = Close
button-cancel = Cancel
button-ok = OK
button-save = Save
button-replace = Replace
unsaved-title = Save changes to { $name }?
unsaved-body = Your changes will be lost if you do not save them.
unsaved-save = Save
unsaved-discard = Don't Save
copy-name = { $name } (copy)
in-use-title = { $name } is open in another window
in-use-body = Two windows would overwrite each other's work. You can open a copy as it was last saved; the project itself stays as it is.
in-use-copy = Open a Copy
unsaved-found-title = Projects That Were Never Saved
unsaved-found-body = The program closed before these projects were saved. Everything done in them is here.
unsaved-found-open = Open
unsaved-found-delete = Delete
unsaved-found-sure = Delete for good?
unsaved-found-later = Later
versions-title = Earlier Versions
versions-body = A version opens as a copy, and the project stays as it is. Save the copy where you like.
versions-none = There are none yet. One is kept with every save, and while you work.
versions-open = Open a Copy
size-kb = { $n } KB
ago-now = just now
ago-minutes = { $n ->
        [one] a minute ago
       *[other] { $n } minutes ago
    }
ago-hours = { $n ->
        [one] an hour ago
       *[other] { $n } hours ago
    }
ago-days = { $n ->
        [one] a day ago
       *[other] { $n } days ago
    }
dialog-open-title = Open a project
dialog-save-title = Save the project
dialog-import-title = Import files
dialog-export-title = Export the composition
dialog-filter-project = MISH project
dialog-filter-media = Video, image and audio files
dialog-filter-all = All files
comp-title-new = New Composition
comp-title-edit = Composition Settings
comp-name = Name
comp-size = Size
comp-width = Width
comp-height = Height
comp-rate = Frame rate
comp-duration = Duration
unit-seconds = {" "}s
comp-frames = { $n } frames
comp-background = Background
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
comp-default-name = Composition { $n }
size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Square
size-vertical = Vertical 9:16
size-4-5 = Portrait 4:5
size-custom = Custom
project-open-comp = Open
project-add-to-comp = Add to Composition
project-comp-from-footage = New Composition from Footage
rq-empty = Nothing to render
rq-empty-hint = Add the open composition with File → Export
rq-render = Render
rq-stop = Stop
rq-remove = Remove from the queue
rq-change-output = Choose where to write
rq-queued = Queued
rq-starting = Starting…
rq-progress = { $done } of { $total } frames
rq-done = Done: { $what }
rq-failed = Failed: { $why }
rq-stopped = Stopped
rq-frames = frames { $from }–{ $to }
rq-preset-h264 = H.264 (MP4)
rq-preset-hevc = HEVC (MP4)
rq-preset-prores422 = ProRes 422 HQ (MOV)
rq-preset-prores4444 = ProRes 4444 with alpha (MOV)
rq-preset-png = PNG sequence
rq-preset-exr = OpenEXR sequence
rq-preset-wav = WAV sound

palette-hint = Type a command
palette-nothing = No matching commands

settings-title = Settings
settings-language = Language
settings-language-system = System ({ $name })
settings-theme = Theme
settings-scale = Interface scale
settings-scale-reset = Reset
settings-keyboard = Keyboard
settings-edit-shortcuts = Edit shortcuts…
settings-versions = Earlier versions of projects
settings-versions-every = { $n ->
        [0] Only when saving
        [one] Every minute
       *[other] Every { $n } min
    }
settings-versions-hint = Kept in the program's own folder. Your project file changes only when you save it.
settings-updates = Check for updates

theme-graphite = Graphite
theme-black = Black
theme-light = Light

shortcuts-title = Keyboard Shortcuts
shortcuts-reset-all = Reset all
shortcuts-physical-note = Shortcuts follow key positions, so they work the same on any keyboard layout.
shortcuts-search = Search by name or key
shortcuts-conflict = Also used by: { $actions }
shortcuts-remove = Remove this shortcut
shortcuts-press = Press a key… Esc cancels
shortcuts-add = Add a shortcut
shortcuts-reset = Restore the default

welcome-title = Welcome to MISH Effects
welcome-subtitle = Three questions before you start.
welcome-later = All of this can be changed later in Settings.
welcome-start = Start
welcome-choose = Choose when to check for updates

update-found = Version { $version } is available
update-at-start = When the program starts
update-manual = Only when I ask
update-privacy = The list of versions is requested from GitHub. Nothing about you or your projects is sent.
update-check-now = Check now
update-have = You have version { $version }
update-checking = Checking for updates…
update-newest = You have the newest version
update-failed = Could not check for updates
update-no-connection = There is no connection to GitHub.
update-too-many = GitHub asks to wait. Try again in an hour.
update-bad-answer = GitHub gave an unexpected answer.
update-again = Try again
update-open-page = Open download page
update-no-notes = No description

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
