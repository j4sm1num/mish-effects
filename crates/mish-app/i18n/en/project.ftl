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
comp-frames = { $n } frames
comp-background = Background
comp-default-name = Composition { $n }

project-open-comp = Open
project-add-to-comp = Add to Composition
project-comp-from-footage = New Composition from Footage
project-rename = Rename
project-search = Search
project-search-clear = Clear the search
project-nothing-found = Nothing found
project-folder-name = New Folder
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
