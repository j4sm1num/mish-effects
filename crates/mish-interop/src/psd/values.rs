// SPDX-License-Identifier: GPL-3.0-only
//! The two kinds of nested values in a PSD file: descriptors, and the notes of its text engine.

use super::bytes::{Bytes, utf16};
use std::collections::BTreeMap;

/// Values nested deeper than this are a broken file.
const MAX_DEPTH: usize = 32;
/// More values than this in one place are a broken file.
const MAX_VALUES: usize = 1_000_000;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Val {
    Num(f64),
    Bool(bool),
    Text(String),
    /// The value of an enumeration.
    Word(String),
    Raw(Vec<u8>),
    List(Vec<Val>),
    Map(BTreeMap<String, Val>),
    /// Something that is not used here.
    Other,
}

impl Val {
    /// The value behind some keys, one in the other.
    pub fn at(&self, keys: &[&str]) -> Option<&Val> {
        keys.iter().try_fold(self, |v, k| match v {
            Val::Map(m) => m.get(*k),
            Val::List(l) => l.get(k.parse::<usize>().ok()?),
            _ => None,
        })
    }

    pub fn num(&self, keys: &[&str]) -> Option<f64> {
        match self.at(keys)? {
            Val::Num(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }

    pub fn flag(&self, keys: &[&str]) -> Option<bool> {
        match self.at(keys)? {
            Val::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn word(&self, keys: &[&str]) -> Option<&str> {
        match self.at(keys)? {
            Val::Word(w) | Val::Text(w) => Some(w),
            _ => None,
        }
    }

    pub fn list(&self, keys: &[&str]) -> &[Val] {
        match self.at(keys) {
            Some(Val::List(l)) => l,
            _ => &[],
        }
    }
}

/// A descriptor after its version, as most blocks have it.
pub(super) fn versioned(b: &mut Bytes<'_>) -> Option<Val> {
    (b.u32()? == 16).then(|| descriptor(b))?
}

pub(super) fn descriptor(b: &mut Bytes<'_>) -> Option<Val> {
    map(b, 0, &mut MAX_VALUES.clone())
}

fn id(b: &mut Bytes<'_>) -> Option<String> {
    let n = match b.u32()? as usize {
        0 => 4,
        n => n,
    };
    Some(String::from_utf8_lossy(b.take(n)?).trim_end().to_owned())
}

fn map(b: &mut Bytes<'_>, depth: usize, left: &mut usize) -> Option<Val> {
    b.unicode()?;
    id(b)?;
    let n = b.u32()?;
    let mut out = BTreeMap::new();
    for _ in 0..n {
        let key = id(b)?;
        out.insert(key, value(b, depth + 1, left)?);
    }
    Some(Val::Map(out))
}

fn value(b: &mut Bytes<'_>, depth: usize, left: &mut usize) -> Option<Val> {
    *left = left.checked_sub(1)?;
    if depth > MAX_DEPTH {
        return None;
    }
    Some(match &b.key()? {
        b"Objc" | b"GlbO" => map(b, depth, left)?,
        b"VlLs" => {
            let n = b.u32()?;
            let all = (0..n).map(|_| value(b, depth + 1, left));
            Val::List(all.collect::<Option<_>>()?)
        }
        b"doub" => Val::Num(b.f64()?),
        b"UntF" => {
            b.key()?;
            Val::Num(b.f64()?)
        }
        b"UnFl" => {
            b.key()?;
            let n = b.u32()?;
            let all = (0..n).map(|_| b.f64().map(Val::Num));
            Val::List(all.collect::<Option<_>>()?)
        }
        b"long" => Val::Num(f64::from(b.i32()?)),
        b"comp" => Val::Num(b.len(true)? as f64),
        b"bool" => Val::Bool(b.u8()? != 0),
        b"TEXT" => Val::Text(b.unicode()?),
        b"enum" => {
            id(b)?;
            Val::Word(id(b)?)
        }
        b"tdta" | b"alis" | b"Pth " => {
            let n = b.u32()? as usize;
            Val::Raw(b.take(n)?.to_vec())
        }
        b"type" | b"GlbC" => {
            b.unicode()?;
            id(b)?;
            Val::Other
        }
        b"ObAr" => {
            b.u32()?;
            map(b, depth, left)?
        }
        b"obj " => {
            for _ in 0..b.u32()? {
                reference(b)?;
            }
            Val::Other
        }
        _ => return None,
    })
}

fn reference(b: &mut Bytes<'_>) -> Option<()> {
    let kind = b.key()?;
    if matches!(&kind, b"Idnt" | b"indx") {
        b.u32()?;
        return Some(());
    }
    b.unicode()?;
    id(b)?;
    match &kind {
        b"prop" => {
            id(b)?;
        }
        b"Enmr" => {
            id(b)?;
            id(b)?;
        }
        b"rele" => {
            b.u32()?;
        }
        b"name" => {
            b.unicode()?;
        }
        b"Clss" => {}
        _ => return None,
    }
    Some(())
}

/// What the text engine notes about a text. It looks like the objects of a PDF file.
pub(super) fn engine(data: &[u8]) -> Option<Val> {
    let mut r = Engine { data, at: 0 };
    r.value(0, &mut MAX_VALUES.clone())
}

struct Engine<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Engine<'a> {
    fn space(&mut self) {
        let blank = |b: &u8| b.is_ascii_whitespace() || *b == 0;
        while self.data.get(self.at).is_some_and(blank) {
            self.at += 1;
        }
    }

    fn eat(&mut self, what: &[u8]) -> bool {
        self.space();
        let found = self.data[self.at..].starts_with(what);
        if found {
            self.at += what.len();
        }
        found
    }

    fn word(&mut self) -> &'a [u8] {
        let from = self.at;
        let ends = |b: &u8| b.is_ascii_whitespace() || b"/<>[]()".contains(b) || *b == 0;
        while self.data.get(self.at).is_some_and(|b| !ends(b)) {
            self.at += 1;
        }
        &self.data[from..self.at]
    }

    fn value(&mut self, depth: usize, left: &mut usize) -> Option<Val> {
        *left = left.checked_sub(1)?;
        if depth > MAX_DEPTH {
            return None;
        }
        if self.eat(b"<<") {
            let mut out = BTreeMap::new();
            while !self.eat(b">>") {
                if !self.eat(b"/") {
                    return None;
                }
                let key = String::from_utf8_lossy(self.word()).into_owned();
                out.insert(key, self.value(depth + 1, left)?);
            }
            return Some(Val::Map(out));
        }
        if self.eat(b"[") {
            let mut out = Vec::new();
            while !self.eat(b"]") {
                out.push(self.value(depth + 1, left)?);
            }
            return Some(Val::List(out));
        }
        if self.eat(b"(") {
            let mut raw = Vec::new();
            loop {
                let b = *self.data.get(self.at)?;
                self.at += 1;
                match b {
                    b')' => break,
                    b'\\' => {
                        raw.push(*self.data.get(self.at)?);
                        self.at += 1;
                    }
                    b => raw.push(b),
                }
            }
            return Some(Val::Text(match raw.strip_prefix(&[0xfe, 0xff]) {
                Some(wide) => utf16(wide),
                None => String::from_utf8_lossy(&raw).into_owned(),
            }));
        }
        if self.eat(b"/") {
            return Some(Val::Word(String::from_utf8_lossy(self.word()).into_owned()));
        }
        match self.word() {
            b"" => None,
            b"true" => Some(Val::Bool(true)),
            b"false" => Some(Val::Bool(false)),
            b"null" => Some(Val::Other),
            n => std::str::from_utf8(n).ok()?.parse().ok().map(Val::Num),
        }
    }
}
