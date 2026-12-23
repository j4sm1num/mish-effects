// SPDX-License-Identifier: GPL-3.0-only
//! Sound: mixing compositions, the master clock, meters, waveforms, WAV and playback.
//!
//! The sound card is the master clock (docs/ARCHITECTURE.md): video asks [`Clock`] which
//! composition sample is being heard and shows the matching frame.
#![forbid(unsafe_code)]

pub mod clock;
pub mod footage;
pub mod levels;
pub mod mix;
pub mod player;
pub mod track;
pub mod wav;

pub use clock::Clock;
pub use footage::FootageAudio;
pub use levels::{Meters, Waveform, WaveformBuilder};
pub use mix::{Mixer, NoPcm, Pcm};
pub use player::{Device, Player, Program};
pub use track::{Track, Turn};
pub use wav::{WavFormat, WavWriter};
