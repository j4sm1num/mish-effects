// SPDX-License-Identifier: GPL-3.0-only
//! The interface's own icon set: `assets/icons/*.svg`, drawn on a 16-unit grid with 1.5
//! strokes in white. Each icon is rasterised with resvg at the screen's pixel density the
//! first time it is drawn at a size, kept as a texture, and tinted by the caller.

use egui::{Color32, ColorImage, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;

macro_rules! icons {
    ($($name:ident => $file:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($name,)*
        }

        impl Icon {
            #[cfg(test)]
            pub const ALL: &[Icon] = &[$(Icon::$name,)*];

            fn svg(self) -> &'static str {
                match self {
                    $(Icon::$name => include_str!(concat!("../../../assets/icons/", $file, ".svg")),)*
                }
            }
        }
    };
}

icons! {
    Adjustment => "adjustment",
    AlignCenter => "align-center",
    AlignLeft => "align-left",
    AlignRight => "align-right",
    Animator => "animator",
    Blend => "blend",
    Camera => "camera",
    Check => "check",
    Checker => "checker",
    Close => "close",
    ChevronDown => "chevron-down",
    ChevronRight => "chevron-right",
    Collapse => "collapse",
    Comp => "comp",
    Compare => "compare",
    Effect => "effect",
    Ellipse => "ellipse",
    Exposure => "exposure",
    Expression => "expression",
    Eye => "eye",
    EyeOff => "eye-off",
    Fill => "fill",
    Folder => "folder",
    FolderOpen => "folder-open",
    Footage => "footage",
    Gpu => "gpu",
    Graph => "graph",
    Grid => "grid",
    Group => "group",
    Guide => "guide",
    FullScreen => "full-screen",
    Loop => "loop",
    Window => "window",
    Invert => "invert",
    JustifyAll => "justify-all",
    LettersAbove => "letters-above",
    LettersBelow => "letters-below",
    LettersCapitals => "letters-capitals",
    LettersSmall => "letters-small",
    JustifyCenter => "justify-center",
    JustifyLeft => "justify-left",
    JustifyRight => "justify-right",
    KeyAuto => "key-auto",
    KeyCmd => "key-cmd",
    KeyEase => "key-ease",
    KeyEaseIn => "key-ease-in",
    KeyEaseOut => "key-ease-out",
    KeyEaseStrong => "key-ease-strong",
    KeyHold => "key-hold",
    KeyLinear => "key-linear",
    KeyOption => "key-option",
    KeyShift => "key-shift",
    Keyboard => "keyboard",
    Layers => "layers",
    LayersBottom => "layers-bottom",
    LayersCenter => "layers-center",
    LayersLeft => "layers-left",
    LayersMiddle => "layers-middle",
    LayersRight => "layers-right",
    LayersTop => "layers-top",
    Light => "light",
    Link => "link",
    Lock => "lock",
    Magnet => "magnet",
    MagnetOff => "magnet-off",
    Mask => "mask",
    Matte => "matte",
    Model => "model",
    More => "more",
    MotionBlur => "motion-blur",
    Null => "null",
    OpMerge => "op-merge",
    OpOffset => "op-offset",
    OpPucker => "op-pucker",
    OpRepeat => "op-repeat",
    OpRound => "op-round",
    OpShake => "op-shake",
    OpTrim => "op-trim",
    OpTwist => "op-twist",
    OpWiggle => "op-wiggle",
    OpZigZag => "op-zigzag",
    Path => "path",
    Pen => "pen",
    Play => "play",
    Plus => "plus",
    Polygon => "polygon",
    Preset => "preset",
    Rectangle => "rectangle",
    Redo => "redo",
    Region => "region",
    Reset => "reset",
    Ruler => "ruler",
    Safe => "safe",
    Save => "save",
    Search => "search",
    Select => "select",
    Snapshot => "snapshot",
    Shape => "shape",
    Shy => "shy",
    Solo => "solo",
    Sound => "sound",
    SoundOff => "sound-off",
    Split => "split",
    SpreadBottom => "spread-bottom",
    SpreadCenter => "spread-center",
    SpreadLeft => "spread-left",
    SpreadMiddle => "spread-middle",
    SpreadRight => "spread-right",
    SpreadTop => "spread-top",
    SelectorRange => "selector-range",
    SelectorWiggle => "selector-wiggle",
    Star => "star",
    StepBack => "step-back",
    StepForward => "step-forward",
    Stop => "stop",
    Stopwatch => "stopwatch",
    TextVertical => "text-vertical",
    Stroke => "stroke",
    Sliders => "sliders",
    Switches => "switches",
    Text => "text",
    ToEnd => "to-end",
    ToStart => "to-start",
    Undo => "undo",
    Unlock => "unlock",
    Warning => "warning",
}

/// Textures per icon and pixel size, kept in egui's temporary memory.
#[derive(Clone, Default)]
struct Cache(HashMap<(Icon, u32), TextureHandle>);

/// Draw `icon` filling `rect`, tinted with `tint`.
pub fn paint(ui: &egui::Ui, icon: Icon, rect: Rect, tint: Color32) {
    let px = (rect.width() * ui.pixels_per_point()).round().max(1.0) as u32;
    let ctx = ui.ctx();
    let key = egui::Id::unique("mish-icons");
    let cached = ctx.memory_mut(|m| {
        m.data
            .get_temp_mut_or_default::<Cache>(key)
            .0
            .get(&(icon, px))
            .map(TextureHandle::id)
    });
    // Not inside `memory_mut`: loading a texture locks the context again.
    let texture = cached.unwrap_or_else(|| {
        let handle = ctx.load_texture(
            format!("icon-{icon:?}-{px}"),
            rasterize(icon, px),
            TextureOptions::LINEAR,
        );
        let id = handle.id();
        ctx.memory_mut(|m| {
            m.data
                .get_temp_mut_or_default::<Cache>(key)
                .0
                .insert((icon, px), handle);
        });
        id
    });
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture, rect, uv, tint);
}

/// White icon on transparent, premultiplied, `px` square.
fn rasterize(icon: Icon, px: u32) -> ColorImage {
    let tree = resvg::usvg::Tree::from_str(
        icon.svg(),
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .expect("icons are checked by a test");
    let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(px, px) else {
        return ColorImage::filled([1, 1], Color32::TRANSPARENT);
    };
    let scale = px as f32 / tree.size().width();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon parses, has the 16-unit grid and draws something at 16 px.
    #[test]
    fn every_icon_renders() {
        for &icon in Icon::ALL {
            let tree = resvg::usvg::Tree::from_str(
                icon.svg(),
                &resvg::usvg::Options::default(),
                &resvg::usvg::Resolvers::default(),
            )
            .unwrap_or_else(|e| panic!("{icon:?}: {e}"));
            assert_eq!(tree.size().width(), 16.0, "{icon:?}");
            let img = rasterize(icon, 16);
            let ink = img.pixels().iter().filter(|p| p.a() > 0).count();
            assert!(ink > 12, "{icon:?} draws {ink} pixels");
        }
    }
}
