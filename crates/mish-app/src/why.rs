// SPDX-License-Identifier: GPL-3.0-only
//! Why something did not work, in the language of the interface.
//!
//! Errors of the libraries and of the system are written for a log, in English. What a person
//! can do something about has a message of its own here; anything else is shown as it is.

use crate::i18n::{tr, trf};
use mish_audio::player::PlayError;
use mish_media::client::MediaError;
use mish_media::proto::ErrorKind as Helper;
use mish_project::LoadError;
use mish_render::RenderError;
use mish_render::plan::PlanError;
use std::error::Error;
use std::io::{self, ErrorKind};

/// The reason, to be put after a colon.
pub fn why(e: &(dyn Error + 'static)) -> String {
    let mut at = Some(e);
    while let Some(one) = at {
        if let Some(said) = known(one) {
            return said;
        }
        at = one.source();
    }
    e.to_string()
}

fn known(e: &(dyn Error + 'static)) -> Option<String> {
    if let Some(e) = e.downcast_ref::<io::Error>() {
        return of_system(e);
    }
    if let Some(e) = e.downcast_ref::<LoadError>() {
        return of_project(e);
    }
    if let Some(e) = e.downcast_ref::<MediaError>() {
        return of_media(e);
    }
    if let Some(e) = e.downcast_ref::<PlayError>() {
        return match e {
            PlayError::NoDevice => Some(tr("why-no-device").to_owned()),
            PlayError::Rate(rate) => {
                Some(trf("why-device-rate", &[("rate", i64::from(*rate).into())]))
            }
            PlayError::Device(_) => None,
        };
    }
    match e.downcast_ref::<RenderError>() {
        Some(RenderError::Plan(e)) => of_plan(e),
        Some(RenderError::TooLarge { width, height, .. }) => Some(trf(
            "why-picture-too-large",
            &[
                ("w", i64::from(*width).into()),
                ("h", i64::from(*height).into()),
            ],
        )),
        Some(_) => None,
        None => of_plan(e.downcast_ref()?),
    }
}

fn of_system(e: &io::Error) -> Option<String> {
    let key = match e.kind() {
        ErrorKind::NotFound => "why-not-found",
        ErrorKind::PermissionDenied => "why-denied",
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "why-disk-full",
        ErrorKind::ReadOnlyFilesystem => "why-read-only",
        // One of ours may be inside.
        _ => return e.get_ref().and_then(|own| known(own)),
    };
    Some(tr(key).to_owned())
}

fn of_project(e: &LoadError) -> Option<String> {
    let damaged = |detail: String| Some(trf("why-damaged", &[("detail", detail.into())]));
    match e {
        LoadError::Io(e) => of_system(e),
        LoadError::TooLarge(_) => Some(tr("why-too-large").to_owned()),
        LoadError::NewerSchema { .. } => Some(tr("why-newer").to_owned()),
        LoadError::Parse(e) => damaged(e.to_string()),
        LoadError::Invalid(e) => damaged(e.to_string()),
    }
}

fn of_media(e: &MediaError) -> Option<String> {
    let key = match e {
        MediaError::HelperMissing(_) => "why-helper-missing",
        MediaError::OtherVersion { .. } => "why-helper-other",
        MediaError::HelperDied(_) => "why-helper-stopped",
        MediaError::Broken { .. } => "why-file-crashes",
        MediaError::TimedOut { secs } => {
            let secs = i64::try_from(*secs).unwrap_or(i64::MAX);
            return Some(trf("why-too-slow", &[("secs", secs.into())]));
        }
        MediaError::Helper { kind, .. } => match kind {
            Helper::NotFound => "why-not-found",
            Helper::Unsupported => "why-unsupported",
            _ => return None,
        },
        MediaError::Spawn(_)
        | MediaError::NoStart(_)
        | MediaError::Protocol(_)
        | MediaError::BadHandle => return None,
    };
    Some(tr(key).to_owned())
}

fn of_plan(e: &PlanError) -> Option<String> {
    let key = match e {
        PlanError::TooDeep => "why-too-deep",
        PlanError::TooManyLayers => "why-too-many-layers",
        PlanError::NoComp(_) | PlanError::BadDownsample => return None,
    };
    Some(tr(key).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_system_says_is_said_in_our_words() {
        for (kind, key) in [
            (ErrorKind::NotFound, "why-not-found"),
            (ErrorKind::PermissionDenied, "why-denied"),
            (ErrorKind::StorageFull, "why-disk-full"),
            (ErrorKind::QuotaExceeded, "why-disk-full"),
            (ErrorKind::ReadOnlyFilesystem, "why-read-only"),
        ] {
            assert_eq!(why(&io::Error::from(kind)), tr(key));
            // The same through the errors it is wrapped in.
            let load = LoadError::Io(kind.into());
            assert_eq!(why(&load), tr(key));
            assert_eq!(why(&mish_project::SaveError::Io(kind.into())), tr(key));
            assert_eq!(why(&io::Error::other(load)), tr(key));
        }
        let gone = std::fs::read("no/such/folder/a.mish").expect_err("not there");
        assert_eq!(why(&gone), tr("why-not-found"));
    }

    #[test]
    fn what_nobody_has_words_for_is_shown_as_it_is() {
        assert_eq!(why(&io::Error::other("a strange thing")), "a strange thing");
        let device = PlayError::Device("busy".into());
        assert_eq!(why(&device), device.to_string());
    }

    #[test]
    fn projects_media_and_pictures_have_reasons_of_their_own() {
        let newer = LoadError::NewerSchema { found: 99 };
        assert_eq!(why(&newer), tr("why-newer"));
        let damaged = mish_project::from_bytes(b"{", std::path::Path::new("."));
        let LoadError::Parse(e) = damaged.expect_err("half a project") else {
            panic!("it does not parse");
        };
        let detail = [("detail", e.to_string().into())];
        assert_eq!(why(&LoadError::Parse(e)), trf("why-damaged", &detail));

        let refused = |kind| MediaError::Helper {
            kind,
            message: "in English".into(),
        };
        assert_eq!(why(&refused(Helper::Unsupported)), tr("why-unsupported"));
        assert_eq!(why(&refused(Helper::Other)), "in English");
        assert_eq!(why(&PlayError::NoDevice), tr("why-no-device"));

        let deep = RenderError::Plan(PlanError::TooDeep);
        assert_eq!(why(&deep), tr("why-too-deep"));
        assert_eq!(why(&PlanError::TooManyLayers), tr("why-too-many-layers"));
    }
}
