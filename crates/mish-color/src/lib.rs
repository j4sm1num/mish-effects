// SPDX-License-Identifier: GPL-3.0-only
//! Color spaces, OCIO and LUTs behind the [`ColorEngine`] trait.
//!
//! The engine turns a [`Conversion`] into either a CPU function over RGBA pixels (export,
//! tests) or a WGSL function plus the data it reads (the renderer's GPU passes). This crate
//! knows nothing about wgpu: the renderer creates the textures and buffers from [`Shader`].
//!
//! The implementation is the `ocio` crate (a Rust port of OpenColorIO, ADR 004). Built-in
//! configs only for now: loading a config file from disk can run arbitrary LUT paths and is
//! decided together with the project color settings UI.
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Built-in OCIO config with ACES 2.0 (the default for managed projects).
pub const ACES_2_0: &str = "studio-config-v4.0.0_aces-v2.0_ocio-v2.5";
/// Built-in OCIO config with ACES 1.3.
pub const ACES_1_3: &str = "studio-config-v2.2.0_aces-v1.3_ocio-v2.4";

#[derive(Debug, thiserror::Error)]
pub enum ColorError {
    #[error("unknown color config {0:?}")]
    UnknownConfig(String),
    #[error("not a file of a color table: {0}")]
    NoTable(PathBuf),
    #[error("color conversion failed: {0}")]
    Ocio(String),
}

impl From<ocio::Error> for ColorError {
    fn from(e: ocio::Error) -> Self {
        ColorError::Ocio(e.to_string())
    }
}

/// One color conversion.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Conversion {
    /// From one color space of `config` to another.
    Spaces {
        config: String,
        from: String,
        to: String,
    },
    /// From a color space to a display through a view (the output transform).
    Display {
        config: String,
        from: String,
        display: String,
        view: String,
    },
    /// A LUT file (one of [`TABLES`]), applied forward or inverse.
    Lut { path: PathBuf, inverse: bool },
}

/// Texel format of a LUT texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LutFormat {
    R32Float,
    Rgba32Float,
}

/// A LUT texture read by a [`Shader`].
#[derive(Clone, Debug)]
pub struct LutTexture {
    pub binding: u32,
    /// 1, 2 or 3.
    pub dimensions: u32,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub format: LutFormat,
    /// Little endian texels, `width` per row, `height` rows per slice.
    pub data: Vec<u8>,
    pub bytes_per_row: u32,
}

/// A conversion as WGSL: `fn <name>(px: vec4<f32>) -> vec4<f32>` on straight (not
/// premultiplied) color, plus its resources, all in one bind group.
#[derive(Clone, Debug)]
pub struct Shader {
    pub wgsl: String,
    pub function: String,
    pub group: u32,
    /// Uniform buffer at `uniform_binding`, if the conversion has dynamic values.
    pub uniform_binding: Option<u32>,
    pub uniforms: Vec<u8>,
    pub textures: Vec<LutTexture>,
}

/// Color conversions for the renderer.
pub trait ColorEngine: Send + Sync {
    /// Convert straight RGBA pixels in place.
    fn apply(&self, conv: &Conversion, rgba: &mut [f32]) -> Result<(), ColorError>;
    /// The conversion as WGSL. Resources use `group`: the uniform buffer, if any, binding 0,
    /// and textures from `binding_start` (at least 1).
    fn shader(
        &self,
        conv: &Conversion,
        function: &str,
        group: u32,
        binding_start: u32,
    ) -> Result<Shader, ColorError>;
    /// Color space names of a config, for menus and validation.
    fn spaces(&self, config: &str) -> Result<Vec<String>, ColorError>;
    /// The default display and view of a config.
    fn default_display_view(&self, config: &str) -> Result<(String, String), ColorError>;
}

/// [`ColorEngine`] on the `ocio` crate. Configs and processors are cached.
#[derive(Default)]
pub struct Ocio {
    configs: Mutex<HashMap<String, Arc<ocio::Config>>>,
    processors: Mutex<HashMap<Conversion, Arc<ocio::Processor>>>,
}

impl std::fmt::Debug for Ocio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ocio")
    }
}

/// The kinds of files with colour tables that are read, by the ends of their names.
pub const TABLES: [&str; 9] = [
    "cube", "3dl", "csp", "spi1d", "spi3d", "vf", "itx", "m3d", "mga",
];

/// The largest file with a table that is read. One of 129 colours a side has 60 MB.
const LARGEST_TABLE: u64 = 128 << 20;

/// Projects come from anywhere: no folders, no devices that never end, and no formats that
/// name other files.
fn is_table(path: &Path) -> bool {
    let end = path.extension().and_then(|e| e.to_str());
    let known = end.is_some_and(|e| TABLES.iter().any(|t| t.eq_ignore_ascii_case(e)));
    let small = |m: std::fs::Metadata| m.is_file() && m.len() <= LARGEST_TABLE;
    known && std::fs::metadata(path).is_ok_and(small)
}

/// Built-in configs this program offers.
pub const BUILTIN_CONFIGS: [&str; 2] = [ACES_2_0, ACES_1_3];

impl Ocio {
    pub fn new() -> Ocio {
        Ocio::default()
    }

    fn config(&self, name: &str) -> Result<Arc<ocio::Config>, ColorError> {
        if !BUILTIN_CONFIGS.contains(&name) {
            return Err(ColorError::UnknownConfig(name.to_owned()));
        }
        let mut map = self.configs.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = map.get(name) {
            return Ok(c.clone());
        }
        let c = Arc::new(ocio::Config::create_from_builtin_config(name)?);
        map.insert(name.to_owned(), c.clone());
        Ok(c)
    }

    fn processor(&self, conv: &Conversion) -> Result<Arc<ocio::Processor>, ColorError> {
        if let Some(p) = self
            .processors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(conv)
        {
            return Ok(p.clone());
        }
        let p = match conv {
            Conversion::Spaces { config, from, to } => {
                self.config(config)?.get_processor(from, to)?
            }
            Conversion::Display {
                config,
                from,
                display,
                view,
            } => self.config(config)?.get_processor_for_transform(
                &ocio::Transform::DisplayView(ocio::DisplayViewTransform::new(from, display, view)),
                ocio::TransformDirection::Forward,
            )?,
            Conversion::Lut { path, inverse } => {
                if !is_table(path) {
                    return Err(ColorError::NoTable(path.clone()));
                }
                let t = ocio::FileTransform {
                    src: path.to_string_lossy().into_owned(),
                    direction: if *inverse {
                        ocio::TransformDirection::Inverse
                    } else {
                        ocio::TransformDirection::Forward
                    },
                    interpolation: ocio::Interpolation::Linear,
                    ..Default::default()
                };
                ocio::Config::create_raw().get_processor_for_transform(
                    &ocio::Transform::File(t),
                    ocio::TransformDirection::Forward,
                )?
            }
        };
        let p = Arc::new(p);
        self.processors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(conv.clone(), p.clone());
        Ok(p)
    }
}

impl ColorEngine for Ocio {
    fn apply(&self, conv: &Conversion, rgba: &mut [f32]) -> Result<(), ColorError> {
        self.processor(conv)?
            .default_cpu_processor()
            .apply_rgba_slice(rgba);
        Ok(())
    }

    fn shader(
        &self,
        conv: &Conversion,
        function: &str,
        group: u32,
        binding_start: u32,
    ) -> Result<Shader, ColorError> {
        use ocio::gpu::GpuShaderCreator;
        let gpu = self.processor(conv)?.default_gpu_processor()?;
        let mut desc = ocio::gpu::GpuShaderDesc::new();
        desc.set_language(ocio::GpuLanguage::Wgsl);
        desc.set_function_name(function);
        desc.set_resource_prefix(&format!("{function}_"));
        desc.set_descriptor_set_index(group, binding_start)?;
        gpu.extract_gpu_shader_info(&mut desc)?;
        let bindings = desc
            .wgsl_bindings()
            .ok_or_else(|| ColorError::Ocio("no WGSL bindings".into()))?
            .clone();
        let mut values: HashMap<String, Vec<f32>> = HashMap::new();
        for i in 0..desc.num_textures() {
            let t = desc.texture(i)?;
            values.insert(t.texture_name.clone(), t.values.clone());
        }
        for i in 0..desc.num_3d_textures() {
            let t = desc.texture_3d(i)?;
            values.insert(t.texture_name.clone(), t.values.clone());
        }
        let mut textures = Vec::new();
        for b in &bindings.textures {
            let v = values
                .get(&b.texture_name)
                .ok_or_else(|| ColorError::Ocio(format!("no values for {}", b.texture_name)))?;
            textures.push(LutTexture {
                binding: b.binding,
                dimensions: b.dimensions,
                width: b.width,
                height: b.height,
                depth: b.depth,
                format: match b.format {
                    ocio::gpu::wgsl::WgslTextureFormat::R32Float => LutFormat::R32Float,
                    ocio::gpu::wgsl::WgslTextureFormat::Rgba32Float => LutFormat::Rgba32Float,
                },
                data: b.texel_data(v)?,
                bytes_per_row: b.bytes_per_row(),
            });
        }
        let uniforms = if bindings.uniform_binding.is_some() {
            bindings.uniform_buffer(&desc)?
        } else {
            Vec::new()
        };
        Ok(Shader {
            wgsl: desc.shader_text().to_owned(),
            function: function.to_owned(),
            group: bindings.group,
            uniform_binding: bindings.uniform_binding,
            uniforms,
            textures,
        })
    }

    fn spaces(&self, config: &str) -> Result<Vec<String>, ColorError> {
        let c = self.config(config)?;
        Ok((0..c.num_color_spaces())
            .map(|i| c.color_space_name_by_index(i).to_owned())
            .collect())
    }

    fn default_display_view(&self, config: &str) -> Result<(String, String), ColorError> {
        let c = self.config(config)?;
        let d = c.default_display();
        let v = c.default_view(&d);
        Ok((d, v))
    }
}

/// sRGB transfer, encoded to linear (IEC 61966-2-1), for unmanaged projects that blend in
/// linear light. Values outside 0..1 are extended by symmetry.
pub fn srgb_to_linear(v: f64) -> f64 {
    let a = v.abs();
    let l = if a <= 0.04045 {
        a / 12.92
    } else {
        ((a + 0.055) / 1.055).powf(2.4)
    };
    l.copysign(v)
}

/// Inverse of [`srgb_to_linear`].
pub fn linear_to_srgb(v: f64) -> f64 {
    let a = v.abs();
    let e = if a <= 0.003_130_8 {
        a * 12.92
    } else {
        1.055 * a.powf(1.0 / 2.4) - 0.055
    };
    e.copysign(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_round_trip() {
        for i in 0..=1000 {
            let v = i as f64 / 500.0 - 0.5;
            assert!((linear_to_srgb(srgb_to_linear(v)) - v).abs() < 1e-12, "{v}");
        }
        assert!((srgb_to_linear(0.5) - 0.214_041_14).abs() < 1e-8);
    }

    #[test]
    fn builtin_configs_load_and_know_acescg() {
        let o = Ocio::new();
        for c in BUILTIN_CONFIGS {
            let spaces = o.spaces(c).unwrap();
            assert!(spaces.iter().any(|s| s == "ACEScg"), "{c}: {spaces:?}");
            let (d, v) = o.default_display_view(c).unwrap();
            assert!(!d.is_empty() && !v.is_empty());
        }
        assert!(matches!(
            o.spaces("nope"),
            Err(ColorError::UnknownConfig(_))
        ));
    }

    #[test]
    fn acescg_to_cct_and_back() {
        let o = Ocio::new();
        let there = Conversion::Spaces {
            config: ACES_2_0.into(),
            from: "ACEScg".into(),
            to: "ACEScct".into(),
        };
        let back = Conversion::Spaces {
            config: ACES_2_0.into(),
            from: "ACEScct".into(),
            to: "ACEScg".into(),
        };
        let start = [0.18f32, 0.5, 2.0, 1.0, 0.0, 0.01, 1.0, 0.5];
        let mut px = start;
        o.apply(&there, &mut px).unwrap();
        assert!((px[0] - 0.413_588).abs() < 1e-4, "{px:?}");
        assert_eq!(px[3], 1.0);
        o.apply(&back, &mut px).unwrap();
        // The log curve round trip in f32 keeps about 16 bits.
        for (a, b) in px.iter().zip(start) {
            assert!((a - b).abs() < 2e-5 * b.abs().max(1.0), "{px:?}");
        }
    }

    #[test]
    fn shaders_are_generated_for_aces_1_3_and_2_0() {
        let o = Ocio::new();
        for c in BUILTIN_CONFIGS {
            let (display, view) = o.default_display_view(c).unwrap();
            let conv = Conversion::Display {
                config: c.into(),
                from: "ACEScg".into(),
                display,
                view,
            };
            let s = o.shader(&conv, "to_display", 1, 1).unwrap();
            assert!(s.wgsl.contains("fn to_display("), "{}", s.wgsl);
            assert_eq!(s.group, 1);
        }
    }
}
