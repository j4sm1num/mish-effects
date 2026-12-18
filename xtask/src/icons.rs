// SPDX-License-Identifier: GPL-3.0-only
//! `cargo xtask icons`: render the brand SVGs into icons for every system (assets/brand/BRAND.md).
//!
//! Each system gets icons drawn to its own grid, so the app sits right next to other apps:
//! - macOS (`icon.icns`, `png/macos-*.png`): squircle body of 824 in a 1024 canvas, with a
//!   shadow. A full-bleed icon would look larger than every other app in the Dock.
//! - Windows (`icon.ico`): rounded tile, sizes for 100-250 % display scaling.
//! - Linux (`linux/hicolor`): freedesktop icon theme layout, with a symbolic icon for GNOME.
//!
//! Sizes up to 48 use a simplified drawing: below 64 px the tangent handles of the full mark
//! are thinner than a pixel and turn into noise.

use crate::Result;
use std::fs;
use std::path::Path;

const PNG_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256, 512, 1024];
/// 20, 40 and 96 are what the Windows taskbar and Explorer ask for at 125-250 % scaling.
const ICO_SIZES: &[u32] = &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
const ICNS_SIZES: &[u32] = &[16, 32, 64, 128, 256, 512, 1024];
const MACOS_PNG_SIZES: &[u32] = &[256, 512];
const LINUX_SIZES: &[u32] = &[16, 22, 24, 32, 48, 64, 128, 256, 512];
/// Icon name in the Linux icon theme and in the `.desktop` file.
pub const LINUX_ICON_NAME: &str = "mish-effects";

struct Pair {
    big: resvg::usvg::Tree,
    small: resvg::usvg::Tree,
}

impl Pair {
    fn load(brand: &Path, big: &str, small: &str) -> Result<Pair> {
        Ok(Pair {
            big: load(&brand.join(big))?,
            small: load(&brand.join(small))?,
        })
    }

    fn render(&self, size: u32) -> Result<Vec<u8>> {
        render(if size <= 48 { &self.small } else { &self.big }, size, size)
    }
}

fn io(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn generate(root: &Path) -> Result {
    let brand = root.join("assets/brand");
    let generic = Pair::load(&brand, "icon.svg", "icon-small.svg")?;
    let macos = Pair::load(&brand, "icon-macos.svg", "icon-macos-small.svg")?;
    let linux = Pair::load(&brand, "icon-linux.svg", "icon-linux-small.svg")?;

    let png_dir = brand.join("png");
    fs::create_dir_all(&png_dir).map_err(io)?;
    for &s in PNG_SIZES {
        save_png(
            &png_dir.join(format!("icon-{s}.png")),
            &generic.render(s)?,
            s,
            s,
        )?;
    }
    for &s in MACOS_PNG_SIZES {
        save_png(
            &png_dir.join(format!("macos-{s}.png")),
            &macos.render(s)?,
            s,
            s,
        )?;
    }

    let mut ico = ico::IconDir::new(ico::ResourceType::Icon);
    for &s in ICO_SIZES {
        let img = ico::IconImage::from_rgba_data(s, s, generic.render(s)?);
        ico.add_entry(ico::IconDirEntry::encode(&img).map_err(io)?);
    }
    ico.write(fs::File::create(brand.join("icon.ico")).map_err(io)?)
        .map_err(io)?;

    let mut icns = icns::IconFamily::new();
    for &s in ICNS_SIZES {
        let img =
            icns::Image::from_data(icns::PixelFormat::RGBA, s, s, macos.render(s)?).map_err(io)?;
        icns.add_icon(&img)
            .map_err(|e| format!("icns {s}px: {e}"))?;
    }
    icns.write(fs::File::create(brand.join("icon.icns")).map_err(io)?)
        .map_err(io)?;

    let hicolor = brand.join("linux/hicolor");
    for &s in LINUX_SIZES {
        let dir = hicolor.join(format!("{s}x{s}/apps"));
        fs::create_dir_all(&dir).map_err(io)?;
        save_png(
            &dir.join(format!("{LINUX_ICON_NAME}.png")),
            &linux.render(s)?,
            s,
            s,
        )?;
    }
    for (src, sub, name) in [
        (
            "icon-linux.svg",
            "scalable/apps",
            format!("{LINUX_ICON_NAME}.svg"),
        ),
        (
            "icon-symbolic.svg",
            "symbolic/apps",
            format!("{LINUX_ICON_NAME}-symbolic.svg"),
        ),
    ] {
        let dir = hicolor.join(sub);
        fs::create_dir_all(&dir).map_err(io)?;
        fs::copy(brand.join(src), dir.join(name)).map_err(io)?;
    }

    let social = brand.join("social-preview.svg");
    if social.exists() {
        let tree = load(&social)?;
        save_png(
            &brand.join("social-preview.png"),
            &render(&tree, 1280, 640)?,
            1280,
            640,
        )?;
    }

    println!(
        "icons: {} PNGs, icon.ico ({} sizes), icon.icns ({} sizes, macOS grid), linux/hicolor ({} sizes + svg + symbolic) -> {}",
        PNG_SIZES.len() + MACOS_PNG_SIZES.len(),
        ICO_SIZES.len(),
        ICNS_SIZES.len(),
        LINUX_SIZES.len(),
        brand.display()
    );
    Ok(())
}

fn load(path: &Path) -> Result<resvg::usvg::Tree> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    resvg::usvg::Tree::from_data(
        &data,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .map_err(|e| format!("{}: {e}", path.display()))
}

/// Render to straight (non-premultiplied) RGBA8.
pub fn render(tree: &resvg::usvg::Tree, w: u32, h: u32) -> Result<Vec<u8>> {
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or("bad pixmap size")?;
    let size = tree.size();
    let t =
        resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
    resvg::render(tree, t, &mut pixmap.as_mut());
    Ok(pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect())
}

fn save_png(path: &Path, rgba: &[u8], w: u32, h: u32) -> Result {
    image::save_buffer(path, rgba, w, h, image::ColorType::Rgba8)
        .map_err(|e| format!("{}: {e}", path.display()))
}
