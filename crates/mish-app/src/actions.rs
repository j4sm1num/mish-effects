// SPDX-License-Identifier: GPL-3.0-only
//! Actions and their keyboard shortcuts.
//!
//! Every user action the menus, the command palette and the keyboard can trigger is one
//! [`Action`]. Shortcuts follow the MISH scheme in `docs/SHORTCUTS.md` (generated from
//! [`Action::defaults`]) and can be changed in the shortcut editor.
//!
//! Shortcuts are bound to **physical key positions**, not to the characters a layout puts
//! on them: Ctrl+Z is the key right of Left Shift whether the layout types "z", "я" or "y".
//! So every shortcut works the same on Russian and other non-Latin layouts.

use crate::icons::Icon;
use egui::{Key, Modifiers};
use std::collections::{BTreeMap, HashMap};

/// A key with modifiers. `primary` is Cmd on macOS and Ctrl elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Chord {
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

impl Chord {
    pub const fn key(key: Key) -> Chord {
        Chord {
            primary: false,
            shift: false,
            alt: false,
            key,
        }
    }

    pub const fn primary(key: Key) -> Chord {
        Chord {
            primary: true,
            ..Chord::key(key)
        }
    }

    pub const fn shift(mut self) -> Chord {
        self.shift = true;
        self
    }

    pub const fn alt(mut self) -> Chord {
        self.alt = true;
        self
    }

    /// The chord a key event makes, or `None` with modifiers the scheme does not use
    /// (the Control key on macOS, which the system keeps for itself).
    pub fn from_event(key: Key, m: Modifiers) -> Option<Chord> {
        if m.mac_cmd && m.ctrl {
            return None;
        }
        if !m.mac_cmd && cfg!(target_os = "macos") && m.ctrl {
            return None;
        }
        Some(Chord {
            primary: m.command,
            shift: m.shift,
            alt: m.alt,
            key,
        })
    }

    /// Stable text for the settings file: `Primary+Shift+Z`.
    pub fn to_config(self) -> String {
        let mut s = String::new();
        for (on, name) in [
            (self.primary, "Primary"),
            (self.shift, "Shift"),
            (self.alt, "Alt"),
        ] {
            if on {
                s.push_str(name);
                s.push('+');
            }
        }
        s.push_str(self.key.name());
        s
    }

    pub fn from_config(text: &str) -> Option<Chord> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let key = Key::from_name(parts.pop()?)?;
        let mut c = Chord::key(key);
        for p in parts {
            match p {
                "Primary" => c.primary = true,
                "Shift" => c.shift = true,
                "Alt" => c.alt = true,
                _ => return None,
            }
        }
        Some(c)
    }

    /// In words, for search: `Shift+Cmd+Z` on macOS, `Ctrl+Shift+Z` elsewhere. On screen
    /// macOS shortcuts are drawn with the key symbols (`widgets::shortcut`).
    pub fn text(self) -> String {
        let mods: &[(bool, &str)] = if cfg!(target_os = "macos") {
            &[
                (self.alt, "Option+"),
                (self.shift, "Shift+"),
                (self.primary, "Cmd+"),
            ]
        } else {
            &[
                (self.primary, "Ctrl+"),
                (self.shift, "Shift+"),
                (self.alt, "Alt+"),
            ]
        };
        let mut s: String = mods.iter().filter(|(on, _)| *on).map(|(_, m)| *m).collect();
        s.push_str(key_name(self.key));
        s
    }

    /// Chords a text field needs while it is being edited: single keys and Shift chords
    /// type text, and the primary key with A, C, V, X, Z (and Y) edit it. They go to the
    /// field, not to the program's actions.
    pub fn types_text(self) -> bool {
        let editing = self.primary
            && !self.alt
            && matches!(
                self.key,
                Key::A | Key::C | Key::V | Key::X | Key::Z | Key::Y
            );
        // Moving through the text and deleting in it, with any modifiers.
        let moving = matches!(
            self.key,
            Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Home
                | Key::End
                | Key::Delete
                | Key::Backspace
        );
        editing
            || moving
            || !self.primary && !self.alt && !is_function_key(self.key) && self.key != Key::Escape
    }
}

fn is_function_key(k: Key) -> bool {
    use Key::*;
    matches!(
        k,
        F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12
    )
}

/// A key as it is written in menus. The arrows are the ones the fonts have.
pub fn key_name(k: Key) -> &'static str {
    match k {
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Quote => "'",
        k => k.symbol_or_name(),
    }
}

/// The groups in menus, the palette and the shortcut editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    File,
    Edit,
    Tools,
    Comp,
    Layer,
    Anim,
    View,
    Time,
    Window,
    Help,
}

impl Group {
    pub const ALL: [Group; 10] = [
        Group::File,
        Group::Edit,
        Group::Tools,
        Group::Comp,
        Group::Layer,
        Group::Anim,
        Group::View,
        Group::Time,
        Group::Window,
        Group::Help,
    ];

    pub fn label_key(self) -> &'static str {
        match self {
            Group::File => "menu-file",
            Group::Edit => "menu-edit",
            Group::Tools => "menu-tools",
            Group::Comp => "menu-comp",
            Group::Layer => "menu-layer",
            Group::Anim => "menu-anim",
            Group::View => "menu-view",
            Group::Time => "menu-time",
            Group::Window => "menu-window",
            Group::Help => "menu-help",
        }
    }
}

macro_rules! actions {
    ($($name:ident = $id:literal, $group:ident, $label:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Action { $($name,)* }

        impl Action {
            /// The layers that can be made from nothing, wherever there is a list of them.
            pub const NEW_LAYERS: [(Action, Icon); 5] = [
                (Action::NewText, Icon::Text),
                (Action::NewSolid, Icon::Fill),
                (Action::NewAdjustment, Icon::Adjustment),
                (Action::NewNull, Icon::Null),
                (Action::NewShape, Icon::Shape),
            ];

            pub const ALL: &[Action] = &[$(Action::$name,)*];

            /// Stable id for the settings file.
            pub fn id(self) -> &'static str {
                match self { $(Action::$name => $id,)* }
            }

            pub fn group(self) -> Group {
                match self { $(Action::$name => Group::$group,)* }
            }

            /// Translation key of the action's name.
            pub fn label_key(self) -> &'static str {
                match self { $(Action::$name => $label,)* }
            }
        }
    };
}

actions! {
    NewProject = "file.new", File, "action-new-project";
    OpenProject = "file.open", File, "action-open";
    Save = "file.save", File, "action-save";
    SaveAs = "file.save-as", File, "action-save-as";
    Versions = "file.versions", File, "action-versions";
    Import = "file.import", File, "action-import";
    ImportFolder = "file.import-folder", File, "action-import-folder";
    NewFolder = "file.new-folder", File, "action-new-folder";
    ProjectSettings = "project.settings", File, "action-project-settings";
    FootageSettings = "footage.settings", File, "action-footage-settings";
    ReplaceFootage = "footage.replace", File, "action-replace-footage";
    UseProxy = "footage.use-proxy", File, "action-use-proxy";
    MakeProxy = "footage.make-proxy", File, "action-make-proxy";
    FindMissing = "file.find-missing", File, "action-find-missing";
    Collect = "file.collect", File, "action-collect";
    Export = "file.export", File, "action-export";
    ExportLottie = "file.export-lottie", File, "action-export-lottie";
    NewComp = "comp.new", Comp, "action-new-comp";
    CompSettings = "comp.settings", Comp, "action-comp-settings";
    CompMotionBlur = "comp.motion-blur", Comp, "action-comp-motion-blur";
    ToolSelect = "tool.select", Tools, "tool-select";
    ToolPen = "tool.pen", Tools, "tool-pen";
    ToolRectangle = "tool.rectangle", Tools, "tool-rectangle";
    ToolEllipse = "tool.ellipse", Tools, "tool-ellipse";
    ToolPolygon = "tool.polygon", Tools, "tool-polygon";
    ToolStar = "tool.star", Tools, "tool-star";
    ToolText = "tool.text", Tools, "tool-text";
    NewText = "layer.new-text", Layer, "action-new-text";
    NewSolid = "layer.new-solid", Layer, "action-new-solid";
    NewAdjustment = "layer.new-adjustment", Layer, "action-new-adjustment";
    NewNull = "layer.new-null", Layer, "action-new-null";
    NewShape = "layer.new-shape", Layer, "action-new-shape";
    NewMask = "layer.new-mask", Layer, "action-new-mask";
    FindEffect = "effect.find", Layer, "action-find-effect";
    SavePreset = "effect.save-preset", Layer, "action-save-preset";
    GroupShapes = "layer.group-shapes", Layer, "action-group-shapes";
    UngroupShapes = "layer.ungroup-shapes", Layer, "action-ungroup-shapes";
    ShapesToPaths = "layer.shapes-to-paths", Layer, "action-shapes-to-paths";
    RoundPaths = "layer.round-paths", Layer, "action-round-paths";
    TextToShapes = "layer.text-to-shapes", Layer, "action-text-to-shapes";
    TextToMasks = "layer.text-to-masks", Layer, "action-text-to-masks";
    RenameLayer = "layer.rename", Layer, "action-rename-layer";
    SplitLayer = "layer.split", Layer, "action-split-layer";
    Precompose = "layer.precompose", Layer, "action-precompose";
    OpenLayer = "layer.open-composition", Layer, "action-open-layer";
    ReplaceSource = "layer.replace-source", Layer, "action-replace-source";
    LayerUp = "layer.move-up", Layer, "action-layer-up";
    LayerDown = "layer.move-down", Layer, "action-layer-down";
    LayerTop = "layer.move-to-top", Layer, "action-layer-top";
    LayerBottom = "layer.move-to-bottom", Layer, "action-layer-bottom";
    LayerAbove = "layer.select-above", Layer, "action-layer-above";
    LayerBelow = "layer.select-below", Layer, "action-layer-below";
    StartHere = "layer.start-here", Layer, "action-start-here";
    EndHere = "layer.end-here", Layer, "action-end-here";
    TrimStart = "layer.trim-start", Layer, "action-trim-start";
    TrimEnd = "layer.trim-end", Layer, "action-trim-end";
    StretchLayer = "layer.stretch", Layer, "action-stretch-layer";
    ReverseLayer = "layer.reverse", Layer, "action-reverse-layer";
    TimeRemap = "layer.time-remap", Layer, "action-time-remap";
    FreezeFrame = "layer.freeze-frame", Layer, "action-freeze-frame";
    ToggleVideo = "layer.toggle-video", Layer, "action-toggle-video";
    ToggleSound = "layer.toggle-sound", Layer, "action-toggle-sound";
    ToggleSolo = "layer.toggle-solo", Layer, "action-toggle-solo";
    ToggleLock = "layer.toggle-lock", Layer, "action-toggle-lock";
    ToggleShy = "layer.toggle-shy", Layer, "action-toggle-shy";
    ToggleCollapse = "layer.toggle-collapse", Layer, "action-toggle-collapse";
    ToggleMotionBlur = "layer.toggle-motion-blur", Layer, "action-toggle-motion-blur";
    ToggleFrameBlend = "layer.toggle-frame-blend", Layer, "action-toggle-frame-blend";
    ToggleFrameMotion = "layer.toggle-frame-motion", Layer, "action-toggle-frame-motion";
    ToggleAdjustment = "layer.toggle-adjustment", Layer, "action-toggle-adjustment";
    ToggleGuide = "layer.toggle-guide", Layer, "action-toggle-guide";
    KeyEase = "key.ease", Anim, "action-key-ease";
    KeyEaseIn = "key.ease-in", Anim, "action-key-ease-in";
    KeyEaseOut = "key.ease-out", Anim, "action-key-ease-out";
    KeyEaseStrong = "key.ease-strong", Anim, "action-key-ease-strong";
    KeyLinear = "key.linear", Anim, "action-key-linear";
    KeyAuto = "key.auto", Anim, "action-key-auto";
    KeyHold = "key.hold", Anim, "action-key-hold";
    KeyPathLinear = "key.path-linear", Anim, "action-key-path-linear";
    KeyPathAuto = "key.path-auto", Anim, "action-key-path-auto";
    KeyRoving = "key.roving", Anim, "action-key-roving";
    SeparatePosition = "layer.separate-position", Anim, "action-separate-position";
    AutoOrient = "layer.auto-orient", Anim, "action-auto-orient";
    BakeExpressions = "layer.bake-expressions", Anim, "action-bake-expressions";
    PrevKey = "key.previous", Anim, "action-prev-key";
    NextKey = "key.next", Anim, "action-next-key";
    KeysEarlier = "key.earlier", Anim, "action-keys-earlier";
    KeysLater = "key.later", Anim, "action-keys-later";
    KeysEarlier10 = "key.earlier-10", Anim, "action-keys-earlier-10";
    KeysLater10 = "key.later-10", Anim, "action-keys-later-10";
    KeyHere = "key.here", Anim, "action-key-here";
    KeysReverse = "key.reverse", Anim, "action-keys-reverse";
    KeysBack = "key.there-and-back", Anim, "action-keys-back";
    KeysEven = "key.even", Anim, "action-keys-even";
    StaggerMore = "key.stagger-more", Anim, "action-stagger-more";
    StaggerLess = "key.stagger-less", Anim, "action-stagger-less";
    KeysAll = "key.select-all", Anim, "action-keys-all";
    KeysBefore = "key.select-before", Anim, "action-keys-before";
    KeysAfter = "key.select-after", Anim, "action-keys-after";
    KeysEqual = "key.select-equal", Anim, "action-keys-equal";
    Undo = "edit.undo", Edit, "action-undo";
    Redo = "edit.redo", Edit, "action-redo";
    Cut = "edit.cut", Edit, "action-cut";
    Copy = "edit.copy", Edit, "action-copy";
    Paste = "edit.paste", Edit, "action-paste";
    Duplicate = "edit.duplicate", Edit, "action-duplicate";
    Delete = "edit.delete", Edit, "action-delete";
    SelectAll = "edit.select-all", Edit, "action-select-all";
    Deselect = "edit.deselect", Edit, "action-deselect";
    Settings = "app.settings", Edit, "action-settings";
    Palette = "app.palette", View, "action-palette";
    GraphEditor = "view.graph", View, "action-graph-editor";
    HideShy = "view.hide-shy", View, "action-hide-shy";
    Transparency = "view.transparency", View, "action-transparency";
    Grid = "view.grid", View, "action-grid";
    SafeZones = "view.safe-zones", View, "action-safe-zones";
    Rulers = "view.rulers", View, "action-rulers";
    Region = "view.region", View, "action-region";
    Snapshot = "view.snapshot", View, "action-snapshot";
    Compare = "view.compare", View, "action-compare";
    ZoomIn = "view.zoom-in", View, "action-zoom-in";
    ZoomOut = "view.zoom-out", View, "action-zoom-out";
    ZoomFit = "view.zoom-fit", View, "action-zoom-fit";
    Zoom100 = "view.zoom-100", View, "action-zoom-100";
    FullScreen = "view.full-screen", View, "action-full-screen";
    ScaleUp = "app.scale-up", View, "action-scale-up";
    ScaleDown = "app.scale-down", View, "action-scale-down";
    ScaleReset = "app.scale-reset", View, "action-scale-reset";
    Mark = "marker.add", Time, "action-mark";
    MarkComp = "marker.add-to-composition", Time, "action-mark-comp";
    PrevMarker = "marker.previous", Time, "action-prev-marker";
    NextMarker = "marker.next", Time, "action-next-marker";
    WorkAreaStart = "work-area.start", Time, "action-work-area-start";
    WorkAreaEnd = "work-area.end", Time, "action-work-area-end";
    WorkAreaLayers = "work-area.layers", Time, "action-work-area-layers";
    WorkAreaWhole = "work-area.whole", Time, "action-work-area-whole";
    Play = "time.play", Time, "action-play";
    PrevFrame = "time.prev-frame", Time, "action-prev-frame";
    NextFrame = "time.next-frame", Time, "action-next-frame";
    Back10 = "time.back-10", Time, "action-back-10";
    Forward10 = "time.forward-10", Time, "action-forward-10";
    FirstFrame = "time.first-frame", Time, "action-first-frame";
    LastFrame = "time.last-frame", Time, "action-last-frame";
    WorkspaceStandard = "workspace.standard", Window, "action-workspace-standard";
    WorkspaceAnimation = "workspace.animation", Window, "action-workspace-animation";
    WorkspaceText = "workspace.text", Window, "action-workspace-text";
    WorkspaceReview = "workspace.review", Window, "action-workspace-review";
    WorkspaceReset = "workspace.reset", Window, "action-workspace-reset";
    WorkspaceSave = "workspace.save-as", Window, "action-workspace-save";
    NextPanel = "panel.next", Window, "action-next-panel";
    PrevPanel = "panel.previous", Window, "action-prev-panel";
    Shortcuts = "app.shortcuts", Help, "action-shortcuts";
    ClearCache = "app.clear-cache", Help, "action-clear-cache";
    CheckUpdates = "app.check-updates", Help, "action-check-updates";
}

impl Action {
    /// The workspace an action opens.
    pub fn preset(self) -> Option<crate::workspace::Preset> {
        use crate::workspace::Preset;
        Some(match self {
            Action::WorkspaceStandard => Preset::Standard,
            Action::WorkspaceAnimation => Preset::Animation,
            Action::WorkspaceText => Preset::Text,
            Action::WorkspaceReview => Preset::Review,
            _ => return None,
        })
    }

    /// The switch of the selected layers that an action turns on or off.
    pub fn switch(self) -> Option<mish_core::layer::Switch> {
        use mish_core::layer::Switch;
        Some(match self {
            Action::ToggleVideo => Switch::Visible,
            Action::ToggleSound => Switch::Audio,
            Action::ToggleSolo => Switch::Solo,
            Action::ToggleLock => Switch::Lock,
            Action::ToggleShy => Switch::Shy,
            Action::ToggleCollapse => Switch::Collapse,
            Action::ToggleMotionBlur => Switch::MotionBlur,
            Action::ToggleFrameBlend => Switch::FrameBlend,
            Action::ToggleFrameMotion => Switch::FrameMotion,
            Action::ToggleAdjustment => Switch::Adjustment,
            Action::ToggleGuide => Switch::Guide,
            _ => return None,
        })
    }

    /// Whether it does something with what is selected, in the timeline or in the project.
    pub fn on_selection(self) -> bool {
        match self {
            Action::FootageSettings
            | Action::ReplaceFootage
            | Action::UseProxy
            | Action::Cut
            | Action::Copy
            | Action::Paste
            | Action::Duplicate
            | Action::Delete
            | Action::Mark
            | Action::WorkAreaLayers => true,
            // Something new, or another time.
            Action::NewText
            | Action::NewSolid
            | Action::NewAdjustment
            | Action::NewNull
            | Action::NewShape
            | Action::FindEffect
            | Action::PrevKey
            | Action::NextKey => false,
            _ => matches!(self.group(), Group::Layer | Group::Anim),
        }
    }

    pub fn from_id(id: &str) -> Option<Action> {
        Action::ALL.iter().copied().find(|a| a.id() == id)
    }

    /// The MISH scheme (docs/SHORTCUTS.md).
    pub fn defaults(self) -> &'static [Chord] {
        use Key::*;
        // Constants, so the slices live in static memory.
        macro_rules! keys {
            ($($c:expr),*) => {{
                const KEYS: &[Chord] = &[$($c),*];
                KEYS
            }};
        }
        match self {
            Action::NewProject => keys![Chord::primary(N)],
            Action::OpenProject => keys![Chord::primary(O)],
            Action::Save => keys![Chord::primary(S)],
            Action::SaveAs => keys![Chord::primary(S).shift()],
            Action::Import => keys![Chord::primary(I)],
            Action::ImportFolder => keys![Chord::primary(I).shift()],
            Action::NewFolder => keys![Chord::primary(N).shift()],
            // J for how the footage is judged: rate, transparency, colour.
            Action::ProjectSettings => keys![Chord::primary(J).alt()],
            Action::FootageSettings => keys![Chord::primary(J)],
            Action::ReplaceFootage
            | Action::UseProxy
            | Action::MakeProxy
            | Action::FindMissing
            | Action::Collect => {
                keys![]
            }
            Action::Export => keys![Chord::primary(E)],
            Action::ExportLottie => keys![],
            // Compositions: the primary key and Alt, N for new, C for its settings.
            Action::NewComp => keys![Chord::primary(N).alt()],
            Action::CompSettings => keys![Chord::primary(C).alt()],
            // Tools are single keys: V to select as in most programs, P for the pen, then the
            // first letters: R, O for an oval, Y for a polygon, S for a star.
            Action::ToolSelect => keys![Chord::key(V)],
            Action::ToolPen => keys![Chord::key(P)],
            Action::ToolRectangle => keys![Chord::key(R)],
            Action::ToolEllipse => keys![Chord::key(O)],
            Action::ToolPolygon => keys![Chord::key(Y)],
            Action::ToolStar => keys![Chord::key(S)],
            Action::ToolText => keys![Chord::key(T)],
            // Layers: the primary key and Alt with the first letter, T for text, S for solid,
            // A for adjustment, E for an empty one, F for a figure, M for a mask.
            Action::NewShape => keys![Chord::primary(F).alt()],
            Action::NewMask => keys![Chord::primary(M).alt()],
            // F for finding; without Shift it is left for a search of everything.
            Action::FindEffect => keys![Chord::primary(F).shift()],
            Action::SavePreset
            | Action::RoundPaths
            | Action::TextToShapes
            | Action::TextToMasks => keys![],
            Action::GroupShapes => keys![Chord::primary(G)],
            Action::UngroupShapes => keys![Chord::primary(G).shift()],
            Action::ShapesToPaths => keys![Chord::primary(B).alt()],
            Action::NewText => keys![Chord::primary(T).alt()],
            Action::NewSolid => keys![Chord::primary(S).alt()],
            Action::NewAdjustment => keys![Chord::primary(A).alt()],
            Action::NewNull => keys![Chord::primary(E).alt()],
            // Into a composition of their own, and into that composition.
            Action::Precompose => keys![Chord::primary(C).shift()],
            Action::OpenLayer => keys![Chord::primary(Enter)],
            Action::ReplaceSource => keys![Chord::primary(V).alt()],
            // B for the blade that cuts a layer in two.
            Action::SplitLayer => keys![Chord::primary(B)],
            Action::RenameLayer => keys![Chord::key(F2)],
            // From layer to layer with the primary key and the arrows; with Alt they take
            // the selected ones along, with Shift as well all the way. The brackets are a
            // layer's ends: they bring one to the current time, with Alt they cut there.
            Action::LayerAbove => keys![Chord::primary(ArrowUp)],
            Action::LayerBelow => keys![Chord::primary(ArrowDown)],
            Action::LayerUp => keys![Chord::key(ArrowUp).alt()],
            Action::LayerDown => keys![Chord::key(ArrowDown).alt()],
            Action::LayerTop => keys![Chord::key(ArrowUp).alt().shift()],
            Action::LayerBottom => keys![Chord::key(ArrowDown).alt().shift()],
            Action::StartHere => keys![Chord::key(OpenBracket)],
            Action::EndHere => keys![Chord::key(CloseBracket)],
            Action::TrimStart => keys![Chord::key(OpenBracket).alt()],
            Action::TrimEnd => keys![Chord::key(CloseBracket).alt()],
            // Switches: H to hide, M to mute, L to lock. The others are in the timeline and
            // the menu.
            Action::ToggleVideo => keys![Chord::primary(H).shift()],
            Action::ToggleSound => keys![Chord::primary(M).shift()],
            Action::ToggleLock => keys![Chord::primary(L)],
            // Time: R for reverse.
            Action::ReverseLayer => keys![Chord::primary(R).alt()],
            Action::StretchLayer
            | Action::TimeRemap
            | Action::FreezeFrame
            | Action::KeyPathLinear
            | Action::KeyPathAuto
            | Action::KeyRoving
            | Action::SeparatePosition
            | Action::AutoOrient
            | Action::BakeExpressions => keys![],
            Action::ToggleSolo
            | Action::ToggleShy
            | Action::ToggleCollapse
            | Action::ToggleMotionBlur
            | Action::ToggleFrameBlend
            | Action::ToggleFrameMotion
            | Action::ToggleAdjustment
            | Action::ToggleGuide
            | Action::HideShy
            | Action::CompMotionBlur => keys![],
            // Arrows step a frame; with the primary key they go to a keyframe, with Alt
            // they take the selected ones along, with Shift as well by ten. With the primary
            // key and Shift each layer's go a frame farther than those of the one above.
            Action::PrevKey => keys![Chord::primary(ArrowLeft)],
            Action::NextKey => keys![Chord::primary(ArrowRight)],
            Action::KeysEarlier => keys![Chord::key(ArrowLeft).alt()],
            Action::KeysLater => keys![Chord::key(ArrowRight).alt()],
            Action::KeysEarlier10 => keys![Chord::key(ArrowLeft).alt().shift()],
            Action::KeysLater10 => keys![Chord::key(ArrowRight).alt().shift()],
            Action::StaggerLess => keys![Chord::primary(ArrowLeft).shift()],
            Action::StaggerMore => keys![Chord::primary(ArrowRight).shift()],
            // K for a keyframe here, R for reverse as with layers, with Shift there and back.
            Action::KeyHere => keys![Chord::key(K)],
            Action::KeysReverse => keys![Chord::key(R).alt()],
            Action::KeysBack => keys![Chord::key(R).alt().shift()],
            Action::KeysEven
            | Action::KeysAll
            | Action::KeysBefore
            | Action::KeysAfter
            | Action::KeysEqual => keys![],
            // Keyframes: E eases (Shift into the key, Alt out of it, both for a strong
            // ease); L linear, with Alt auto; H hold.
            Action::KeyEase => keys![Chord::key(E)],
            Action::KeyEaseIn => keys![Chord::key(E).shift()],
            Action::KeyEaseOut => keys![Chord::key(E).alt()],
            Action::KeyEaseStrong => keys![Chord::key(E).shift().alt()],
            Action::KeyLinear => keys![Chord::key(L)],
            Action::KeyAuto => keys![Chord::key(L).alt()],
            Action::KeyHold => keys![Chord::key(H)],
            Action::Undo => keys![Chord::primary(Z)],
            Action::Redo => keys![Chord::primary(Z).shift()],
            Action::Cut => keys![Chord::primary(X)],
            Action::Copy => keys![Chord::primary(C)],
            Action::Paste => keys![Chord::primary(V)],
            Action::Duplicate => keys![Chord::primary(D)],
            Action::Delete => keys![Chord::key(Delete), Chord::key(Backspace)],
            Action::SelectAll => keys![Chord::primary(A)],
            Action::Deselect => keys![Chord::primary(A).shift()],
            Action::Settings => keys![Chord::primary(Comma)],
            Action::Palette => keys![Chord::primary(K)],
            // G for the graph editor in the timeline.
            Action::GraphEditor => keys![Chord::key(G)],
            // Looking at the frame: the primary key with ' for the grid (Alt for safe
            // zones), R for rulers (Shift for a region), Shift+T for transparency, Shift+P to take a snapshot
            // and Alt+P to compare with it.
            Action::Grid => keys![Chord::primary(Quote)],
            Action::SafeZones => keys![Chord::primary(Quote).alt()],
            Action::Rulers => keys![Chord::primary(R)],
            Action::Region => keys![Chord::primary(R).shift()],
            Action::Transparency => keys![Chord::primary(T).shift()],
            Action::Snapshot => keys![Chord::primary(P).shift()],
            Action::Compare => keys![Chord::primary(P).alt()],
            Action::Shortcuts => keys![Chord::primary(Slash)],
            Action::CheckUpdates | Action::ClearCache | Action::Versions => keys![],
            // Workspaces: the primary key and Alt with 1 to 4, and 0 for the way it was.
            Action::WorkspaceStandard => keys![Chord::primary(Num1).alt()],
            Action::WorkspaceAnimation => keys![Chord::primary(Num2).alt()],
            Action::WorkspaceText => keys![Chord::primary(Num3).alt()],
            Action::WorkspaceReview => keys![Chord::primary(Num4).alt()],
            Action::WorkspaceReset => keys![Chord::primary(Num0).alt()],
            Action::WorkspaceSave => keys![],
            // From panel to panel: F6 as in other programs, and the key above Tab.
            Action::NextPanel => keys![Chord::key(F6), Chord::key(Backtick)],
            Action::PrevPanel => keys![Chord::key(F6).shift(), Chord::key(Backtick).shift()],
            // The view: zoom with the primary key and = - 0 1, as in documents.
            Action::ZoomIn => keys![Chord::primary(Equals)],
            Action::ZoomOut => keys![Chord::primary(Minus)],
            Action::ZoomFit => keys![Chord::primary(Num0)],
            Action::Zoom100 => keys![Chord::primary(Num1)],
            // F as in players, and what Windows has for it.
            Action::FullScreen => keys![Chord::key(F), Chord::key(F11)],
            // With Shift the whole interface instead of the picture.
            Action::ScaleUp => keys![Chord::primary(Equals).shift()],
            Action::ScaleDown => keys![Chord::primary(Minus).shift()],
            Action::ScaleReset => keys![Chord::primary(Num0).shift()],
            // M marks the selected layers, with Shift the composition; the keys with < and >
            // go from marker to marker. The brackets with Shift are the work area's ends.
            Action::Mark => keys![Chord::key(M)],
            Action::MarkComp => keys![Chord::key(M).shift()],
            Action::PrevMarker => keys![Chord::key(Comma)],
            Action::NextMarker => keys![Chord::key(Period)],
            Action::WorkAreaStart => keys![Chord::key(OpenBracket).shift()],
            Action::WorkAreaEnd => keys![Chord::key(CloseBracket).shift()],
            Action::WorkAreaLayers | Action::WorkAreaWhole => keys![],
            // Time: arrows step a frame, with Shift ten; Home and End go to the ends.
            Action::Play => keys![Chord::key(Space)],
            Action::PrevFrame => keys![Chord::key(ArrowLeft)],
            Action::NextFrame => keys![Chord::key(ArrowRight)],
            Action::Back10 => keys![Chord::key(ArrowLeft).shift()],
            Action::Forward10 => keys![Chord::key(ArrowRight).shift()],
            Action::FirstFrame => keys![Chord::key(Home)],
            Action::LastFrame => keys![Chord::key(End)],
        }
    }

    /// Whether holding the key repeats the action.
    pub fn repeats(self) -> bool {
        matches!(
            self,
            Action::Undo
                | Action::Redo
                | Action::ZoomIn
                | Action::ZoomOut
                | Action::ScaleUp
                | Action::ScaleDown
                | Action::PrevFrame
                | Action::NextFrame
                | Action::Back10
                | Action::Forward10
                | Action::LayerAbove
                | Action::LayerBelow
                | Action::LayerUp
                | Action::LayerDown
                | Action::PrevKey
                | Action::NextKey
                | Action::PrevMarker
                | Action::NextMarker
                | Action::KeysEarlier
                | Action::KeysLater
                | Action::KeysEarlier10
                | Action::KeysLater10
                | Action::StaggerMore
                | Action::StaggerLess
        )
    }
}

/// The primary key with X, C and V. egui turns them into clipboard events before the
/// program sees them, without saying whether the key is held.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClipboardKeys {
    down: Option<Key>,
}

impl ClipboardKeys {
    /// Make clipboard events key presses again, so that they are shortcuts like any other.
    /// For when no text is edited.
    pub fn restore(&mut self, input: &mut egui::InputState) {
        if !input.modifiers.command {
            self.down = None;
        }
        for e in &mut input.events {
            let key = match e {
                egui::Event::Cut => Key::X,
                egui::Event::Copy => Key::C,
                egui::Event::Paste(_) | egui::Event::PasteImage(_) => Key::V,
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed: false,
                    ..
                } => {
                    if self.down == Some(*key) || self.down == *physical_key {
                        self.down = None;
                    }
                    continue;
                }
                _ => continue,
            };
            *e = egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: self.down == Some(key),
                modifiers: Modifiers::COMMAND,
            };
            self.down = Some(key);
        }
    }
}

/// The shortcuts in effect: the defaults with the user's changes on top.
#[derive(Clone, Debug, PartialEq)]
pub struct Keymap {
    bound: HashMap<Action, Vec<Chord>>,
}

impl Default for Keymap {
    fn default() -> Keymap {
        Keymap {
            bound: Action::ALL
                .iter()
                .map(|a| (*a, a.defaults().to_vec()))
                .collect(),
        }
    }
}

impl Keymap {
    /// Defaults plus overrides from the settings file. Unknown actions and unreadable
    /// chords are skipped, so an old or hand-edited file never breaks the keyboard.
    pub fn with_overrides(overrides: &BTreeMap<String, Vec<String>>) -> Keymap {
        let mut k = Keymap::default();
        for (id, chords) in overrides {
            if let Some(a) = Action::from_id(id) {
                k.bound.insert(
                    a,
                    chords
                        .iter()
                        .filter_map(|c| Chord::from_config(c))
                        .collect(),
                );
            }
        }
        k
    }

    /// Only what differs from the defaults, for the settings file.
    pub fn overrides(&self) -> BTreeMap<String, Vec<String>> {
        Action::ALL
            .iter()
            .filter(|a| self.chords(**a) != a.defaults())
            .map(|a| {
                (
                    a.id().to_owned(),
                    self.chords(*a).iter().map(|c| c.to_config()).collect(),
                )
            })
            .collect()
    }

    pub fn chords(&self, a: Action) -> &[Chord] {
        self.bound.get(&a).map(Vec::as_slice).unwrap_or_default()
    }

    /// The first shortcut of an action, the one menus show.
    pub fn first(&self, a: Action) -> Option<Chord> {
        self.chords(a).first().copied()
    }

    pub fn set(&mut self, a: Action, chords: Vec<Chord>) {
        self.bound.insert(a, chords);
    }

    pub fn reset(&mut self, a: Action) {
        self.bound.insert(a, a.defaults().to_vec());
    }

    pub fn lookup(&self, c: Chord) -> Option<Action> {
        Action::ALL
            .iter()
            .copied()
            .find(|a| self.chords(*a).contains(&c))
    }

    /// Chords bound to more than one action.
    pub fn conflicts(&self) -> Vec<(Chord, Vec<Action>)> {
        let mut by_chord: BTreeMap<Chord, Vec<Action>> = BTreeMap::new();
        for a in Action::ALL {
            for c in self.chords(*a) {
                by_chord.entry(*c).or_default().push(*a);
            }
        }
        by_chord.into_iter().filter(|(_, v)| v.len() > 1).collect()
    }

    /// Take only the presses that `wanted` stands for, also while a text is typed.
    pub fn take_only(&self, input: &mut egui::InputState, wanted: &[Action]) -> Vec<Action> {
        let mut fired = Vec::new();
        input.events.retain(|e| {
            let egui::Event::Key {
                key,
                physical_key,
                pressed: true,
                modifiers,
                ..
            } = e
            else {
                return true;
            };
            let chord = Chord::from_event(physical_key.unwrap_or(*key), *modifiers);
            let action = chord.and_then(|c| self.lookup(c));
            let Some(a) = action.filter(|a| wanted.contains(a)) else {
                return true;
            };
            fired.push(a);
            false
        });
        fired
    }

    /// Actions triggered by this frame's key presses, in order. `typing` is true while single
    /// keys are for a text field, a menu or a dialog, `writing` while a text field has the
    /// focus: then what is selected behind it is not meant. `pressing` is true while Space is
    /// for the focused control. Matched presses are removed so widgets do not see them too.
    pub fn take_triggered(
        &self,
        input: &mut egui::InputState,
        typing: bool,
        writing: bool,
        pressing: bool,
    ) -> Vec<Action> {
        let mut fired = Vec::new();
        input.events.retain(|e| {
            let egui::Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat,
                modifiers,
            } = e
            else {
                return true;
            };
            // The physical position decides; the logical key is only a fallback for
            // platforms that do not report positions.
            let Some(chord) = Chord::from_event(physical_key.unwrap_or(*key), *modifiers) else {
                return true;
            };
            if typing && chord.types_text() || pressing && chord == Chord::key(Key::Space) {
                return true;
            }
            match self.lookup(chord) {
                Some(a) if writing && a.on_selection() => true,
                Some(a) if !*repeat || a.repeats() => {
                    fired.push(a);
                    false
                }
                Some(_) => false,
                None => true,
            }
        });
        fired
    }
}

/// The shortcut table of `docs/SHORTCUTS.md` (English names).
#[cfg(test)]
pub fn shortcuts_markdown() -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    for g in Group::ALL {
        let _ = writeln!(
            s,
            "\n### {}\n",
            crate::i18n::tr_in(crate::i18n::Lang::En, g.label_key())
        );
        let _ = writeln!(s, "| Action | macOS | Windows, Linux |");
        let _ = writeln!(s, "|---|---|---|");
        for a in Action::ALL.iter().filter(|a| a.group() == g) {
            let mac: Vec<String> = a.defaults().iter().map(|c| mac_text(*c)).collect();
            let pc: Vec<String> = a.defaults().iter().map(|c| pc_text(*c)).collect();
            let _ = writeln!(
                s,
                "| {} | {} | {} |",
                crate::i18n::tr_in(crate::i18n::Lang::En, a.label_key()),
                mac.join(", "),
                pc.join(", ")
            );
        }
    }
    s
}

#[cfg(test)]
fn mac_text(c: Chord) -> String {
    let mut s = String::new();
    for (on, m) in [(c.alt, "⌥"), (c.shift, "⇧"), (c.primary, "⌘")] {
        if on {
            s.push_str(m);
        }
    }
    format!("`{s}{}`", key_name(c.key))
}

#[cfg(test)]
fn pc_text(c: Chord) -> String {
    let mut s = String::new();
    for (on, m) in [(c.primary, "Ctrl+"), (c.shift, "Shift+"), (c.alt, "Alt+")] {
        if on {
            s.push_str(m);
        }
    }
    format!("`{s}{}`", key_name(c.key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, physical: Option<Key>, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: physical,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn fire(events: Vec<egui::Event>, typing: bool) -> (Vec<Action>, usize) {
        let mut input = egui::InputState::default();
        input.events = events;
        let fired = Keymap::default().take_triggered(&mut input, typing, typing, false);
        (fired, input.events.len())
    }

    #[test]
    fn ids_and_labels_are_unique_and_translated() {
        let mut ids = std::collections::HashSet::new();
        for a in Action::ALL {
            assert!(ids.insert(a.id()), "duplicate id {}", a.id());
            assert_eq!(Action::from_id(a.id()), Some(*a));
            for lang in crate::i18n::Lang::ALL {
                assert_ne!(
                    crate::i18n::tr_in(lang, a.label_key()),
                    a.label_key(),
                    "{lang:?} has no {}",
                    a.label_key()
                );
            }
        }
        for g in Group::ALL {
            assert_ne!(
                crate::i18n::tr_in(crate::i18n::Lang::Ru, g.label_key()),
                g.label_key()
            );
        }
    }

    #[test]
    fn the_default_scheme_has_no_conflicts() {
        assert_eq!(Keymap::default().conflicts(), vec![]);
    }

    /// Russian layout: the Z key types "я", which has no egui key of its own, so egui
    /// reports the physical key as both. Undo must fire and the event must be consumed.
    #[test]
    fn undo_works_on_the_russian_layout() {
        let (fired, left) = fire(vec![press(Key::Z, Some(Key::Z), Modifiers::COMMAND)], false);
        assert_eq!(fired, vec![Action::Undo]);
        assert_eq!(left, 0);
        let redo = Modifiers::COMMAND | Modifiers::SHIFT;
        let (fired, _) = fire(vec![press(Key::Z, Some(Key::Z), redo)], false);
        assert_eq!(fired, vec![Action::Redo]);
    }

    /// Where a layout puts a different character on a key (the Russian layout types "." on
    /// the key that is "/" in US English), the position decides, not the character.
    #[test]
    fn the_physical_position_wins_over_the_character() {
        // Physical "/" typing "." on the Russian layout: the shortcuts window opens.
        let (fired, _) = fire(
            vec![press(Key::Period, Some(Key::Slash), Modifiers::COMMAND)],
            false,
        );
        assert_eq!(fired, vec![Action::Shortcuts]);
        // Physical "." typing "ю" is not the shortcut for "/".
        let (fired, left) = fire(
            vec![press(Key::Period, Some(Key::Period), Modifiers::COMMAND)],
            false,
        );
        assert_eq!(fired, vec![]);
        assert_eq!(left, 1);
    }

    #[test]
    fn typing_keeps_single_keys_but_not_primary_chords() {
        let (fired, _) = fire(vec![press(Key::S, Some(Key::S), Modifiers::COMMAND)], true);
        assert_eq!(fired, vec![Action::Save]);
        // Text editing chords belong to the field being edited.
        for k in [Key::A, Key::Z, Key::C, Key::V] {
            let (fired, left) = fire(vec![press(k, Some(k), Modifiers::COMMAND)], true);
            assert_eq!(fired, vec![], "{k:?}");
            assert_eq!(left, 1);
        }
        let (fired, _) = fire(vec![press(Key::Z, Some(Key::Z), Modifiers::COMMAND)], false);
        assert_eq!(fired, vec![Action::Undo], "outside a text field it is Undo");
        let (fired, left) = fire(vec![press(Key::S, Some(Key::S), Modifiers::NONE)], true);
        assert_eq!(fired, vec![]);
        assert_eq!(left, 1);
        // What is selected behind the field is not meant.
        for (k, a) in [
            (Key::D, Action::Duplicate),
            (Key::B, Action::SplitLayer),
            (Key::L, Action::ToggleLock),
            (Key::G, Action::GroupShapes),
        ] {
            let key = || vec![press(k, Some(k), Modifiers::COMMAND)];
            assert_eq!(fire(key(), true), (vec![], 1), "{a:?}");
            assert_eq!(fire(key(), false), (vec![a], 0));
        }
    }

    #[test]
    fn held_keys_repeat_only_where_it_makes_sense() {
        let mut held = press(Key::S, Some(Key::S), Modifiers::COMMAND);
        if let egui::Event::Key { repeat, .. } = &mut held {
            *repeat = true;
        }
        let (fired, left) = fire(vec![held], false);
        assert_eq!(fired, vec![]);
        assert_eq!(left, 0, "a held shortcut is still not passed on to widgets");
    }

    /// What egui sends for the primary key with C, X and V: the first press counts, also
    /// again after the key went up, and held keys do not paste over and over.
    #[test]
    fn clipboard_events_are_shortcuts() {
        let mut keys = ClipboardKeys::default();
        let mut fire = |modifiers: Modifiers, events: Vec<egui::Event>| {
            let mut input = egui::InputState::default();
            input.modifiers = modifiers;
            input.events = events;
            keys.restore(&mut input);
            Keymap::default().take_triggered(&mut input, false, false, false)
        };
        let cmd = Modifiers::COMMAND;
        let paste = || egui::Event::Paste("text".into());
        let up = egui::Event::Key {
            key: Key::V,
            physical_key: Some(Key::V),
            pressed: false,
            repeat: false,
            modifiers: cmd,
        };
        assert_eq!(fire(cmd, vec![egui::Event::Copy]), [Action::Copy]);
        assert_eq!(fire(cmd, vec![egui::Event::Cut]), [Action::Cut]);
        assert_eq!(fire(cmd, vec![paste()]), [Action::Paste]);
        assert_eq!(fire(cmd, vec![paste(), paste()]), [], "held");
        assert_eq!(fire(cmd, vec![up, paste()]), [Action::Paste]);
        assert_eq!(fire(Modifiers::NONE, vec![]), []);
        assert_eq!(fire(cmd, vec![paste()]), [Action::Paste]);
    }

    #[test]
    fn overrides_round_trip_and_conflicts_are_found() {
        let mut k = Keymap::default();
        k.set(Action::Palette, vec![Chord::primary(Key::S)]);
        let saved = k.overrides();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved["app.palette"], vec!["Primary+S".to_owned()]);
        let back = Keymap::with_overrides(&saved);
        assert_eq!(back, k);
        assert_eq!(
            back.conflicts(),
            vec![(Chord::primary(Key::S), vec![Action::Save, Action::Palette])]
        );
        let mut back = back;
        back.reset(Action::Palette);
        assert!(back.overrides().is_empty());
        // Junk in the file is ignored.
        let junk: BTreeMap<_, _> = [
            ("no.such".to_owned(), vec!["Primary+S".to_owned()]),
            (
                "file.save".to_owned(),
                vec!["Hyper+Q".to_owned(), "Alt+F5".to_owned()],
            ),
        ]
        .into();
        let k = Keymap::with_overrides(&junk);
        assert_eq!(k.chords(Action::Save), &[Chord::key(Key::F5).alt()]);
    }

    #[test]
    fn chords_read_back() {
        for a in Action::ALL {
            for c in a.defaults() {
                assert_eq!(Chord::from_config(&c.to_config()), Some(*c));
            }
        }
    }

    /// `docs/SHORTCUTS.md` lists the defaults. `MISH_UPDATE_DOCS=1` rewrites it.
    #[test]
    fn the_shortcut_document_is_current() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/SHORTCUTS.md");
        let doc = std::fs::read_to_string(&path).unwrap_or_default();
        let (start, end) = ("<!-- table:begin -->", "<!-- table:end -->");
        let table = shortcuts_markdown();
        let (Some(a), Some(b)) = (doc.find(start), doc.find(end)) else {
            panic!("{} needs the {start} and {end} markers", path.display());
        };
        let current = &doc[a + start.len()..b];
        let wanted = format!("{table}\n");
        if current != wanted {
            if std::env::var_os("MISH_UPDATE_DOCS").is_some() {
                let new = format!("{}{start}{wanted}{}", &doc[..a], &doc[b..]);
                std::fs::write(&path, new).expect("write SHORTCUTS.md");
            } else {
                panic!("docs/SHORTCUTS.md is out of date: run with MISH_UPDATE_DOCS=1");
            }
        }
    }
}
