# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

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

comp-title-new = New Composition
comp-title-edit = Composition Settings
comp-name = Name
comp-size = Size
comp-width = Width
comp-height = Height
comp-rate = Frame rate
comp-duration = Duration
comp-frames = { $n ->
        [one] { $n } frame
       *[other] { $n } frames
    }
comp-background = Background
comp-start = First frame
comp-start-hint = hours:minutes:seconds:frames
comp-blur = Motion blur
comp-blur-on = Blur the layers that have it switched on
comp-blur-angle = Shutter angle
comp-blur-phase = Shutter phase
comp-blur-samples = Samples, at least

project-settings-title = Project Settings
project-depth = Colour depth
project-depth-8 = 8 bits
project-depth-16 = 16 bits
project-depth-32 = 32 bits
project-depth-8-note = Fast, and enough for most work.
project-depth-8-managed = Too coarse for linear light: dark gradients will show steps. 16 bits is better.
project-depth-16-note = Smooth gradients and glows. Takes twice the memory.
project-depth-32-note = Keeps what is brighter than white. Takes four times the memory.
project-colour = Colour management
project-colour-manage = Manage colour (ACES 2.0)
project-colour-space = Working space
project-colour-on-note = Each file is converted from its own colour space into this one, and into that of the screen at the end. Colours of layers are converted when you turn this on or off.
project-colour-off-note = Colours are shown as they are in the files.
project-mixing = Mixing
project-mixing-linear = Mix colours in linear light
project-mixing-note = Transparency, glows and blur mix as light does. Compositions made without it will look different.
project-mixing-managed = Always so with colour management.
comp-default-name = Composition { $n }

project-open-comp = Open
project-add-to-comp = Add to Composition
project-comp-from-footage = New Composition from Footage
project-rename = Rename
project-add = Add to Project
project-search = Search
project-search-clear = Clear the search
project-nothing-found = Nothing found
project-folder-name = New Folder
drawing-shape = Shape
drawing-clip = Clip
drawing-picture = Picture
drawing-pattern = Pattern
drawing-parts = parts
drawing-not-footage = this file becomes a composition with layers and cannot take the place of footage; import it
drawing-missed-title = Not Everything Came Over
drawing-missed-body = Layers here cannot hold all that the file has. The rest is in its composition.
drawing-missed-times = { $n ->
        [one] Once
       *[other] { $n } times
    }.
drawing-missed-at = First at “{ $name }”.
drawing-left-text = Text came over as outlines: text layers would have set it otherwise
drawing-left-font = A font is not on this computer: its text came over as outlines in another one
drawing-left-picture = Pictures that are not in the file, or cannot be read, are left out
drawing-left-pattern = What is painted with a pattern of too many parts is left out
drawing-left-mask = A mask could not be kept, so what it hid is seen
drawing-left-filter = Filters that no effect here can repeat are left out
drawing-left-light = Something mixes its colours as light in the file and in the usual way here, so they differ a little
drawing-left-group-opacity = A transparent group became several layers, each transparent by itself
drawing-left-group-blend = A group with a blending mode became several layers, each blended by itself
drawing-left-isolation = Something blended only within its group is now blended with what is under the group too
drawing-left-focal-point = A radial gradient with its light off the middle now begins in the middle
drawing-left-spread = A gradient that repeats now goes on in its last colour
drawing-left-stretched-line = An oval gradient on a line is now a round one
drawing-left-dashes = Of dashes of several lengths only the first dash and the first gap are repeated
drawing-left-clip = A clip could not be kept, so what it cut off is seen
drawing-left-pages = Only the first page came over
drawing-left-shading = A gradient of a kind that no shape here has came over as a picture
drawing-left-knockout = Things in a group that cut out what is under them in it now lie over it
drawing-left-adjustment = Layers that change the colours of those below them are left out
drawing-left-style = Layer styles, such as shadows and strokes, are left out
drawing-left-range = Something was seen only over dark or light parts and is now seen everywhere
drawing-left-through = A group that lets its layers blend with what is under it is now blended as a whole
drawing-left-inside = The fill of a layer was made fainter in a way that its blending mode shows otherwise here
drawing-left-lettering = Text came over as a picture: a text layer would have set it otherwise
drawing-left-typeface = A font is not on this computer: its text came over as a picture
drawing-left-painted = A shape or a fill of more than one colour came over as a picture
drawing-left-unpainted = A fill that the file has no pixels of is left out
drawing-left-unknown = Something of a kind that is not read, such as a camera or a sound, is left out
drawing-left-expression = Values that expressions work out have their keyframes only
drawing-left-animator = Text that moves letter by letter or along a path came over as plain text
drawing-left-depth = Layers that were turned in space lie flat
drawing-left-skew = Layers that leaned stand upright
drawing-left-paint-blend = Fills and lines with a blending mode of their own are laid over the others
drawing-left-other-font = A font is not on this computer: its text is set in another one
lottie-lost-title = The Animation Does Not Hold Everything
lottie-lost-body = The format has no place for some of what the composition has. The rest is in the file.
lottie-lost-expression = Values of expressions that could not be worked out have their keyframes only
lottie-lost-space = Cameras, lights and models are left out, and layers in space lie flat
lottie-lost-film = Films and sequences of pictures are left out
lottie-lost-picture = Pictures that cannot be read, or that players cannot show, are left out
lottie-lost-sound = Sound is left out
lottie-lost-effect = Effects that players do not draw are left out
lottie-lost-adjustment = Adjustment layers are left out
lottie-lost-blending = Blending modes that the format does not have became normal
lottie-lost-feather = Soft edges of masks became hard
lottie-lost-mask-mode = Masks that are joined in a way the format does not have are added
lottie-lost-motion-blur = Motion blur is left out
lottie-lost-emoji = Letters that are pictures, such as emoji, are left out
lottie-lost-forms = Something changes its form too often: not every frame has its own
project-sequences-title = Numbered Pictures
project-sequences-body = { $n ->
        [one] These pictures look like the frames of one video.
       *[other] These pictures look like the frames of { $n } videos.
    }
project-sequences-more = and { $n } more
project-sequences-join = { $n ->
        [one] Import as Sequence
       *[other] Import as Sequences
    }
project-sequences-separate = As Separate Pictures
project-delete-title = Delete { $n ->
        [one] { $n } item
       *[other] { $n } items
    }?
project-delete-body = { $n ->
        [one] { $n } layer shows what you are deleting, and will be deleted too.
       *[other] { $n } layers show what you are deleting, and will be deleted too.
    } Undo brings everything back.
project-delete-all = Delete All

project-missing = { $n ->
        [one] { $n } file is missing
       *[other] { $n } files are missing
    }
project-missing-find = Find…
project-fonts-missing = { $n ->
        [one] { $n } font is missing
       *[other] { $n } fonts are missing
    }
project-fonts-show = Show
project-file-missing = missing
project-proxy = proxy
project-proxy-off = Use Original

footage-title = Footage Settings
footage-many = { $n } files
footage-many-hint = Only what you change here is set for all of them
footage-rate-file = From the file ({ $rate })
footage-rate-set = Set
footage-loops = Times to play
footage-sounds = Sound tracks
footage-sound-track = Track { $n }
footage-sound-mono = mono
footage-sound-stereo = stereo
footage-sound-channels = { $n } channels
footage-sound-unreadable = cannot be read
footage-sounds-heard = Sound tracks heard: { $n } of { $all }
footage-layer = Layer of the file
footage-layer-usual = The usual picture
footage-alpha = Transparency
footage-alpha-straight = Straight
footage-alpha-premultiplied = Premultiplied
footage-alpha-ignore = Ignore
footage-fields = Interlaced video
footage-fields-off = No
footage-fields-upper = Upper field first
footage-fields-lower = Lower field first
footage-film = Film in the video (pulldown)
footage-film-off = Leave as it is
footage-film-from = Take out, begins with frame { $n }
footage-pixels = Pixel shape
footage-pixels-square = Square
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC wide
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL wide
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Anamorphic
footage-colour = Colour space
footage-colour-project = As the project
footage-proxy = Proxy
footage-proxy-none = A lighter copy to work with. None is chosen
footage-proxy-choose = Choose…
footage-proxy-remove = Remove
