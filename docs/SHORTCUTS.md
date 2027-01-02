# Keyboard shortcuts

MISH Effects has its own shortcut scheme. It is not a copy of another program's layout:
shortcuts are grouped by what they do, and every one can be changed in
**Help → Keyboard Shortcuts** (or **Settings → Keyboard**), with search, conflict warnings
and reset.

**Key positions, not letters.** Shortcuts are bound to the physical position of a key. The
shortcut written as Ctrl+Z is the key to the right of Left Shift on any layout, so it works
the same with Russian, Greek, AZERTY or Dvorak input. Key names below are those of a US
English keyboard.

**Primary key.** ⌘ Command on macOS, Ctrl on Windows and Linux.

**Typing.** Shortcuts made of a single key or Shift and a key do nothing while a text field
is being edited; shortcuts with the primary key or Alt always work.

**Without a mouse.** Tab and Shift+Tab go from control to control, F6 from panel to panel.
Enter or Space presses the control with the outline; ↑ and ↓ change a number (with Shift by
ten, with Alt by a tenth), Enter opens it for typing. Space plays again after a click or
Escape.

The scheme grows with the program: an action appears here when it works.

The table below is generated from the code (`crates/mish-app/src/actions.rs`); a test
fails when it is out of date.

<!-- table:begin -->
### File

| Action | macOS | Windows, Linux |
|---|---|---|
| New Project | `⌘N` | `Ctrl+N` |
| Open Project | `⌘O` | `Ctrl+O` |
| Save | `⌘S` | `Ctrl+S` |
| Save As | `⇧⌘S` | `Ctrl+Shift+S` |
| Recover an Earlier Version |  |  |
| Import | `⌘I` | `Ctrl+I` |
| Import Folder | `⇧⌘I` | `Ctrl+Shift+I` |
| New Folder | `⇧⌘N` | `Ctrl+Shift+N` |
| Project Settings | `⌥⌘J` | `Ctrl+Alt+J` |
| Footage Settings | `⌘J` | `Ctrl+J` |
| Replace File |  |  |
| Use Proxy |  |  |
| Make Proxy |  |  |
| Find Missing Files |  |  |
| Collect Project with Files |  |  |
| Export | `⌘E` | `Ctrl+E` |
| Export as Lottie |  |  |

### Edit

| Action | macOS | Windows, Linux |
|---|---|---|
| Undo | `⌘Z` | `Ctrl+Z` |
| Redo | `⇧⌘Z` | `Ctrl+Shift+Z` |
| Cut | `⌘X` | `Ctrl+X` |
| Copy | `⌘C` | `Ctrl+C` |
| Paste | `⌘V` | `Ctrl+V` |
| Duplicate | `⌘D` | `Ctrl+D` |
| Delete | `Delete`, `Backspace` | `Delete`, `Backspace` |
| Select All | `⌘A` | `Ctrl+A` |
| Deselect All | `⇧⌘A` | `Ctrl+Shift+A` |
| Settings | `⌘,` | `Ctrl+,` |

### Tools

| Action | macOS | Windows, Linux |
|---|---|---|
| Select | `V` | `V` |
| Pen | `P` | `P` |
| Rectangle | `R` | `R` |
| Ellipse | `O` | `O` |
| Polygon | `Y` | `Y` |
| Star | `S` | `S` |
| Text | `T` | `T` |

### Composition

| Action | macOS | Windows, Linux |
|---|---|---|
| New Composition | `⌥⌘N` | `Ctrl+Alt+N` |
| Composition Settings | `⌥⌘C` | `Ctrl+Alt+C` |
| Motion Blur in Composition |  |  |

### Layer

| Action | macOS | Windows, Linux |
|---|---|---|
| New Text Layer | `⌥⌘T` | `Ctrl+Alt+T` |
| New Solid Layer | `⌥⌘S` | `Ctrl+Alt+S` |
| New Adjustment Layer | `⌥⌘A` | `Ctrl+Alt+A` |
| New Null Layer | `⌥⌘E` | `Ctrl+Alt+E` |
| New Shape Layer | `⌥⌘F` | `Ctrl+Alt+F` |
| New Mask | `⌥⌘M` | `Ctrl+Alt+M` |
| Find Effect | `⇧⌘F` | `Ctrl+Shift+F` |
| Save Effects as Preset |  |  |
| Group Shapes | `⌘G` | `Ctrl+G` |
| Ungroup Shapes | `⇧⌘G` | `Ctrl+Shift+G` |
| Convert to Paths | `⌥⌘B` | `Ctrl+Alt+B` |
| Curve by Points Alone |  |  |
| Create Shapes from Text |  |  |
| Create Masks from Text |  |  |
| Rename Layer | `F2` | `F2` |
| Split Layer at Current Frame | `⌘B` | `Ctrl+B` |
| Precompose | `⇧⌘C` | `Ctrl+Shift+C` |
| Open Composition of Layer | `⌘Enter` | `Ctrl+Enter` |
| Replace Source with Project Selection | `⌥⌘V` | `Ctrl+Alt+V` |
| Move Layer Up | `⌥↑` | `Alt+↑` |
| Move Layer Down | `⌥↓` | `Alt+↓` |
| Move Layer to Top | `⌥⇧↑` | `Shift+Alt+↑` |
| Move Layer to Bottom | `⌥⇧↓` | `Shift+Alt+↓` |
| Select Layer Above | `⌘↑` | `Ctrl+↑` |
| Select Layer Below | `⌘↓` | `Ctrl+↓` |
| Move Layer Start to Current Time | `[` | `[` |
| Move Layer End to Current Time | `]` | `]` |
| Trim Layer Start to Current Time | `⌥[` | `Alt+[` |
| Trim Layer End to Current Time | `⌥]` | `Alt+]` |
| Time Stretch |  |  |
| Reverse Layer | `⌥⌘R` | `Ctrl+Alt+R` |
| Time Remap |  |  |
| Freeze Frame |  |  |
| Show or Hide Layer | `⇧⌘H` | `Ctrl+Shift+H` |
| Mute or Unmute Layer | `⇧⌘M` | `Ctrl+Shift+M` |
| Solo |  |  |
| Lock or Unlock Layer | `⌘L` | `Ctrl+L` |
| Shy |  |  |
| Collapse Transformations |  |  |
| Motion Blur |  |  |
| Frame Blending |  |  |
| New Frames from Motion |  |  |
| Adjustment Layer |  |  |
| Guide Layer |  |  |

### Animation

| Action | macOS | Windows, Linux |
|---|---|---|
| Ease In and Out | `E` | `E` |
| Ease In | `⇧E` | `Shift+E` |
| Ease Out | `⌥E` | `Alt+E` |
| Strong Ease | `⌥⇧E` | `Shift+Alt+E` |
| Linear | `L` | `L` |
| Auto Bezier | `⌥L` | `Alt+L` |
| Hold | `H` | `H` |
| Corner on the Path |  |  |
| Smooth on the Path |  |  |
| Rove in Time |  |  |
| Separate X and Y Position |  |  |
| Orient Along Path |  |  |
| Bake Expressions to Keyframes |  |  |
| Previous Keyframe | `⌘←` | `Ctrl+←` |
| Next Keyframe | `⌘→` | `Ctrl+→` |
| Move Keyframes a Frame Earlier | `⌥←` | `Alt+←` |
| Move Keyframes a Frame Later | `⌥→` | `Alt+→` |
| Move Keyframes 10 Frames Earlier | `⌥⇧←` | `Shift+Alt+←` |
| Move Keyframes 10 Frames Later | `⌥⇧→` | `Shift+Alt+→` |
| Keyframe Here | `K` | `K` |
| Reverse Keyframes | `⌥R` | `Alt+R` |
| There and Back | `⌥⇧R` | `Shift+Alt+R` |
| Space Keyframes Evenly |  |  |
| Stagger a Frame More | `⇧⌘→` | `Ctrl+Shift+→` |
| Stagger a Frame Less | `⇧⌘←` | `Ctrl+Shift+←` |
| All of the Property |  |  |
| Everything up to These |  |  |
| Everything from These On |  |  |
| Those with the Same Value |  |  |

### View

| Action | macOS | Windows, Linux |
|---|---|---|
| Command Palette | `⌘K` | `Ctrl+K` |
| Graph Editor | `G` | `G` |
| Hide Shy Layers |  |  |
| Transparency Grid | `⇧⌘T` | `Ctrl+Shift+T` |
| Grid | `⌘'` | `Ctrl+'` |
| Safe Zones | `⌥⌘'` | `Ctrl+Alt+'` |
| Rulers and Guides | `⌘R` | `Ctrl+R` |
| Region of Interest | `⇧⌘R` | `Ctrl+Shift+R` |
| Take Snapshot | `⇧⌘P` | `Ctrl+Shift+P` |
| Compare with Snapshot | `⌥⌘P` | `Ctrl+Alt+P` |
| Zoom In | `⌘=` | `Ctrl+=` |
| Zoom Out | `⌘−` | `Ctrl+−` |
| Fit in View | `⌘0` | `Ctrl+0` |
| Actual Pixels | `⌘1` | `Ctrl+1` |
| Full Screen | `F`, `F11` | `F`, `F11` |
| Larger Interface | `⇧⌘=` | `Ctrl+Shift+=` |
| Smaller Interface | `⇧⌘−` | `Ctrl+Shift+−` |
| Interface at 100 % | `⇧⌘0` | `Ctrl+Shift+0` |

### Time

| Action | macOS | Windows, Linux |
|---|---|---|
| Add Marker | `M` | `M` |
| Add Marker to Composition | `⇧M` | `Shift+M` |
| Previous Marker | `,` | `,` |
| Next Marker | `.` | `.` |
| Start Work Area Here | `⇧[` | `Shift+[` |
| End Work Area Here | `⇧]` | `Shift+]` |
| Work Area to Selected Layers |  |  |
| Work Area to Whole Composition |  |  |
| Play or Stop | `Space` | `Space` |
| Previous Frame | `←` | `←` |
| Next Frame | `→` | `→` |
| Back 10 Frames | `⇧←` | `Shift+←` |
| Forward 10 Frames | `⇧→` | `Shift+→` |
| First Frame | `Home` | `Home` |
| Last Frame | `End` | `End` |

### Window

| Action | macOS | Windows, Linux |
|---|---|---|
| Standard Workspace | `⌥⌘1` | `Ctrl+Alt+1` |
| Animation Workspace | `⌥⌘2` | `Ctrl+Alt+2` |
| Text Workspace | `⌥⌘3` | `Ctrl+Alt+3` |
| Review Workspace | `⌥⌘4` | `Ctrl+Alt+4` |
| Reset Workspace | `⌥⌘0` | `Ctrl+Alt+0` |
| Save Workspace As |  |  |
| Next Panel | `F6`, ``` | `F6`, ``` |
| Previous Panel | `⇧F6`, `⇧`` | `Shift+F6`, `Shift+`` |

### Help

| Action | macOS | Windows, Linux |
|---|---|---|
| Keyboard Shortcuts | `⌘/` | `Ctrl+/` |
| Clear the Cache |  |  |
| Check for Updates |  |  |

<!-- table:end -->
