// SPDX-License-Identifier: GPL-3.0-only
//! Frame from snapshot: render graph, blending, mattes, color, cache.
//!
//! `render(snapshot, comp, time, quality) -> texture` is a pure function of its inputs
//! (docs/ARCHITECTURE.md): [`plan::plan`] turns the model into a graph of hashed nodes on
//! the CPU, and [`Engine`] runs that graph on the GPU. Working textures are `rgba16float`
//! (8 and 16 bit projects) or `rgba32float` (32 bit) with premultiplied alpha; 8 bits only
//! at output.
#![forbid(unsafe_code)]

pub mod blend;
pub mod budget;
pub mod effects;
pub mod engine;
pub mod footage;
pub mod frames;
pub mod plan;
pub mod profile;
pub mod vector;
pub mod window;

pub use engine::effects::{Reloaded, ShaderFolder, check_shader};
pub use engine::{
    CancelToken, Channel, Engine, Frame, Image, Latest, Look, Media, NoMedia, Output, Pixels,
    Planes, RenderError, Stats, working_format,
};
pub use footage::FootageMedia;
pub use frames::{Frames, Picture, Place, Stamps, frame_key};
pub use plan::{
    CompPlan, Depth, RenderSettings, WorkingColor, expression_problems, plan, region_pixels,
    text_style,
};
pub use profile::{LayerTime, Profile};
pub use window::LARGEST;
