// SPDX-License-Identifier: GPL-3.0-only
//! What the shader of an effect gets without writing it: its parameters by name, its inputs,
//! and where they lie.

use crate::{Description, ParamKind, Unit, Values};
use std::fmt::Write;

/// How many pictures a pass can read.
pub const INPUTS: usize = 4;

/// An input as the shader finds it: from the target's picture to its own pixels.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputU {
    pub scale: [f32; 2],
    pub offset: [f32; 2],
}

/// Binding 0 of a pass. Binding 1 are the parameters, from 2 on come the inputs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FxU {
    pub size: [f32; 2],
    pub scale: [f32; 2],
    pub numbers: [f32; 4],
    pub shrink: f32,
    pub pad: f32,
    pub origin: [f32; 2],
    pub inputs: [InputU; INPUTS],
}

/// The same for all effects. Places are in pixels of the picture that the effect makes, from
/// its top left corner, also in passes that are shrunk and for inputs of another size.
const HEAD: &str = "
struct Fx {
    // Of the whole picture, and its pixels to a pixel of the layer.
    size: vec2<f32>,
    scale: vec2<f32>,
    // Of this pass alone.
    numbers: vec4<f32>,
    // How many times smaller this pass is.
    shrink: f32,
    // The corner of the layer: what is laid out over a layer counts from here, for the picture
    // may be a part of it.
    origin: vec2<f32>,
    // From the places of this picture to the pixels of each input: scale and offset.
    inputs: array<vec4<f32>, 4>,
};
@group(0) @binding(0) var<uniform> fx: Fx;

// What a pass returns. After many effects a colour may be brighter than the picture can hold,
// and from the infinity that would be kept the next one makes no number at all.
fn finished(v: vec4<f32>) -> vec4<f32> {
    return stored(clamp(v, vec4<f32>(-65504.0), vec4<f32>(65504.0)));
}

// The place of the pixel that is worked on.
fn place(pos: vec4<f32>) -> vec2<f32> {
    return pos.xy * fx.shrink;
}
";

/// The functions of input `i`: `texel0(c)` is a pixel of its own, `at0(p)` the picture at a
/// place, straight between the pixels. Around the picture there is nothing.
fn input(out: &mut String, i: usize) {
    let binding = i + 2;
    let _ = write!(
        out,
        "
@group(0) @binding({binding}) var input{i}: texture_2d<f32>;
fn texel{i}(c: vec2<i32>) -> vec4<f32> {{
    let dims = vec2<i32>(textureDimensions(input{i}));
    if (any(c < vec2<i32>(0)) || any(c >= dims)) {{
        return vec4<f32>(0.0);
    }}
    return textureLoad(input{i}, c, 0);
}}
fn at{i}(p: vec2<f32>) -> vec4<f32> {{
    let c = p * fx.inputs[{i}].xy + fx.inputs[{i}].zw - 0.5;
    let f = floor(c);
    let t = c - f;
    let k = vec2<i32>(f);
    let a = mix(texel{i}(k), texel{i}(k + vec2<i32>(1, 0)), t.x);
    let b = mix(texel{i}(k + vec2<i32>(0, 1)), texel{i}(k + vec2<i32>(1, 1)), t.x);
    return mix(a, b, t.y);
}}
"
    );
}

/// The whole shader of an effect. In front of it belongs what all passes of the renderer
/// share, `common.wgsl` of `mish-render`.
pub fn wgsl(d: &Description) -> String {
    wgsl_with(d, &crate::shader_text(d))
}

/// The same with this text for the effect's own.
pub fn wgsl_with(d: &Description, text: &str) -> String {
    let mut out = String::from(HEAD);
    out.push_str("struct Param {\n");
    for p in d.params {
        let kind = match p.kind {
            ParamKind::Number {
                unit: Unit::Pixels, ..
            }
            | ParamKind::Point { .. } => "vec2<f32>",
            ParamKind::Number { .. } | ParamKind::Angle { .. } => "f32",
            ParamKind::Color { .. } => "vec4<f32>",
            ParamKind::Switch { .. } | ParamKind::Menu { .. } => "u32",
        };
        let _ = writeln!(out, "    @size(16) {}: {kind},", p.id);
    }
    if d.params.is_empty() {
        out.push_str("    @size(16) nothing: f32,\n");
    }
    out.push_str("};\n@group(0) @binding(1) var<uniform> param: Param;\n");
    for i in 0..INPUTS {
        input(&mut out, i);
    }
    out.push_str(text);
    out
}

/// The bytes of `param`: 16 for each parameter.
pub fn param_block(v: &Values) -> Vec<u8> {
    let mut out = Vec::new();
    for (p, own) in v.of().params.iter().zip(v.all()) {
        let whole = matches!(p.kind, ParamKind::Switch { .. } | ParamKind::Menu { .. });
        for n in own {
            let four = if whole {
                (*n as u32).to_le_bytes()
            } else {
                (*n as f32).to_le_bytes()
            };
            out.extend(four);
        }
    }
    out.resize(out.len().max(16), 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ALL, Input, PROBE, Picture};
    use wgpu::naga;

    const COMMON: &str = include_str!("../../mish-render/src/shaders/common.wgsl");

    #[test]
    fn every_shader_is_valid_and_has_its_passes() {
        for d in ALL.iter().copied().chain([&PROBE]) {
            let text = format!("{COMMON}\n{}", wgsl(d));
            let module = match naga::front::wgsl::parse_str(&text) {
                Ok(m) => m,
                Err(e) => panic!("{}: {}", d.id, e.emit_to_string(&text)),
            };
            let mut check = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            );
            if let Err(e) = check.validate(&module) {
                panic!("{}: {}", d.id, e.emit_to_string(&text));
            }
            assert!(!d.shader.contains("stored("), "{}: finished(..)", d.id);
            let v = Values::new(d, [1920.0, 1080.0], |_| None, |c| c);
            let picture = Picture {
                size: [1920, 1080],
                scale: [1.0; 2],
            };
            let passes = (d.passes)(&v, &picture);
            for (i, p) in passes.iter().enumerate() {
                let known = module.entry_points.iter().any(|e| e.name == p.entry);
                assert!(known, "{}: no {}", d.id, p.entry);
                assert!(p.inputs.len() <= INPUTS, "{}", d.id);
                assert!([1, 2, 4, 8, 16].contains(&p.shrink), "{}", d.id);
                let earlier = |n: &Input| !matches!(n, Input::Pass(n) if *n >= i);
                assert!(p.inputs.iter().all(earlier), "{}: {p:?}", d.id);
            }
            assert!(passes.last().is_none_or(|p| p.shrink == 1), "{}", d.id);
        }
    }

    #[test]
    fn the_shader_reads_what_is_written() {
        // Every size and offset as WGSL lays them out.
        assert_eq!(size_of::<FxU>(), 48 + 16 * INPUTS);
        assert_eq!(std::mem::offset_of!(FxU, origin), 40);
        assert_eq!(std::mem::offset_of!(FxU, inputs), 48);
        for d in ALL {
            let v = Values::new(d, [8.0; 2], |_| None, |c| c);
            assert_eq!(param_block(&v).len(), 16 * d.params.len().max(1));
        }
    }
}
