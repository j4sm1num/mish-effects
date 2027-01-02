// SPDX-License-Identifier: GPL-3.0-only
//! How an export went, as data: the window says it in its own language. As text it is what the
//! command line prints, in English.

use mish_audio::mix::BadRate;
use mish_core::Project;
use mish_expr::Problem;
use mish_media::client::MediaError;
use mish_render::RenderError;
use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// What was written, and what did not go as it should without stopping the export.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub wrote: Wrote,
    pub warnings: Vec<Warning>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Wrote {
    /// A picture for each frame.
    Frames(i64),
    /// With the encoders that were used, by their names in FFmpeg.
    Movie {
        frames: i64,
        video: String,
        audio: Option<String>,
    },
    Sound {
        seconds: f64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Warning {
    /// The layers with this footage came out empty, as was asked for.
    Without(Vec<Unread>),
    /// The proxies of these items are in the files: their own files are not there.
    Proxies(Vec<String>),
    /// The keyframes counted in the place of an expression.
    Expression(Broken),
}

/// Footage that cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// The item in the project.
    pub name: String,
    /// In English, for a log.
    pub why: String,
}

/// An expression that does not work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    /// The names of the composition and the layer it is in.
    pub comp: String,
    pub layer: String,
    pub problem: Problem,
    /// All of it in a line, in English, for a log.
    pub line: String,
}

impl Broken {
    pub(crate) fn of(problem: Problem, project: &Project) -> Broken {
        let item = project.items.get(&problem.comp);
        let layer = project
            .comp(problem.comp)
            .and_then(|c| c.layers.get(&problem.layer));
        Broken {
            comp: item.map_or_else(String::new, |i| i.name.to_string()),
            layer: layer.map_or_else(String::new, |l| l.name.to_string()),
            line: problem.told(project),
            problem,
        }
    }
}

/// Why nothing, or not all of it, was written.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// By the one who hears about its progress.
    #[error("stopped")]
    Stopped,
    #[error("no such composition")]
    NoComp,
    #[error(transparent)]
    Unfit(#[from] Unfit),
    /// Before anything was drawn, or at a frame at which a file broke off.
    #[error("{}", missing(files, *frame))]
    Missing {
        files: Vec<Unread>,
        frame: Option<i64>,
    },
    // These say what is inside, and are not `transparent`: who looks for the reason finds it as
    // the source.
    #[error("{0}")]
    Media(#[from] MediaError),
    /// An encoder of the graphics card broke down in the middle. The render goes on without it, so
    /// this is only told if that is not possible.
    #[error("{0}")]
    Card(#[source] MediaError),
    #[error("{0}")]
    Render(#[from] RenderError),
    #[error("{0}")]
    Sound(#[from] BadRate),
    #[error("{0}")]
    System(#[from] io::Error),
    #[error("{}: {error}", path.display())]
    File {
        path: PathBuf,
        #[source]
        error: Box<dyn Error + Send + Sync>,
    },
    /// All of it was written, but it could not be given its name.
    #[error("{}: {error}; what was rendered is in {}", out.display(), kept.display())]
    Unnamed {
        out: PathBuf,
        kept: PathBuf,
        #[source]
        error: io::Error,
    },
}

/// Why a composition of these sides cannot be written as it is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unfit {
    #[error("this format needs even sides; the composition is {0} × {1}")]
    OddSides(u32, u32),
    /// The least width and height.
    #[error("this format begins at {0} × {1}")]
    TooSmall(u32, u32),
    /// The longest side.
    #[error("a side of this format has {0} pixels at most")]
    TooLarge(u32),
    /// What was to be rendered is not in the composition any more.
    #[error("the composition ends before these frames")]
    NoFrames,
}

/// A picture that could not be written. What the system says about a file is taken out of the
/// error around it, which does not name it as its source.
pub(crate) fn picture(path: PathBuf, e: image::ImageError) -> ExportError {
    let error = match e {
        image::ImageError::IoError(e) => e.into(),
        e => e.into(),
    };
    ExportError::File { path, error }
}

/// The same for one with layers.
pub(crate) fn layered(path: PathBuf, e: exr::error::Error) -> ExportError {
    let error = match e {
        exr::error::Error::Io(e) => e.into(),
        e => e.into(),
    };
    ExportError::File { path, error }
}

fn list(files: &[Unread]) -> String {
    let lines = files.iter().map(|f| format!("{}: {}", f.name, f.why));
    lines.collect::<Vec<_>>().join("\n  ")
}

fn missing(files: &[Unread], frame: Option<i64>) -> String {
    let when = frame.map_or_else(
        || " (use --allow-missing to render without it)".to_owned(),
        |f| format!(" at frame {f}"),
    );
    format!("footage cannot be read{when}:\n  {}", list(files))
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.wrote)?;
        for (n, w) in self.warnings.iter().enumerate() {
            f.write_str(if n == 0 { "; warning: " } else { "; " })?;
            write!(f, "{w}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Wrote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Wrote::Frames(n) => write!(f, "{n} frames"),
            Wrote::Movie {
                frames,
                video,
                audio,
            } => {
                write!(f, "{frames} frames with {video}")?;
                audio.iter().try_for_each(|a| write!(f, " + {a}"))
            }
            Wrote::Sound { seconds } => write!(f, "{seconds} s of audio"),
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::Without(files) => {
                let files = list(files);
                write!(
                    f,
                    "rendering without footage that cannot be read:\n  {files}"
                )
            }
            Warning::Proxies(names) => {
                let names = names.join(", ");
                write!(
                    f,
                    "rendered from proxies, as the files are missing: {names}"
                )
            }
            Warning::Expression(b) => f.write_str(&b.line),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Id;

    fn unread(all: &[[&str; 2]]) -> Vec<Unread> {
        let one = |[name, why]: &[&str; 2]| Unread {
            name: (*name).into(),
            why: (*why).into(),
        };
        all.iter().map(one).collect()
    }

    fn broken(line: &str) -> Warning {
        Warning::Expression(Broken {
            comp: "Main".into(),
            layer: "Title".into(),
            problem: Problem {
                comp: Id(1),
                layer: Id(2),
                path: vec!["opacity".into()],
                message: "x is not defined".into(),
                place: None,
            },
            line: line.into(),
        })
    }

    /// Scripts may read what the command line prints.
    #[test]
    fn what_was_written_is_told_in_the_words_of_the_command_line() {
        let told = |wrote: Wrote, warnings: Vec<Warning>| Report { wrote, warnings }.to_string();
        let movie = |audio: Option<&str>| Wrote::Movie {
            frames: 25,
            video: "h264_videotoolbox".into(),
            audio: audio.map(str::to_owned),
        };
        assert_eq!(told(Wrote::Frames(1), vec![]), "1 frames");
        assert_eq!(
            told(movie(Some("aac")), vec![]),
            "25 frames with h264_videotoolbox + aac"
        );
        assert_eq!(
            told(movie(None), vec![]),
            "25 frames with h264_videotoolbox"
        );
        assert_eq!(told(Wrote::Sound { seconds: 2.0 }, vec![]), "2 s of audio");
        let files = unread(&[["a.mov", "gone"], ["b.png", "broken"]]);
        let sound = Wrote::Sound { seconds: 1.5 };
        assert_eq!(
            told(
                sound,
                vec![Warning::Without(files), broken("one"), broken("two")]
            ),
            "1.5 s of audio; warning: rendering without footage that cannot be read:\n  \
             a.mov: gone\n  b.png: broken; one; two"
        );
    }

    #[test]
    fn why_nothing_was_written_is_told_in_the_words_of_the_command_line() {
        let files = || unread(&[["a.mov", "gone"], ["b.png", "broken"]]);
        let gone = || io::Error::other("no disk");
        for (e, want) in [
            (ExportError::Stopped, "stopped"),
            (ExportError::NoComp, "no such composition"),
            (
                Unfit::OddSides(321, 240).into(),
                "this format needs even sides; the composition is 321 × 240",
            ),
            (
                ExportError::Missing {
                    files: files(),
                    frame: None,
                },
                "footage cannot be read (use --allow-missing to render without it):\n  \
                 a.mov: gone\n  b.png: broken",
            ),
            (
                ExportError::Missing {
                    files: files(),
                    frame: Some(7),
                },
                "footage cannot be read at frame 7:\n  a.mov: gone\n  b.png: broken",
            ),
            (MediaError::BadHandle.into(), "unknown media handle"),
            (
                RenderError::Cancelled.into(),
                "the render was cancelled by a newer request",
            ),
            (
                BadRate(7).into(),
                "7 Hz does not divide a second of flicks evenly",
            ),
            (gone().into(), "no disk"),
            (
                picture("f_00001.png".into(), image::ImageError::IoError(gone())),
                "f_00001.png: no disk",
            ),
            (
                ExportError::Unnamed {
                    out: "film.mp4".into(),
                    kept: "film.part-1.mp4".into(),
                    error: gone(),
                },
                "film.mp4: no disk; what was rendered is in film.part-1.mp4",
            ),
        ] {
            assert_eq!(e.to_string(), want);
        }
    }

    /// Whoever has words of their own for what the system says finds it.
    #[test]
    fn the_reason_of_the_system_is_a_source() {
        let full = || io::Error::from(io::ErrorKind::StorageFull);
        let all = [
            ExportError::from(full()),
            picture("f.png".into(), image::ImageError::IoError(full())),
            ExportError::Unnamed {
                out: "a".into(),
                kept: "b".into(),
                error: full(),
            },
        ];
        for e in all {
            let inside = e.source().and_then(|s| s.downcast_ref::<io::Error>());
            let kind = inside.map(io::Error::kind);
            assert_eq!(kind, Some(io::ErrorKind::StorageFull), "{e:?}");
        }
    }
}
