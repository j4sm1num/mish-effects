// SPDX-License-Identifier: GPL-3.0-only
//! For those who write effects: with `MISH_SHADERS=crates/mish-effects/src/shaders` in the
//! environment the viewer shows a shader as soon as its file is saved. What is wrong with one
//! goes to the terminal, and the last good one stays.

use mish_render::ShaderFolder;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Shaders {
    folder: Option<ShaderFolder>,
    looked: Option<Instant>,
    /// Goes up with every shader that changed.
    pub edition: u32,
}

impl Shaders {
    pub fn from_env() -> Shaders {
        Shaders {
            folder: std::env::var_os("MISH_SHADERS").map(ShaderFolder::new),
            ..Shaders::default()
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(folder) = &mut self.folder else {
            return;
        };
        ctx.request_repaint_after(EVERY);
        if self.looked.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        self.looked = Some(Instant::now());
        for (effect, result) in folder.look() {
            match result {
                Ok(()) => {
                    self.edition += 1;
                    eprintln!("{effect}: new shader");
                }
                Err(e) => eprintln!("{effect}: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_shader_is_a_new_edition() {
        let dir = std::env::temp_dir().join(format!("mish-app-shaders-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let ctx = egui::Context::default();
        let mut s = Shaders {
            folder: Some(ShaderFolder::new(&dir)),
            ..Shaders::default()
        };
        s.poll(&ctx);
        assert_eq!(s.edition, 0);
        let tint = mish_effects::find("tint").expect("tint").shader;
        for (text, edition) in [
            ("nonsense".to_owned(), 0),
            (format!("{tint}\n// a note\n"), 1),
            (tint.to_owned(), 2),
        ] {
            std::fs::write(dir.join("tint.wgsl"), text).expect("write");
            s.looked = None;
            s.poll(&ctx);
            assert_eq!(s.edition, edition);
        }
        std::fs::remove_dir_all(&dir).expect("remove");
    }
}
