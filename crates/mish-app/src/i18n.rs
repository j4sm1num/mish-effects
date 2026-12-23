// SPDX-License-Identifier: GPL-3.0-only
//! Interface languages.
//!
//! Every string the interface shows lives in `crates/mish-app/i18n/<lang>/<area>.ftl`
//! (Project Fluent syntax, https://projectfluent.org, which handles plural forms and
//! grammatical cases); code only names messages by key. Both languages have the same areas
//! with the same keys. The files are compiled into the binary, so an installed program needs
//! nothing next to it. Switching the language takes effect on the next frame.
//!
//! Messages without variables are formatted once at start and handed out as `&'static str`,
//! so drawing a panel allocates nothing for its labels.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Ru];

    fn index(self) -> usize {
        self as usize
    }

    /// The messages, area by area.
    fn sources(self) -> &'static [(&'static str, &'static str)] {
        /// The files of one language; a new area is added here.
        macro_rules! areas {
            ($lang:literal) => {
                areas!($lang: "app", "actions", "commands", "panels", "timeline", "viewer",
                    "project", "queue", "settings")
            };
            ($lang:literal: $($area:literal),*) => {
                &[$((
                    $area,
                    include_str!(concat!("../i18n/", $lang, "/", $area, ".ftl")),
                )),*]
            };
        }
        match self {
            Lang::En => areas!("en"),
            Lang::Ru => areas!("ru"),
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Lang::En => "en-US",
            Lang::Ru => "ru-RU",
        }
    }

    /// The language's own name, the same in every language ("Русский" stays Russian).
    pub fn native_name(self) -> &'static str {
        tr(match self {
            Lang::En => "lang-en",
            Lang::Ru => "lang-ru",
        })
    }

    /// Pick a language for a locale tag such as `ru-RU` or `en_GB.UTF-8`.
    pub fn for_locale(tag: &str) -> Lang {
        let primary = tag
            .split(['-', '_', '.', '@'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match primary.as_str() {
            "ru" => Lang::Ru,
            _ => Lang::En,
        }
    }

    /// The system's interface language, English when it is one we do not have.
    pub fn system() -> Lang {
        sys_locale::get_locale()
            .map(|l| Lang::for_locale(&l))
            .unwrap_or(Lang::En)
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
                plain.insert(id, &*Box::leak(text.into_owned().into_boxed_str()));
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

static CATALOGS: OnceLock<[Catalog; 2]> = OnceLock::new();
static CURRENT: AtomicU8 = AtomicU8::new(0);

fn catalogs() -> &'static [Catalog; 2] {
    CATALOGS.get_or_init(|| Lang::ALL.map(Catalog::load))
}

/// The language the interface is shown in.
pub fn lang() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::Ru,
        _ => Lang::En,
    }
}

pub fn set_lang(lang: Lang) {
    CURRENT.store(lang.index() as u8, Ordering::Relaxed);
}

/// The text of a message without variables, in the current language.
pub fn tr(key: &str) -> &'static str {
    tr_in(lang(), key)
}

/// The text of a message without variables in `lang`. Falls back to English, then to the
/// key itself, so a missing translation is visible but never fatal; tests keep both files
/// complete.
pub fn tr_in(lang: Lang, key: &str) -> &'static str {
    let all = catalogs();
    for c in [&all[lang.index()], &all[Lang::En.index()]] {
        if let Some(s) = c.plain.get(key) {
            return s;
        }
    }
    Box::leak(key.to_owned().into_boxed_str())
}

/// A message with variables, in the current language.
pub fn trf(key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    trf_in(lang(), key, args)
}

pub fn trf_in(lang: Lang, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    let mut fa = FluentArgs::new();
    for (name, value) in args {
        fa.set(*name, value.clone());
    }
    let all = catalogs();
    all[lang.index()]
        .format(key, Some(&fa))
        .or_else(|| all[Lang::En.index()].format(key, Some(&fa)))
        .unwrap_or_else(|| key.to_owned())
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
    use std::collections::BTreeSet;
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
        "text",
        "theme",
        "timeline",
        "tip",
        "tool",
        "viewer",
        "welcome",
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

    #[test]
    fn both_languages_have_the_same_messages() {
        for lang in Lang::ALL {
            assert!(
                catalogs()[lang.index()].errors.is_empty(),
                "{lang:?}: {:?}",
                catalogs()[lang.index()].errors
            );
        }
        for (area, _) in Lang::En.sources() {
            let (en, ru) = (ids_of(Lang::En, area), ids_of(Lang::Ru, area));
            let only_en: Vec<_> = en.difference(&ru).collect();
            let only_ru: Vec<_> = ru.difference(&en).collect();
            assert!(only_en.is_empty(), "missing in ru/{area}.ftl: {only_en:?}");
            assert!(only_ru.is_empty(), "missing in en/{area}.ftl: {only_ru:?}");
        }
    }

    #[test]
    fn every_translation_file_is_read() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
        for (lang, name) in [(Lang::En, "en"), (Lang::Ru, "ru")] {
            let files = std::fs::read_dir(dir.join(name)).expect("folder").flatten();
            let there: BTreeSet<String> = files
                .map(|f| f.file_name().to_string_lossy().into_owned())
                .collect();
            let read = lang.sources().iter().map(|(a, _)| format!("{a}.ftl"));
            assert_eq!(there, read.collect());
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
            ".radio(",
            ".checkbox(",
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
                // `.radio(on, "...")`: a label after the state.
                let radio_label = before.ends_with(',')
                    && before
                        .rfind(".radio(")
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
        assert_eq!(tr_in(Lang::Ru, "no-such-key"), "no-such-key");
        assert_eq!(Lang::for_locale("ru-RU"), Lang::Ru);
        assert_eq!(Lang::for_locale("ru_UA.UTF-8"), Lang::Ru);
        assert_eq!(Lang::for_locale("en-GB"), Lang::En);
        assert_eq!(Lang::for_locale("de"), Lang::En);
        // A language's name is its own in every language.
        assert_eq!(tr_in(Lang::En, "lang-ru"), "Русский");
        assert_eq!(tr_in(Lang::Ru, "lang-en"), "English");
    }
}
