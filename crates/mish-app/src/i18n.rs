// SPDX-License-Identifier: GPL-3.0-only
//! Interface languages.
//!
//! Every string the interface shows lives in `crates/mish-app/i18n/<lang>/<area>.ftl`
//! (Project Fluent syntax, https://projectfluent.org, which handles plural forms and
//! grammatical cases); code only names messages by key. The files are compiled into the
//! binary, so an installed program needs nothing next to it. Switching the language takes
//! effect on the next frame.
//!
//! A new message is written in English and Russian. The other languages show it in English
//! until somebody translates it; `cargo test -p mish-app every_language_is_complete -- --ignored
//! --nocapture` lists what is missing. They were not yet read by people who speak them.
//!
//! Messages without variables are formatted once, when their language is first used, and
//! handed out as `&'static str`, so drawing a panel allocates nothing for its labels.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

mod rtl;

/// The files of one language; a new area is added here.
macro_rules! areas {
    ($lang:literal) => {
        areas!($lang: "app", "actions", "commands", "panels", "timeline", "viewer",
            "project", "queue", "settings", "effects")
    };
    ($lang:literal: $($area:literal),*) => {
        &[$((
            $area,
            include_str!(concat!("../i18n/", $lang, "/", $area, ".ftl")),
        )),*]
    };
}

macro_rules! languages {
    ($($lang:ident $key:literal $tag:literal $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum Lang {
            $($lang,)*
        }

        impl Lang {
            pub const ALL: [Lang; [$($key),*].len()] = [$(Lang::$lang),*];

            /// Its folder in `i18n`, and its name for the `--lang` flag.
            pub fn key(self) -> &'static str {
                match self { $(Lang::$lang => $key,)* }
            }

            /// For the rules of its plurals.
            fn tag(self) -> &'static str {
                match self { $(Lang::$lang => $tag,)* }
            }

            /// The language's own name, the same in every language ("Русский" stays Russian).
            pub fn native_name(self) -> &'static str {
                match self { $(Lang::$lang => $name,)* }
            }

            /// The messages, area by area.
            fn sources(self) -> &'static [(&'static str, &'static str)] {
                match self { $(Lang::$lang => areas!($key),)* }
            }
        }
    };
}

languages! {
    En "en" "en-US" "English",
    Ru "ru" "ru-RU" "Русский",
    Uk "uk" "uk-UA" "Українська",
    Kk "kk" "kk-KZ" "Қазақша",
    De "de" "de-DE" "Deutsch",
    Es "es" "es-ES" "Español",
    Fr "fr" "fr-FR" "Français",
    It "it" "it-IT" "Italiano",
    Pt "pt" "pt-BR" "Português (Brasil)",
    Zh "zh" "zh-CN" "简体中文",
    Ja "ja" "ja-JP" "日本語",
    Ko "ko" "ko-KR" "한국어",
    Hi "hi" "hi-IN" "हिन्दी",
    Ar "ar" "ar" "العربية",
}

impl Lang {
    fn index(self) -> usize {
        self as usize
    }

    pub fn from_key(key: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.key() == key)
    }

    /// The languages that can be chosen: those this computer has letters for.
    pub fn offered() -> &'static [Lang] {
        static OFFERED: OnceLock<Vec<Lang>> = OnceLock::new();
        OFFERED.get_or_init(|| {
            let all = Lang::ALL.into_iter();
            let own = |l: &Lang| {
                crate::theme::has_system_fonts() || crate::theme::fonts_of(*l).is_empty()
            };
            all.filter(|l| own(l) && mish_text::can_write(l.native_name()))
                .collect()
        })
    }

    /// Pick a language for a locale tag such as `ru-RU` or `en_GB.UTF-8`.
    pub fn for_locale(tag: &str) -> Lang {
        let primary = tag
            .split(['-', '_', '.', '@'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        Lang::from_key(&primary).unwrap_or(Lang::En)
    }

    /// The system's interface language, English when it is one we do not have.
    pub fn system() -> Lang {
        static SYSTEM: OnceLock<Lang> = OnceLock::new();
        *SYSTEM.get_or_init(|| {
            sys_locale::get_locale()
                .map(|l| Lang::for_locale(&l))
                .filter(|l| mish_text::can_write(l.native_name()))
                .unwrap_or(Lang::En)
        })
    }
}

struct Catalog {
    bundle: FluentBundle<FluentResource>,
    /// Messages that need no variables, formatted once.
    plain: HashMap<String, &'static str>,
    /// Problems found while loading: duplicate or unparsable entries.
    #[cfg_attr(not(test), allow(dead_code))]
    errors: Vec<String>,
}

impl Catalog {
    fn load(lang: Lang) -> Catalog {
        let mut errors = Vec::new();
        let langid = lang.tag().parse().unwrap_or_default();
        let mut bundle = FluentBundle::new_concurrent(vec![langid]);
        // Unicode isolation marks around variables show up as boxes in the interface font.
        bundle.set_use_isolating(false);
        let mut ids: Vec<String> = Vec::new();
        for (area, source) in lang.sources() {
            let mut tell = |e: &dyn std::fmt::Debug| errors.push(format!("{area}.ftl: {e:?}"));
            let resource = match FluentResource::try_new((*source).to_owned()) {
                Ok(r) => r,
                Err((r, errs)) => {
                    errs.iter().for_each(|e| tell(e));
                    r
                }
            };
            ids.extend(resource.entries().filter_map(|e| match e {
                fluent_syntax::ast::Entry::Message(m) => Some(m.id.name.to_owned()),
                _ => None,
            }));
            // A key that another area has too is an error, not a second meaning.
            if let Err(errs) = bundle.add_resource(resource) {
                errs.iter().for_each(|e| tell(e));
            }
        }
        let mut plain = HashMap::new();
        for id in ids {
            let Some(pattern) = bundle.get_message(&id).and_then(|m| m.value()) else {
                continue;
            };
            let mut errs = Vec::new();
            let text = bundle.format_pattern(pattern, None, &mut errs);
            // A message that refers to a variable reports it missing here: it is formatted
            // on every use instead.
            if errs.is_empty() {
                let text = as_seen(&id, text.into_owned());
                plain.insert(id, &*Box::leak(text.into_boxed_str()));
            }
        }
        for e in &errors {
            eprintln!("warning: {lang:?} translations: {e}");
        }
        Catalog {
            bundle,
            plain,
            errors,
        }
    }

    fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        let pattern = self.bundle.get_message(key)?.value()?;
        let mut errs = Vec::new();
        Some(
            self.bundle
                .format_pattern(pattern, args, &mut errs)
                .into_owned(),
        )
    }
}

/// The number of the current language. Tests run side by side, so there each has its own.
fn current<T>(f: impl FnOnce(&AtomicU8) -> T) -> T {
    #[cfg(not(test))]
    {
        static CURRENT: AtomicU8 = AtomicU8::new(0);
        f(&CURRENT)
    }
    #[cfg(test)]
    {
        thread_local!(static CURRENT: AtomicU8 = const { AtomicU8::new(0) });
        CURRENT.with(f)
    }
}

/// The messages of a language, read when it is first used.
fn catalog(lang: Lang) -> &'static Catalog {
    static ALL: [OnceLock<Catalog>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
    ALL[lang.index()].get_or_init(|| Catalog::load(lang))
}

/// What was turned around for the eye, and how it is read. Messages are put into others, and
/// have to be turned only once, together with what is around them.
static TURNED: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// A message the way egui has to be given it, which matters for one that is read from right
/// to left.
fn as_seen(key: &str, text: String) -> String {
    let most = match key.split('-').next() {
        // Screen readers are given the first as it is read, the second goes after a number.
        Some("a11y" | "unit") => return text,
        // The status bar has a single line.
        Some("status") => usize::MAX,
        _ => rtl::LINE,
    };
    if !rtl::has_any(&text) {
        return text;
    }
    let seen = rtl::visual(&text, most);
    let mut turned = TURNED.lock().unwrap_or_else(PoisonError::into_inner);
    let turned = turned.get_or_insert_default();
    // Every number in a message makes another one, so what is old goes at some point.
    if turned.len() > 4096 {
        turned.clear();
    }
    turned.insert(seen.clone(), text);
    seen
}

/// A message that goes into another one, as it is read.
fn as_read(text: &str) -> Option<String> {
    if !rtl::has_any(text) {
        return None;
    }
    let turned = TURNED.lock().unwrap_or_else(PoisonError::into_inner);
    turned.as_ref()?.get(text).cloned()
}

/// As much of a message that is read from right to left as `fits`, from its beginning, with "…"
/// where it breaks off, which is at the left. egui would cut the right end: the message is
/// given to it turned around, and there it begins. None for other texts, and if all of it fits.
pub fn cut_short(text: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    let read = as_read(text)?;
    if fits(text) {
        return None;
    }
    Some(rtl::cut(&read, fits))
}

/// A message that is read from right to left in lines that `fits` finds short enough, `most` of
/// them at the most. egui would break the lines of the message as it is given to it, turned
/// around: its beginning would come last. None for other texts, which egui breaks well.
pub fn in_lines(text: &str, most: usize, fits: impl Fn(&str) -> bool) -> Option<String> {
    Some(rtl::lines(&as_read(text)?, most, fits))
}

/// The language the interface is shown in.
pub fn lang() -> Lang {
    let i = usize::from(current(|c| c.load(Ordering::Relaxed)));
    Lang::ALL.get(i).copied().unwrap_or(Lang::En)
}

pub fn set_lang(lang: Lang) {
    current(|c| c.store(lang.index() as u8, Ordering::Relaxed));
}

/// The text of a message without variables, in the current language.
pub fn tr(key: &str) -> &'static str {
    tr_in(lang(), key)
}

/// The text of a message without variables in `lang`. Falls back to English, then to the
/// key itself, so a missing translation is visible but never fatal; tests keep English and
/// Russian complete.
pub fn tr_in(lang: Lang, key: &str) -> &'static str {
    for l in [lang, Lang::En] {
        if let Some(s) = catalog(l).plain.get(key) {
            return s;
        }
    }
    keep(key)
}

/// The key of a message that is not there, or a name that is no key, for as long as the
/// program runs. Each is kept once, for it is asked for with every frame.
fn keep(text: &str) -> &'static str {
    static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(same) = kept.get(text) {
        return same;
    }
    let new: &'static str = Box::leak(text.to_owned().into_boxed_str());
    kept.insert(new);
    new
}

/// A message with variables, in the current language.
pub fn trf(key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    trf_in(lang(), key, args)
}

pub fn trf_in(lang: Lang, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    let mut fa = FluentArgs::new();
    for (name, value) in args {
        let read = match value {
            FluentValue::String(s) => as_read(s),
            _ => None,
        };
        fa.set(*name, read.map_or_else(|| value.clone(), FluentValue::from));
    }
    let text = catalog(lang)
        .format(key, Some(&fa))
        .or_else(|| catalog(Lang::En).format(key, Some(&fa)))
        .unwrap_or_else(|| key.to_owned());
    as_seen(key, text)
}

/// The undo menu name of a command (`mish_core::Command::label` gives a `cmd-*` key).
/// Batches from older journals carry plain text: shown as it is.
pub fn command_label(label: &str) -> &'static str {
    tr(label)
}

/// A command error in the interface language.
pub fn command_error(e: &mish_core::CmdError) -> String {
    use mish_core::CmdError::*;
    let id = |id: &mish_core::Id| FluentValue::from(id.to_string());
    match e {
        NoItem(i) => trf("err-no-item", &[("id", id(i))]),
        NotComp(i) => trf("err-not-comp", &[("id", id(i))]),
        NotFolder(i) => trf("err-not-folder", &[("id", id(i))]),
        NotFootage(i) => trf("err-not-footage", &[("id", id(i))]),
        NoLayer(c, l) => trf("err-no-layer", &[("comp", id(c)), ("id", id(l))]),
        IdInUse(i) => trf("err-id-in-use", &[("id", id(i))]),
        NoProperty(p) => trf("err-no-property", &[("name", p.clone().into())]),
        PropertyExists(p) => trf("err-property-exists", &[("name", p.clone().into())]),
        WrongKind { .. } => tr("err-wrong-kind").to_owned(),
        Invalid(why) => trf("err-invalid", &[("why", why.clone().into())]),
        Cycle => tr("err-cycle").to_owned(),
        InUse(i) => trf("err-in-use", &[("id", id(i))]),
        FolderNotEmpty(i) => trf("err-folder-not-empty", &[("id", id(i))]),
        Locked(i) => trf("err-locked", &[("id", id(i))]),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn ids(lang: Lang) -> BTreeSet<String> {
        let areas = lang.sources().iter();
        areas.flat_map(|(area, _)| ids_of(lang, area)).collect()
    }

    fn ids_of(lang: Lang, area: &str) -> BTreeSet<String> {
        let source = lang.sources().iter().find(|(a, _)| *a == area);
        let (_, source) = source.expect("the area");
        let res = match FluentResource::try_new((*source).to_owned()) {
            Ok(r) => r,
            Err((_, e)) => panic!("{lang:?} {area} does not parse: {e:?}"),
        };
        res.entries()
            .filter_map(|e| match e {
                fluent_syntax::ast::Entry::Message(m) => Some(m.id.name.to_owned()),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn sources() -> Vec<(PathBuf, String)> {
        fn walk(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
            for e in std::fs::read_dir(dir).expect("read src").flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).expect("read");
                    // Test modules are not interface code.
                    let text = match text.find("\n#[cfg(test)]") {
                        Some(i) => text[..i].to_owned(),
                        None => text,
                    };
                    out.push((p.clone(), text));
                }
            }
        }
        let mut out = Vec::new();
        walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
        out
    }

    /// First words of message keys, so keys in tables are checked too.
    const KEY_PREFIXES: &[&str] = &[
        "a11y",
        "action",
        "adjustment",
        "null",
        "precompose",
        "source",
        "stretch",
        "blend",
        "colour",
        "column",
        "label",
        "marker",
        "mask",
        "matte",
        "comp",
        "curve",
        "dialog",
        "drop",
        "project",
        "profile",
        "size",
        "solid",
        "unit",
        "update",
        "unsaved",
        "app",
        "button",
        "cache",
        "cmd",
        "effects",
        "empty",
        "err",
        "footage",
        "gradient",
        "graph",
        "part",
        "justify",
        "lang",
        "layer",
        "menu",
        "palette",
        "panel",
        "prop",
        "rq",
        "settings",
        "shape",
        "shortcuts",
        "status",
        "switch",
        "table",
        "text",
        "theme",
        "timeline",
        "tip",
        "tool",
        "viewer",
        "welcome",
        "why",
    ];

    /// String literals of Rust source with the byte offset of each opening quote. Skips
    /// comments and character literals; handles escapes and raw strings.
    pub(crate) fn string_literals(src: &str) -> Vec<(usize, String)> {
        let b = src.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'/' if b.get(i + 1) == Some(&b'/') => {
                    while i < b.len() && b[i] != b'\n' {
                        i += 1;
                    }
                }
                b'/' if b.get(i + 1) == Some(&b'*') => {
                    i += 2;
                    while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                        i += 1;
                    }
                    i += 2;
                }
                b'\'' => {
                    // 'x', '\n', '\'' and '"' are characters; 'a in `&'a str` is a lifetime.
                    if b.get(i + 1) == Some(&b'\\') {
                        i += 2;
                        while i < b.len() && b[i] != b'\'' {
                            i += 1;
                        }
                        i += 1;
                    } else {
                        let ch_len = src[i + 1..].chars().next().map_or(1, char::len_utf8);
                        if b.get(i + 1 + ch_len) == Some(&b'\'') {
                            i += 2 + ch_len;
                        } else {
                            i += 1;
                        }
                    }
                }
                b'r' if (b.get(i + 1) == Some(&b'"') || b.get(i + 1) == Some(&b'#'))
                    && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) =>
                {
                    let mut j = i + 1;
                    let mut hashes = 0;
                    while b.get(j) == Some(&b'#') {
                        hashes += 1;
                        j += 1;
                    }
                    if b.get(j) != Some(&b'"') {
                        i += 1;
                        continue;
                    }
                    let start = j;
                    let close = format!("\"{}", "#".repeat(hashes));
                    let body_start = j + 1;
                    let end = src[body_start..]
                        .find(&close)
                        .map_or(b.len(), |e| body_start + e);
                    out.push((start, src[body_start..end].to_owned()));
                    i = end + close.len();
                }
                b'"' => {
                    let start = i;
                    let mut text = String::new();
                    i += 1;
                    while i < b.len() && b[i] != b'"' {
                        if b[i] == b'\\' && i + 1 < b.len() {
                            text.push(b[i + 1] as char);
                            i += 2;
                            continue;
                        }
                        let ch = src[i..].chars().next().unwrap_or(' ');
                        text.push(ch);
                        i += ch.len_utf8();
                    }
                    out.push((start, text));
                    i += 1;
                }
                _ => i += 1,
            }
        }
        out
    }

    /// Literals passed right after `call` (such as `tr(`), ignoring spaces.
    fn literals_after(src: &str, call: &str) -> Vec<String> {
        string_literals(src)
            .into_iter()
            .filter(|(at, _)| {
                let before = src[..*at].trim_end();
                // `push_str(` is not `tr(`: the call must start a word.
                before.strip_suffix(call).is_some_and(|rest| {
                    !rest
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_')
                })
            })
            .map(|(_, s)| s)
            .collect()
    }

    #[test]
    fn literals_are_found_correctly() {
        let src = "let c = '\"'; // \"not this\"\nlet s = \"a \\\"b\\\" c\"; fn f<'a>(x: &'a str) {} let r = r#\"raw \"q\"\"#; let k = tr(\"menu-file\");";
        let lits: Vec<String> = string_literals(src).into_iter().map(|(_, s)| s).collect();
        assert_eq!(lits, vec!["a \"b\" c", "raw \"q\"", "menu-file"]);
        assert_eq!(literals_after(src, "tr("), vec!["menu-file"]);
        assert!(literals_after("s.push_str(\"Ctrl+\")", "tr(").is_empty());
    }

    /// The variables of each message of an area.
    fn variables(lang: Lang, area: &str) -> HashMap<String, BTreeSet<String>> {
        let source = lang.sources().iter().find(|(a, _)| *a == area);
        let (_, source) = source.expect("the area");
        let mut out = HashMap::<String, BTreeSet<String>>::new();
        let mut key = "";
        for line in source.lines().filter(|l| !l.starts_with('#')) {
            if let Some((id, _)) = line.split_once(" =")
                && !line.starts_with(' ')
            {
                key = id;
            }
            let names = line.split('$').skip(1).map(|rest| {
                let end = rest.find(|c: char| !c.is_ascii_alphanumeric());
                rest[..end.unwrap_or(rest.len())].to_owned()
            });
            out.entry(key.to_owned()).or_default().extend(names);
        }
        out
    }

    #[test]
    fn the_languages_have_the_same_messages() {
        for lang in Lang::ALL {
            assert!(
                catalog(lang).errors.is_empty(),
                "{lang:?}: {:?}",
                catalog(lang).errors
            );
            for (area, _) in Lang::En.sources() {
                let (en, own) = (ids_of(Lang::En, area), ids_of(lang, area));
                let unknown: Vec<_> = own.difference(&en).collect();
                let key = lang.key();
                assert!(
                    unknown.is_empty(),
                    "not in en/{area}.ftl: {key}, {unknown:?}"
                );
                // The others may lag behind.
                if lang == Lang::Ru {
                    let missing: Vec<_> = en.difference(&own).collect();
                    assert!(missing.is_empty(), "missing in ru/{area}.ftl: {missing:?}");
                }
                let known = variables(Lang::En, area);
                for (id, names) in variables(lang, area) {
                    assert_eq!(names, known[&id], "{key}/{area}.ftl: {id}");
                }
            }
        }
    }

    /// New messages are written in English and Russian, and the other languages show them in
    /// English until they are translated, so this may fail between two releases.
    #[test]
    #[ignore = "run it before a release and after a round of translations"]
    fn every_language_is_complete() {
        let mut missing = Vec::new();
        for lang in Lang::ALL {
            for (area, _) in Lang::En.sources() {
                let own = ids_of(lang, area);
                for id in ids_of(Lang::En, area).difference(&own) {
                    missing.push(format!("{}/{area}.ftl: {id}", lang.key()));
                }
            }
        }
        assert!(missing.is_empty(), "not translated: {missing:#?}");
    }

    #[test]
    fn every_translation_file_is_read() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
        let names = |dir: &Path| -> BTreeSet<String> {
            let all = std::fs::read_dir(dir).expect("folder").flatten();
            all.map(|f| f.file_name().to_string_lossy().into_owned())
                .filter(|n| !n.starts_with('.'))
                .collect()
        };
        assert_eq!(names(&dir), Lang::ALL.map(|l| l.key().to_owned()).into());
        for lang in Lang::ALL {
            let read = lang.sources().iter().map(|(a, _)| format!("{a}.ftl"));
            assert_eq!(names(&dir.join(lang.key())), read.collect());
        }
    }

    /// The fonts in the program have every letter of the languages written in Latin and
    /// Cyrillic, so these look the same on every computer.
    #[test]
    fn the_shipped_font_has_the_letters() {
        for lang in Lang::ALL {
            if crate::theme::fonts_of(lang).is_empty() {
                for (area, source) in lang.sources() {
                    let letters: BTreeSet<char> = source.chars().filter(|c| *c > ' ').collect();
                    for c in letters {
                        let own = mish_text::ships(c);
                        assert!(own, "{}/{area}.ftl: {c:?}", lang.key());
                    }
                }
            }
        }
    }

    /// egui gets through everything in every language, on one line and on several, and finds
    /// letters for it.
    #[test]
    fn every_message_can_be_laid_out() {
        for lang in Lang::offered() {
            let ctx = egui::Context::default();
            crate::theme::add_system_fonts(&ctx);
            crate::theme::install_fonts(&ctx, *lang, &Default::default());
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                for (key, text) in &catalog(*lang).plain {
                    for width in [f32::INFINITY, 160.0] {
                        let font = egui::FontId::proportional(13.0);
                        let color = egui::Color32::WHITE;
                        let laid = ui
                            .painter()
                            .layout((*text).into(), font.clone(), color, width);
                        assert!(text.trim().is_empty() || laid.size().x > 0.0, "{key}");
                        for c in text.chars().filter(|c| !c.is_whitespace()) {
                            let has = ui.fonts_mut(|f| f.has_glyph(&font, c));
                            // Marks that go over or under a letter are not looked up alone.
                            let mark = !c.is_alphanumeric() && !c.is_ascii();
                            assert!(has || mark, "{lang:?} {key}: {c:?}");
                        }
                    }
                }
            });
            out.textures_delta.clear();
        }
    }

    fn looks_like_key(lit: &str) -> bool {
        let prefix = lit.split('-').next().unwrap_or_default();
        lit.contains('-')
            && lit
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && KEY_PREFIXES.contains(&prefix)
    }

    /// Every key named in the code exists: keys passed to `tr`/`trf`, and keys kept in
    /// tables (`"layer-solid"` in a match), found by their first word.
    #[test]
    fn every_key_in_the_code_exists() {
        let en = ids(Lang::En);
        let mut missing = Vec::new();
        for (path, text) in sources() {
            for (_, lit) in string_literals(&text) {
                if looks_like_key(&lit) && !en.contains(&lit) {
                    missing.push(format!("{}: {lit}", path.display()));
                }
            }
            for call in ["tr(", "trf(", "tr_in(Lang::En,", "tr_in(Lang::Ru,"] {
                for key in literals_after(&text, call) {
                    if !en.contains(&key) && key != "no-such-key" {
                        missing.push(format!("{}: {key}", path.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "keys missing in i18n/en: {missing:#?}");
    }

    /// Undo names come from the core and the command line tool as `cmd-*` keys.
    #[test]
    fn every_command_label_is_translated() {
        let core = include_str!("../../mish-core/src/command.rs");
        let cli = include_str!("../../mish-cli/src/main.rs");
        let testgen = include_str!("../../mish-core/src/testgen.rs");
        let en = ids(Lang::En);
        let mut seen = 0;
        for text in [core, cli, testgen] {
            for (_, lit) in string_literals(text) {
                if lit.starts_with("cmd-") {
                    seen += 1;
                    assert!(en.contains(&lit), "{lit} missing in i18n/en");
                }
            }
        }
        assert!(seen > 25, "the core's command labels were not found");
    }

    /// No interface text is written in the code: UI calls take keys through `tr`.
    #[test]
    fn no_interface_text_in_the_code() {
        let calls = [
            ".label(",
            "Button::new(",
            "RichText::new(",
            "menu_button(",
            "on_hover_text(",
            ".heading(",
            ".choice(",
            ".check(",
            ".selectable_label(",
            "hint_text(",
        ];
        let mut found = Vec::new();
        for (path, text) in sources() {
            for (at, lit) in string_literals(&text) {
                if !lit.chars().any(char::is_alphabetic) {
                    continue;
                }
                let before = text[..at].trim_end();
                // `widgets::empty(ui, Icon::X, "...")`: the title and hint.
                let empty_arg = before.ends_with(',')
                    && before
                        .rfind("empty(ui,")
                        .is_some_and(|e| !before[e..].contains(';') && !before[e..].contains(')'));
                // `.choice(on, "...")`: a label after the state.
                let radio_label = before.ends_with(',')
                    && before
                        .rfind(".choice(")
                        .is_some_and(|e| !before[e..].contains(';') && !before[e..].contains(')'));
                if calls.iter().any(|c| before.ends_with(c)) || empty_arg || radio_label {
                    found.push(format!("{}: \"{lit}\"", path.display()));
                }
            }
        }
        assert!(found.is_empty(), "interface text in code: {found:#?}");
    }

    #[test]
    fn russian_plurals() {
        let n = |v: i64| trf_in(Lang::Ru, "layers-count", &[("n", v.into())]);
        assert_eq!(n(1), "1 слой");
        assert_eq!(n(3), "3 слоя");
        assert_eq!(n(5), "5 слоёв");
        assert_eq!(n(21), "21 слой");
        assert_eq!(n(112), "112 слоёв");
        let e = |v: i64| trf_in(Lang::En, "layers-count", &[("n", v.into())]);
        assert_eq!(e(1), "1 layer");
        assert_eq!(e(2), "2 layers");
    }

    #[test]
    fn languages_switch_and_fall_back() {
        assert_eq!(tr_in(Lang::En, "menu-file"), "File");
        assert_eq!(tr_in(Lang::Ru, "menu-file"), "Файл");
        let missing = tr_in(Lang::Ru, "no-such-key");
        assert_eq!(missing, "no-such-key");
        assert!(std::ptr::eq(missing, tr_in(Lang::En, "no-such-key")));
        assert_eq!(Lang::for_locale("ru-RU"), Lang::Ru);
        assert_eq!(Lang::for_locale("ru_UA.UTF-8"), Lang::Ru);
        assert_eq!(Lang::for_locale("en-GB"), Lang::En);
        assert_eq!(Lang::for_locale("de"), Lang::De);
        assert_eq!(Lang::for_locale("tlh"), Lang::En);
        assert_eq!(Lang::for_locale("zh-Hans-CN"), Lang::Zh);
        assert_eq!(Lang::for_locale("pt_BR.UTF-8"), Lang::Pt);
        for l in Lang::ALL {
            assert_eq!(Lang::from_key(l.key()), Some(l));
            assert_eq!(Lang::for_locale(l.tag()), l);
        }
        assert!(Lang::offered().contains(&Lang::En) && Lang::offered().contains(&Lang::Kk));
    }

    #[test]
    fn plurals_follow_the_language() {
        let n = |lang, v: i64| trf_in(lang, "layers-count", &[("n", v.into())]);
        assert_eq!(n(Lang::Uk, 1), "1 шар");
        assert_eq!(n(Lang::Uk, 3), "3 шари");
        assert_eq!(n(Lang::Uk, 11), "11 шарів");
        assert_eq!(n(Lang::Fr, 0), "0 calque");
        assert_eq!(n(Lang::De, 0), "0 Ebenen");
        assert_eq!(n(Lang::Ja, 1), "1 レイヤー");
        assert_eq!(n(Lang::Ar, 2), "طبقتان");
    }

    /// What is left of a message that is too long is its beginning, whichever way it is read.
    #[test]
    fn a_message_from_right_to_left_keeps_its_beginning() {
        let cut = |text: &str, most: usize| {
            let seen = as_seen("menu-test", text.to_owned());
            cut_short(&seen, |t| t.chars().count() <= most)
        };
        let line = |text: &str| rtl::visual(text, usize::MAX);
        // "Anchor point": the first word stays, the dots are at the left.
        assert_eq!(cut("نقطة الارتكاز", 40), None);
        let short = cut("نقطة الارتكاز", 6).expect("it is cut");
        assert_eq!(short, line("نقطة…"));
        assert!(short.starts_with('…') && short.ends_with("نقطة"), "{short}");
        // Within a word, too.
        assert_eq!(
            cut("نقطة الارتكاز", 9).as_deref(),
            Some(line("نقطة الا…").as_str())
        );
        // With Latin letters and numbers inside, which keep their own direction.
        let mixed = "فتح MISH Effects الآن";
        assert_eq!(cut(mixed, 10).as_deref(), Some(line("فتح MISH…").as_str()));
        assert_eq!(
            cut("الإطار 125 من 300", 12).as_deref(),
            Some(line("الإطار 125…").as_str())
        );
        // Without room there are only the dots.
        assert_eq!(cut("نقطة", 1).as_deref(), Some("…"));
        // Not its business.
        assert_eq!(cut("Anchor Point", 3), None);
    }

    /// A message inside another one is turned around once, together with it.
    #[test]
    fn messages_from_right_to_left_go_into_each_other() {
        let what = tr_in(Lang::Ar, "action-new-project");
        assert_eq!(what, "جديد مشروع");
        let whole = trf_in(Lang::Ar, "status-undone", &[("what", what.into())]);
        assert_eq!(whole, "جديد مشروع :التراجع تم");
        // Screen readers get it as it is read.
        let name = trf_in(Lang::Ar, "a11y-stopwatch", &[("name", "X".into())]);
        assert_eq!(name, "تحريك X");
    }
}
