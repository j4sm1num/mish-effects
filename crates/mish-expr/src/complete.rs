// SPDX-License-Identifier: GPL-3.0-only
//! What could be written next at a place of an expression: names of layers, effects and
//! their parameters, members and functions.

use crate::engine::{Host, Which, effect_of};
use crate::refer;
use crate::rewrite::{Kind, scan};
use crate::words;
use mish_core::effect::Effect;
use mish_core::layer::LayerKind;
use mish_core::{Layer, LayerRef, Project, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// What is shown.
    pub name: String,
    /// What comes in the place of the part that is written.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    /// Where the part begins that is replaced. It ends at the cursor.
    pub from: usize,
    pub all: Vec<Choice>,
}

/// More than these nobody reads.
const MOST: usize = 50;

struct Word<'a> {
    kind: Kind,
    text: &'a str,
}

/// What stands before a dot.
#[derive(Clone, Copy)]
enum Of<'a> {
    Comp(Option<mish_core::Id>),
    Layer(Option<(LayerRef, &'a Layer)>),
    /// The parameters of an effect.
    Effect(Option<(&'a Layer, usize)>),
    Names(&'static [&'static str]),
    Nothing,
}

struct Reader<'a> {
    project: &'a Project,
    at: LayerRef,
    words: Vec<Word<'a>>,
}

/// The text of a string with quotes around it, as it is written.
fn inside(text: &str) -> String {
    let own = text.get(1..text.len().saturating_sub(1));
    own.unwrap_or_default().replace("\\\"", "\"")
}

impl<'a> Reader<'a> {
    fn layer(&self, at: LayerRef) -> Of<'a> {
        let c = self.project.comp(at.comp);
        Of::Layer(c.and_then(|c| c.layers.get(&at.layer)).map(|l| (at, l)))
    }

    fn sign(&self, i: usize, s: &str) -> bool {
        let w = self.words.get(i);
        w.is_some_and(|w| w.kind == Kind::Sign && w.text == s)
    }

    /// The bracket that opens what `i` closes.
    fn opens(&self, i: usize) -> Option<usize> {
        let mut depth = 0;
        for k in (0..=i).rev() {
            match self.words[k].text {
                ")" | "]" | "}" => depth += 1,
                "(" | "[" | "{" => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return Some(k);
            }
        }
        None
    }

    /// The only thing between the brackets, if it is a text or a number.
    fn which(&self, open: usize) -> Option<Which<'static>> {
        let w = self.words.get(open + 1)?;
        match w.kind {
            Kind::Text => Some(Which::Name(inside(w.text).into())),
            Kind::Number => w.text.parse().ok().map(Which::Place),
            _ => None,
        }
    }

    /// What is in front of word `i`, that of a member: before its dot, or the layer of the
    /// expression.
    fn owner(&self, i: usize) -> Of<'a> {
        match i.checked_sub(1) {
            Some(dot) if self.sign(dot, ".") || self.sign(dot, "?.") => match dot.checked_sub(1) {
                Some(k) => self.ends(k),
                None => Of::Nothing,
            },
            _ => self.layer(self.at),
        }
    }

    /// What ends with word `i`.
    fn ends(&self, i: usize) -> Of<'a> {
        let w = &self.words[i];
        if self.sign(i, ")") {
            let Some(open) = self.opens(i).filter(|o| *o > 0) else {
                return Of::Nothing;
            };
            return self.called(open - 1, open);
        }
        if w.kind != Kind::Name {
            return Of::Nothing;
        }
        match (w.text, self.owner(i)) {
            ("thisComp", _) => Of::Comp(Some(self.at.comp)),
            ("thisLayer", _) => self.layer(self.at),
            ("thisProperty", _) => Of::Names(words::PROPERTY),
            ("parent", Of::Layer(l)) => {
                let to = l.and_then(|(at, l)| {
                    let layer = l.parent?;
                    Some(LayerRef { layer, ..at })
                });
                to.map_or(Of::Layer(None), |to| self.layer(to))
            }
            ("source", Of::Layer(l)) => Of::Comp(l.and_then(|(_, l)| match l.kind {
                LayerKind::Comp { item } => Some(item),
                _ => None,
            })),
            ("transform", _) => Of::Names(words::TRANSFORM),
            ("text", _) => Of::Names(words::TEXT),
            ("audio", _) => Of::Names(words::AUDIO),
            ("marker", _) => Of::Names(words::MARKERS),
            ("timeRemap" | "audioLevels", _) => Of::Names(words::PROPERTY),
            (name, _) => {
                let mut all = words::TRANSFORM.iter().chain(words::MASK);
                if all.any(|w| *w == name) {
                    Of::Names(words::PROPERTY)
                } else {
                    Of::Nothing
                }
            }
        }
    }

    /// What the call of word `i` gives, with its bracket at `open`.
    fn called(&self, i: usize, open: usize) -> Of<'a> {
        if self.sign(i, ")") {
            // `effect("A")("B")`
            return match self.ends(i) {
                Of::Effect(e) => {
                    let to = e.zip(self.which(open)).and_then(|((l, e), which)| {
                        let Which::Name(name) = which else {
                            return None;
                        };
                        let path = Effect::prop(l.effects.get(e)?.id, &name.to_lowercase());
                        match l.props.get(&path)?.value {
                            Value::Layer(to) => Some(to),
                            _ => None,
                        }
                    });
                    match to {
                        Some(Some(layer)) => self.layer(LayerRef { layer, ..self.at }),
                        Some(None) => Of::Layer(None),
                        None => Of::Names(words::PROPERTY),
                    }
                }
                _ => Of::Nothing,
            };
        }
        match (self.words[i].text, self.owner(i)) {
            ("comp", _) => Of::Comp(match self.which(open) {
                Some(Which::Name(n)) => self.project.find_comp(&n).map(|c| c.0),
                _ => None,
            }),
            ("layer", Of::Comp(c)) => {
                let to = c.zip(self.which(open));
                let to = to.and_then(|(c, w)| refer::find(self.project, c, &w));
                to.map_or(Of::Layer(None), |to| self.layer(to))
            }
            ("effect", Of::Layer(l)) => Of::Effect(l.and_then(|(_, l)| {
                let i = effect_of(l, &self.which(open)?)?;
                Some((l, i))
            })),
            ("mask", Of::Layer(_)) => Of::Names(words::MASK),
            _ => Of::Nothing,
        }
    }
}

fn members(names: &[&str]) -> Vec<Choice> {
    let all = names.iter().map(|n| Choice {
        name: (*n).to_owned(),
        text: (*n).to_owned(),
    });
    all.collect()
}

/// Names that go into quotes; `closed` says that the one behind is there already.
fn texts(names: impl Iterator<Item = String>, quote: char, closed: bool) -> Vec<Choice> {
    let all = names.filter(|n| !n.is_empty()).map(|name| {
        let mut text = name
            .replace('\\', "\\\\")
            .replace(quote, &format!("\\{quote}"));
        if !closed {
            text.push(quote);
        }
        Choice { name, text }
    });
    let mut out: Vec<Choice> = Vec::new();
    for c in all {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// What can come at byte `cursor` of the expression of a property of `at`. Without a letter
/// written only what is sure to be wanted: members after a dot and names in quotes.
#[must_use]
pub fn complete(
    project: &Project,
    host: Host,
    at: LayerRef,
    src: &str,
    cursor: usize,
) -> Option<Choices> {
    let before = src.get(..cursor)?;
    let mut r = Reader {
        project,
        at,
        words: Vec::new(),
    };
    let (mut i, mut last) = (0, 0);
    // A text that is not finished, and where it begins.
    let mut open = None;
    while i < before.len() {
        let Some(t) = scan(before, i) else {
            let rest = before[i..].trim_start();
            let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            open = Some((before.len() - rest.len() + 1, quote));
            break;
        };
        if t.kind == Kind::End {
            // In a comment.
            if !before[i..].trim().is_empty() {
                return None;
            }
            last = before.len() + 1;
            break;
        }
        r.words.push(Word {
            kind: t.kind,
            text: &before[t.start..t.end],
        });
        (last, i) = (t.end, t.end);
        if t.kind == Kind::Template {
            return None;
        }
    }
    let n = r.words.len();
    let (from, all) = if let Some((from, quote)) = open {
        // `name("`
        let call = n.checked_sub(2).filter(|_| r.sign(n - 1, "("))?;
        let closed = src[cursor..].starts_with(quote);
        let names: Vec<String> = if r.sign(call, ")") {
            match r.ends(call) {
                Of::Effect(Some((l, i))) => refer::effects(l, host).swap_remove(i).1,
                _ => return None,
            }
        } else {
            match (r.words[call].text, r.owner(call)) {
                ("layer", Of::Comp(Some(c))) => {
                    let c = project.comp(c)?;
                    let own = c.layers_in_order();
                    own.map(|(_, l)| l.name.clone()).collect()
                }
                ("effect", Of::Layer(Some((_, l)))) => {
                    let all = refer::effects(l, host).into_iter();
                    all.map(|e| e.0).collect()
                }
                ("mask", Of::Layer(Some((_, l)))) => {
                    l.masks.iter().map(|m| m.name.clone()).collect()
                }
                ("content", Of::Layer(Some((_, l)))) => {
                    l.shapes.iter().map(|s| s.name.clone()).collect()
                }
                ("comp", _) => {
                    let all = project.comps().map(|(_, item, _)| item.name.clone());
                    all.collect()
                }
                _ => return None,
            }
        };
        (from, texts(names.into_iter(), quote, closed))
    } else {
        let word = r
            .words
            .last()
            .filter(|w| w.kind == Kind::Name && last == cursor);
        let part = word.map_or("", |w| w.text);
        let dot = n.checked_sub(1 + usize::from(!part.is_empty()));
        let dot = dot.filter(|i| r.sign(*i, ".") || r.sign(*i, "?."));
        let all = match dot {
            Some(d) => match r.ends(d.checked_sub(1)?) {
                Of::Comp(_) => members(words::COMP),
                Of::Layer(_) => members(words::LAYER),
                Of::Names(all) => members(all),
                Of::Effect(_) | Of::Nothing => return None,
            },
            None if part.is_empty() => return None,
            None => members(&words::plain().collect::<Vec<_>>()),
        };
        (cursor - part.len(), all)
    };
    let part = src[from..cursor].to_lowercase();
    let bare = |c: &Choice| c.name.trim_end_matches('(').to_lowercase();
    // What begins with it, then what has it somewhere.
    let (mut out, rest): (Vec<Choice>, Vec<Choice>) =
        all.into_iter().partition(|c| bare(c).starts_with(&part));
    out.extend(rest.into_iter().filter(|c| bare(c).contains(&part)));
    // Nothing is left to add.
    if open.is_none() && out.first().is_some_and(|c| c.text == src[from..cursor]) {
        return None;
    }
    out.truncate(MOST);
    (!out.is_empty()).then_some(Choices { from, all: out })
}
