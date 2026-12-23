# SPDX-License-Identifier: GPL-3.0-only
# Settings, themes, shortcuts, the command palette, the first run, updates.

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
settings-cache = Cache of finished frames

cache-video = Video memory
cache-memory = Memory
cache-disk = Disk
cache-off = Off
cache-taken = { $size } used
cache-disk-busy = Used by another window
cache-disk-failed = Cannot be written: { $why }
cache-hint = Frames that were drawn once play at once. Those on disk are still there after a restart. Marked along the top of the timeline.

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
