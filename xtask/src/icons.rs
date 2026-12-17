// SPDX-License-Identifier: GPL-3.0-only
//! `cargo xtask icons`: render the brand SVGs into PNG, .ico and .icns (assets/brand/BRAND.md).
//!
//! Sizes 16 to 32 come from `icon-small.svg`, a simplified drawing that stays readable
//! at that size; everything else comes from `icon.svg`.

use crate::Result;
use std::fs;
use std::path::Path;

const PNG_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256, 512, 1024];
const ICO_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];
const ICNS_SIZES: &[u32] = &[16, 32, 64, 128, 256, 512, 1024];

pub fn generate(root: &Path) -> Result {
    let brand = root.join("assets/brand");
    let big = load(&brand.join("icon.svg"))?;
    let small = load(&brand.join("icon-small.svg"))?;
    let pick = |size: u32| if size <= 32 { &small } else { &big };

    let png_dir = brand.join("png");
    fs::create_dir_all(&png_dir).map_err(|e| e.to_string())?;
    for &s in PNG_SIZES {
        let rgba = render(pick(s), s, s)?;
        save_png(&png_dir.join(format!("icon-{s}.png")), &rgba, s, s)?;
    }

    let mut ico = ico::IconDir::new(ico::ResourceType::Icon);
    for &s in ICO_SIZES {
        let img = ico::IconImage::from_rgba_data(s, s, render(pick(s), s, s)?);
        ico.add_entry(ico::IconDirEntry::encode(&img).map_err(|e| e.to_string())?);
    }
    let f = fs::File::create(brand.join("icon.ico")).map_err(|e| e.to_string())?;
    ico.write(f).map_err(|e| e.to_string())?;

    let mut icns = icns::IconFamily::new();
    for &s in ICNS_SIZES {
        let img = icns::Image::from_data(icns::PixelFormat::RGBA, s, s, render(pick(s), s, s)?)
            .map_err(|e| e.to_string())?;
        icns.add_icon(&img)
            .map_err(|e| format!("icns {s}px: {e}"))?;
    }
    let f = fs::File::create(brand.join("icon.icns")).map_err(|e| e.to_string())?;
    icns.write(f).map_err(|e| e.to_string())?;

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
        "icons: {} PNGs, icon.ico ({} sizes), icon.icns ({} sizes), social-preview.png -> {}",
        PNG_SIZES.len(),
        ICO_SIZES.len(),
        ICNS_SIZES.len(),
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
