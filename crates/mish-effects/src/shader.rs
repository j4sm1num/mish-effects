// SPDX-License-Identifier: GPL-3.0-only
//! What the shader of an effect gets without writing it: its parameters by name, its inputs,
//! and where they lie.

use crate::{Description, POINTS, ParamKind, Unit, Values};
use std::fmt::Write;

/// How many pictures a pass can read.
pub const INPUTS: usize = 8;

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
    pub linear: f32,
    pub origin: [f32; 2],
    pub inputs: [InputU; INPUTS],
    /// See [`Values::layer`].
    pub corner: [f32; 2],
    pub across: [f32; 2],
    pub down: [f32; 2],
    pub rest: [f32; 2],
    /// From the places of this picture to the pixels of [`Input::Layer`](crate::Input::Layer):
    /// the rows of a 2×3 matrix.
    pub map_x: [f32; 4],
    pub map_y: [f32; 4],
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
    // 1 if the working space counts light, 0 if it has what a screen gets.
    linear: f32,
    // The corner of the layer: what is laid out over a layer counts from here, for the picture
    // may be a part of it.
    origin: vec2<f32>,
    // From the places of this picture to the pixels of each input: scale and offset.
    inputs: array<vec4<f32>, INPUTS>,
    // The upper left corner of the layer, the way along its upper edge and down its left one.
    corner: vec2<f32>,
    across: vec2<f32>,
    down: vec2<f32>,
    rest: vec2<f32>,
    // From the places of this picture to the pixels of the other layer.
    map_x: vec4<f32>,
    map_y: vec4<f32>,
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

// Where a place is on the layer: from 0 at its left edge to 1 at the right one, and from the
// upper to the lower one.
fn on_layer(p: vec2<f32>) -> vec2<f32> {
    let d = p - fx.corner;
    let whole = fx.across.x * fx.down.y - fx.across.y * fx.down.x;
    if (abs(whole) < 1e-9) {
        return vec2<f32>(0.5);
    }
    let to = vec2<f32>(d.x * fx.down.y - d.y * fx.down.x, fx.across.x * d.y - fx.across.y * d.x);
    return to / whole;
}

// How bright a colour looks on a screen, in front of black: from 0 to 1.
fn brightness(c: vec4<f32>) -> f32 {
    let seen = clamp(to_screen(c.rgb), vec3<f32>(0.0), vec3<f32>(1.0));
    return dot(seen, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The way back.
fn from_layer(q: vec2<f32>) -> vec2<f32> {
    return fx.corner + fx.across * q.x + fx.down * q.y;
}
";

/// For effects on colours, see the file.
const COLOR: &str = include_str!("shaders/color.wgsl");

/// What every effect gets, for [`crate::shader_version`].
pub(crate) const SHARED: [&str; 3] = [HEAD, COLOR, BLUR];

/// The passes of [`crate::blur`].
const BLUR: &str = include_str!("shaders/blur.wgsl");

/// `along_<id>(x)`, what the curve makes of a number: [`crate::curve::along`]. The points are
/// read where they are, for a copy of them all for each pixel takes longer than the rest.
fn along(out: &mut String, id: &str) {
    let last = POINTS - 1;
    let _ = write!(
        out,
        "
fn along_{id}(x: f32) -> f32 {{
    let first = param.{id}[0];
    let last = param.{id}[{last}];
    if (x <= first.x) {{
        return first.y + (x - first.x) * select(0.0, first.z, first.x <= 0.0);
    }}
    if (x >= last.x) {{
        return last.y + (x - last.x) * select(0.0, last.z, last.x >= 1.0);
    }}
    var i = 1;
    while (i < {last} && param.{id}[i].x < x) {{
        i = i + 1;
    }}
    let a = param.{id}[i - 1];
    let b = param.{id}[i];
    let h = max(b.x - a.x, 1e-6);
    let t = (x - a.x) / h;
    let u = t * t;
    let v = u * t;
    return (2.0 * v - 3.0 * u + 1.0) * a.y + (v - 2.0 * u + t) * h * a.z
        + (3.0 * u - 2.0 * v) * b.y + (v - u) * h * b.z;
}}
"
    );
}

/// The functions of input `i`: `texel0(c)` is a pixel of its own, `at0(p)` the picture at a
/// place, straight between the pixels, `soft0(p)` the same without a trace of the pixels of a
/// smaller picture. Around the picture there is nothing. `map0(p)` is the picture of another
/// layer at a place of this one; around that its edge goes on.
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
fn map{i}(p: vec2<f32>) -> vec4<f32> {{
    let q = vec2<f32>(dot(fx.map_x.xyz, vec3<f32>(p, 1.0)), dot(fx.map_y.xyz, vec3<f32>(p, 1.0)));
    let last = vec2<f32>(textureDimensions(input{i})) - 1.0;
    let c = clamp(q - 0.5, vec2<f32>(0.0), last);
    let f = floor(c);
    let t = c - f;
    let k = vec2<i32>(f);
    let far = min(k + 1, vec2<i32>(last));
    let a = mix(texel{i}(k), texel{i}(vec2<i32>(far.x, k.y)), t.x);
    let b = mix(texel{i}(vec2<i32>(k.x, far.y)), texel{i}(far), t.x);
    return mix(a, b, t.y);
}}
fn soft{i}(p: vec2<f32>) -> vec4<f32> {{
    if (fx.inputs[{i}].x >= 1.0) {{
        return at{i}(p);
    }}
    let c = p * fx.inputs[{i}].xy + fx.inputs[{i}].zw - 0.5;
    let f = floor(c);
    let t = c - f;
    let k = vec2<i32>(f);
    // A smooth curve over four pixels each way: the shares of the outer and the inner ones.
    let s = 1.0 - t;
    let u = array<vec2<f32>, 4>(
        s * s * s / 6.0,
        (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0,
        (3.0 * s * s * s - 6.0 * s * s + 4.0) / 6.0,
        t * t * t / 6.0,
    );
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < 4; y = y + 1) {{
        for (var x = 0; x < 4; x = x + 1) {{
            sum = sum + texel{i}(k + vec2<i32>(x - 1, y - 1)) * (u[x].x * u[y].y);
        }}
    }}
    return sum;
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
    let mut out = HEAD.replace("INPUTS", &INPUTS.to_string());
    out.push_str("struct Param {\n");
    for p in d.params {
        if p.kind == ParamKind::Curve {
            let size = 16 * POINTS;
            let _ = writeln!(
                out,
                "    @size({size}) {}: array<vec4<f32>, {POINTS}>,",
                p.id
            );
            continue;
        }
        let kind = match p.kind {
            ParamKind::Number {
                unit: Unit::Pixels, ..
            }
            | ParamKind::Point { .. } => "vec2<f32>",
            ParamKind::Number { .. } | ParamKind::Angle { .. } => "f32",
            ParamKind::Curve | ParamKind::File | ParamKind::Names { .. } | ParamKind::Layer => {
                "f32"
            }
            ParamKind::Color { .. } => "vec4<f32>",
            ParamKind::Switch { .. } | ParamKind::Menu { .. } | ParamKind::Choice { .. } => "u32",
        };
        let _ = writeln!(out, "    @size(16) {}: {kind},", p.id);
    }
    if d.params.is_empty() {
        out.push_str("    @size(16) nothing: f32,\n");
    }
    out.push_str("};\n@group(0) @binding(1) var<uniform> param: Param;\n");
    // Those that it reads; the passes that all have read the first.
    let reads = |i: usize| {
        let all = ["texel", "at", "soft", "map"].map(|f| format!("{f}{i}("));
        i == 0 || all.iter().any(|f| text.contains(f))
    };
    for i in (0..INPUTS).filter(|i| reads(*i)) {
        input(&mut out, i);
    }
    out.push_str(COLOR);
    out.push_str(BLUR);
    for p in d.params.iter().filter(|p| p.kind == ParamKind::Curve) {
        along(&mut out, p.id);
    }
    out.push_str(text);
    out
}

/// The bytes of `param`: 16 for each parameter, and for each point of a curve.
pub fn param_block(v: &Values) -> Vec<u8> {
    let mut out = Vec::new();
    for (p, own) in v.by_param() {
        let whole = matches!(
            p.kind,
            ParamKind::Switch { .. } | ParamKind::Menu { .. } | ParamKind::Choice { .. }
        );
        for n in own.iter().flatten() {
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
    use crate::{ALL, Category, Input, PROBE, Picture};
    use mish_core::Id;
    use mish_core::value::{BezierPath, Value};
    use wgpu::naga;

    const COMMON: &str = include_str!("../../mish-render/src/shaders/common.wgsl");

    /// Values with which an effect does something, by itself or by another layer.
    fn busy(d: &'static crate::Description, by: Option<Id>) -> Values {
        let get = |id: &str| {
            let p = d.param(id)?;
            Some(match p.kind {
                ParamKind::Number { range, .. } => {
                    Value::Scalar(range[0] + (range[1] - range[0]) * 0.7)
                }
                ParamKind::File => Value::Text("a.cube".into()),
                ParamKind::Layer => Value::Layer(by),
                ParamKind::Curve => Value::Path(BezierPath {
                    vertices: vec![[0.0, 1.0], [1.0, 0.0]],
                    in_tangents: vec![[0.0; 2]; 2],
                    out_tangents: vec![[0.0; 2]; 2],
                    ..BezierPath::default()
                }),
                // Not in the middle, where some have nothing to do.
                ParamKind::Point { .. } => Value::Vec2([400.0, 700.0]),
                _ => p.default_value([1920.0, 1080.0]),
            })
        };
        Values::new(d, [1920.0, 1080.0], get, |c| c)
    }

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
            let picture = Picture {
                size: [1920, 1080],
                scale: [1.0; 2],
            };
            let alone = (d.passes)(&busy(d, None), &picture);
            let layer = |p: &crate::Pass| p.inputs.contains(&Input::Layer);
            assert!(!alone.iter().any(layer), "{} has no other layer", d.id);
            if d.param(crate::PLACE.id) == Some(&crate::PLACE) {
                let by = (d.passes)(&busy(d, Some(Id(7))), &picture);
                assert!(by.iter().any(layer), "{} does not read it", d.id);
                check_passes(d, &module, &by);
            }
            let passes = alone;
            if d.category == Category::Control {
                assert!(passes.is_empty(), "{} is only a value", d.id);
                continue;
            }
            check_passes(d, &module, &passes);
        }
    }

    fn check_passes(d: &crate::Description, module: &naga::Module, passes: &[crate::Pass]) {
        assert!(!passes.is_empty(), "{}", d.id);
        for (i, p) in passes.iter().enumerate() {
            assert!(
                !p.table || (p.inputs.len() == 1 && p.shrink == 1),
                "{}",
                d.id
            );
            let known = p.table || module.entry_points.iter().any(|e| e.name == p.entry);
            assert!(known, "{}: no {}", d.id, p.entry);
            assert!(p.inputs.len() <= INPUTS, "{}", d.id);
            assert!([1, 2, 4, 8, 16].contains(&p.shrink), "{}", d.id);
            let earlier = |n: &Input| !matches!(n, Input::Pass(n) if *n >= i);
            assert!(p.inputs.iter().all(earlier), "{}: {p:?}", d.id);
        }
        assert!(passes.last().is_none_or(|p| p.shrink == 1), "{}", d.id);
    }

    #[test]
    fn the_shader_reads_what_is_written() {
        // Every size and offset as WGSL lays them out.
        assert_eq!(size_of::<FxU>(), 112 + 16 * INPUTS);
        assert_eq!(std::mem::offset_of!(FxU, origin), 40);
        assert_eq!(std::mem::offset_of!(FxU, inputs), 48);
        assert_eq!(std::mem::offset_of!(FxU, corner), 48 + 16 * INPUTS);
        assert_eq!(std::mem::offset_of!(FxU, down), 64 + 16 * INPUTS);
        assert_eq!(std::mem::offset_of!(FxU, map_x), 80 + 16 * INPUTS);
        for d in ALL {
            let v = Values::new(d, [8.0; 2], |_| None, |c| c);
            let curves = d.params.iter().filter(|p| p.kind == ParamKind::Curve);
            let places = d.params.len() + curves.count() * (POINTS - 1);
            assert_eq!(param_block(&v).len(), 16 * places.max(1));
        }
    }
}
