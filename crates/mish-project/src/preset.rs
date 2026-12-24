// SPDX-License-Identifier: GPL-3.0-only
//! Presets: effects with their values and keyframes, kept to be used again in any project.
//!
//! Each is a file of its own in a folder, so that it can be copied to another computer or
//! given to someone. Files come from anywhere and are checked like projects.

use crate::{LoadError, MAX_FILE_BYTES, SaveError, journal, write_atomic};
use mish_core::Time;
use mish_core::effect::{Effect, MAX_EFFECTS, is_kind};
use mish_core::property::{PropGroup, PropNode};
use mish_core::validate;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

/// The version of the format.
const VERSION: u32 = 1;
const EXTENSION: &str = "mishpreset";

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    /// In the order they are applied, with their parameters. The first keyframe of all is
    /// at zero.
    pub effects: Vec<(Effect, PropGroup)>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    preset: u32,
    name: String,
    effects: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    effect: Effect,
    props: PropGroup,
}

fn invalid(what: &str) -> LoadError {
    LoadError::Invalid(mish_core::CmdError::Invalid(what.into()))
}

impl Preset {
    /// A preset of these effects, with their keyframes counted from the first one.
    pub fn new(name: impl Into<String>, mut effects: Vec<(Effect, PropGroup)>) -> Preset {
        let all = effects.iter().flat_map(|(_, own)| own.walk());
        let first = all.flat_map(|(_, p)| p.keys.front()).map(|k| k.time).min();
        if let Some(first) = first {
            shift(&mut effects, |t| Time(t.0.saturating_sub(first.0)));
        }
        Preset {
            name: name.into(),
            effects,
        }
    }

    /// The effects with the first keyframe at `start`.
    pub fn at(&self, start: Time) -> Vec<(Effect, PropGroup)> {
        let mut out = self.effects.clone();
        shift(&mut out, |t| Time(t.0.saturating_add(start.0)));
        out
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, SaveError> {
        let effects = self.effects.iter().map(|(effect, props)| Entry {
            effect: effect.clone(),
            props: props.clone(),
        });
        let file = File {
            preset: VERSION,
            name: self.name.clone(),
            effects: effects.collect(),
        };
        let mut out = serde_json::to_vec_pretty(&file)?;
        out.push(b'\n');
        Ok(out)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Preset, LoadError> {
        #[derive(Deserialize)]
        struct Header {
            preset: u32,
        }
        let header: Header = serde_json::from_slice(bytes)?;
        if header.preset != VERSION {
            return Err(LoadError::NewerSchema {
                found: header.preset,
            });
        }
        let file: File = serde_json::from_slice(bytes)?;
        validate::name(&file.name)?;
        if file.name.trim().is_empty() || file.effects.is_empty() {
            return Err(invalid("a preset without a name or without effects"));
        }
        if file.effects.len() > MAX_EFFECTS {
            return Err(invalid("too many effects in a preset"));
        }
        for Entry { effect, props } in &file.effects {
            validate::name(&effect.name)?;
            if !is_kind(&effect.kind) {
                return Err(invalid("an effect has no proper kind"));
            }
            for (name, node) in &props.0 {
                let PropNode::Prop(p) = node else {
                    return Err(invalid("a group among the parameters of an effect"));
                };
                if !is_kind(name) {
                    return Err(invalid("a parameter has no proper name"));
                }
                validate::property(p)?;
            }
        }
        let effects = file.effects.into_iter().map(|e| (e.effect, e.props));
        Ok(Preset {
            name: file.name,
            effects: effects.collect(),
        })
    }
}

fn shift(effects: &mut [(Effect, PropGroup)], to: impl Fn(Time) -> Time) {
    for (_, own) in effects {
        let animated: Vec<_> = own.walk().into_iter().map(|(path, _)| path).collect();
        for path in animated {
            if let Some(p) = own.get_mut(&path) {
                for k in &mut p.keys {
                    k.time = to(k.time);
                }
            }
        }
    }
}

/// The folder that the presets are in.
#[derive(Clone, Debug)]
pub struct Presets {
    dir: PathBuf,
}

impl Presets {
    pub fn new(dir: PathBuf) -> Presets {
        Presets { dir }
    }

    /// The file of a preset: the same name gives the same one. The hash is for names that
    /// differ only in what a file name cannot have.
    fn file(&self, name: &str) -> PathBuf {
        let safe = |c: char| if c.is_alphanumeric() { c } else { '_' };
        let stem: String = name.chars().map(safe).take(40).collect();
        let hash = journal::hash(name.as_bytes());
        self.dir.join(format!("{stem}-{hash}.{EXTENSION}"))
    }

    /// All presets by name, and how many files could not be read.
    pub fn read(&self) -> (Vec<Preset>, usize) {
        let files = std::fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let files = files.map(|e| e.path());
        let ours = |p: &PathBuf| p.extension().is_some_and(|x| x == EXTENSION);
        let (mut all, mut broken) = (Vec::new(), 0);
        for path in files.filter(ours) {
            match read(&path) {
                Ok(p) => all.push(p),
                Err(_) => broken += 1,
            }
        }
        all.sort_by_cached_key(|p: &Preset| (p.name.to_lowercase(), p.name.clone()));
        // The same preset in two files, one copied from elsewhere.
        all.dedup_by(|a, b| a.name == b.name);
        (all, broken)
    }

    /// Keep a preset; one that has the same name is replaced.
    pub fn save(&self, preset: &Preset) -> Result<(), SaveError> {
        std::fs::create_dir_all(&self.dir)?;
        write_atomic(&self.file(&preset.name), &preset.to_bytes()?)?;
        self.others(&preset.name, &self.file(&preset.name))?;
        Ok(())
    }

    /// Delete the preset with this name.
    pub fn remove(&self, name: &str) -> io::Result<()> {
        self.others(name, Path::new(""))
    }

    /// Delete the files with a preset of this name, except one. A file from elsewhere may be
    /// called anything.
    fn others(&self, name: &str, keep: &Path) -> io::Result<()> {
        for e in std::fs::read_dir(&self.dir)? {
            let path = e?.path();
            let ours = path.extension().is_some_and(|x| x == EXTENSION) && path != keep;
            if ours && read(&path).is_ok_and(|p| p.name == name) {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

fn read(path: &Path) -> Result<Preset, LoadError> {
    let len = std::fs::metadata(path)?.len();
    if len > MAX_FILE_BYTES {
        return Err(LoadError::TooLarge(len));
    }
    Preset::from_bytes(&std::fs::read(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Id;
    use mish_core::property::{Keyframe, Property};
    use mish_core::value::Value;

    fn preset(name: &str) -> Preset {
        let mut amount = Property::new(Value::Scalar(0.0));
        for (t, v) in [(500, 0.0), (900, 100.0)] {
            amount.set_key(Keyframe::linear(Time(t), Value::Scalar(v), 1));
        }
        let mut own = PropGroup::default();
        own.insert(&["amount".into()], amount);
        let still = PropGroup::default();
        let all = vec![
            (Effect::new(Id(7), "tint"), own),
            (Effect::new(Id(8), "org.example.glow"), still),
        ];
        Preset::new(name, all)
    }

    fn times(effects: &[(Effect, PropGroup)]) -> Vec<i64> {
        let all = effects.iter().flat_map(|(_, own)| own.walk());
        all.flat_map(|(_, p)| p.keys.iter().map(|k| k.time.0))
            .collect()
    }

    #[test]
    fn keyframes_begin_where_the_preset_is_put() {
        let p = preset("Fade");
        assert_eq!(times(&p.effects), [0, 400]);
        assert_eq!(times(&p.at(Time(1000))), [1000, 1400]);
        let same = Preset::from_bytes(&p.to_bytes().expect("bytes")).expect("reads");
        assert_eq!(same, p);
    }

    #[test]
    fn presets_are_kept_replaced_and_deleted() {
        let dir = std::env::temp_dir().join(format!("mish-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let all = Presets::new(dir.clone());
        assert_eq!(all.read(), (Vec::new(), 0));
        // Names that no file could have.
        for name in ["Тёплый / мягкий?", "Тёплый * мягкий?", "con", "a"] {
            all.save(&preset(name)).expect("saves");
        }
        let names = || -> Vec<String> { all.read().0.into_iter().map(|p| p.name).collect() };
        assert_eq!(
            names(),
            ["a", "con", "Тёплый * мягкий?", "Тёплый / мягкий?"]
        );
        // One with the same name from elsewhere is replaced too.
        let mut other = preset("a");
        other.effects.pop();
        let bytes = other.to_bytes().expect("bytes");
        std::fs::write(dir.join("from a friend.mishpreset"), bytes).expect("write");
        std::fs::write(dir.join("broken.mishpreset"), b"{\"preset\":1").expect("write");
        std::fs::write(dir.join("notes.txt"), b"not ours").expect("write");
        all.save(&preset("a")).expect("saves");
        let (now, broken) = all.read();
        assert_eq!((now.len(), broken), (4, 1));
        assert_eq!(now[0], preset("a"));
        all.remove("a").expect("removes");
        assert_eq!(names().len(), 3);
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    #[test]
    fn what_no_program_wrote_is_refused() {
        let good = String::from_utf8(preset("x").to_bytes().expect("bytes")).expect("text");
        for (from, to) in [
            ("\"preset\": 1", "\"preset\": 2"),
            ("\"name\": \"x\"", "\"name\": \"  \""),
            ("\"tint\"", "\"Tint/../x\""),
            ("\"amount\"", "\"A b\""),
            ("\"enabled\": true", "\"enabled\": 1"),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_ne!(bad, good, "{from}");
            assert!(Preset::from_bytes(bad.as_bytes()).is_err(), "{to}");
        }
        assert!(Preset::from_bytes(good.as_bytes()).is_ok());
        let none = br#"{"preset":1,"name":"x","effects":[]}"#;
        assert!(Preset::from_bytes(none).is_err());
    }
}
