# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Untitled

menu-file = File
menu-edit = Edit
menu-tools = Tools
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

a11y-stopwatch = Animate { $name }
a11y-expression = Expression of { $name }
a11y-expression-value = { $name } from its expression: { $value }
a11y-rename = New name of { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marker at frame { $frame }
a11y-expand = Show the properties of { $name }
a11y-keyframe = { $name } keyframe at frame { $frame }
a11y-handle-in = Incoming handle of { $name } at frame { $frame }
a11y-handle-out = Outgoing handle of { $name } at frame { $frame }
a11y-resize = Resize { $name } ({ $where })
a11y-resize-box = Text box of { $name } ({ $where })
a11y-write-text = Text in the viewer
a11y-rotate = Rotate { $name } ({ $where })
a11y-path-key = Path keyframe of { $name } at frame { $frame }
a11y-tangent-in = Incoming tangent of { $name } at frame { $frame }
a11y-tangent-out = Outgoing tangent of { $name } at frame { $frame }
a11y-vertex = Vertex { $n } of { $name }
a11y-vertex-in = Incoming tangent of vertex { $n } of { $name }
a11y-vertex-soft = Softness at vertex { $n } of { $name }
a11y-vertex-out = Outgoing tangent of vertex { $n } of { $name }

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
status-new-shape-layer = New shape layer: draw on it with the tools beside the picture, or add shapes in the timeline
status-open-failed = Could not open { $path }: { $why }
status-nothing-to-paste = These keyframes do not fit: select a layer with the same property, not locked
status-all-locked = Nothing changed: the selected layers are locked
status-nothing-to-split = Select a layer that crosses the current frame, then split it
status-baking = Working out keyframes…
status-bake-changed = The project was changed meanwhile, so no keyframes were made: try again
status-bake-failed = No keyframes were made: { $why }
status-looking = Looking for files to import…
status-nothing-to-import = There is nothing to import: no video, image or audio files
status-items-deleted = { $n ->
        [one] { $n } item
       *[other] { $n } items
    } deleted. Undo brings them back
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

button-close = Close
button-cancel = Cancel
button-ok = OK
button-save = Save
button-replace = Replace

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
dialog-import-folder-title = Import a folder
dialog-export-title = Export the composition
dialog-filter-project = MISH project
dialog-filter-media = Video, image and audio files
dialog-filter-all = All files

unit-seconds = {" "}s

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Square
size-vertical = Vertical 9:16
size-4-5 = Portrait 4:5
size-custom = Custom

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = Choose a file
dialog-find-title = Where to look for the missing files
dialog-table-title = Choose a LUT
dialog-filter-table = LUT files
dialog-collect-title = Where to put the folder with the project

status-replaced = File replaced
status-finding = Looking for the missing files…
status-found = Found { $n } of { $all } missing files
status-collecting = Copying files: { $percent } %
status-collected = Copied { $n ->
        [one] { $n } file
       *[other] { $n } files
    }, { $size }: { $path }
status-collect-missing = { $n ->
        [one] { $n } file was not found
       *[other] { $n } files were not found
    }
status-collect-stopped = Copying stopped, the new folder is removed
status-collect-failed = The project was not collected: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = the file or folder was not found
why-denied = access is denied
why-disk-full = there is no space left on the disk
why-read-only = the disk can only be read
why-damaged = it is not a MISH project, or it is damaged ({ $detail })
why-newer = it was saved by a newer version of MISH Effects
why-too-large = the file is too large
why-no-device = there is no sound device
why-device-rate = the sound device runs at { $rate } Hz, which is not supported
why-helper-missing = the part of the program that reads media is missing; install the program again
why-helper-other = the part of the program that reads media is of another version; install the program again
why-helper-stopped = reading media stopped unexpectedly
why-file-crashes = the decoder fails on this file, so it is skipped
why-too-slow = reading took longer than { $secs } s
why-unsupported = the format is not supported, or the file is damaged
why-picture-too-large = { $w } × { $h } is more than the graphics card can draw
why-too-deep = compositions are nested too deep
why-too-many-layers = there are too many layers in the frame
status-no-letters = There are no letters to make shapes of
text-shapes-name = { $name } outlines
