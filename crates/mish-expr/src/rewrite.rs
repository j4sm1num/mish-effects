// SPDX-License-Identifier: GPL-3.0-only
//! What an expression is turned into before the engine sees it.
//!
//! Expressions are JavaScript with two habits of their own: `position + [10, 0]` adds up
//! vectors, and the last value that was worked out is the result. The engine knows neither,
//! so the text is read here, `a + b` becomes `__add(a, b)` wherever `a` and `b` may be
//! vectors, and what is the result gets a `return`. Nothing else is touched, no line is added
//! or taken away, and places in the new text can be found in the old one.
//!
//! What cannot be read here is left as it is and run by `eval`, which gives the result of the
//! last statement by itself and reports real mistakes.

use std::collections::BTreeSet;

/// Nesting deeper than this is not looked at.
const MAX_NESTING: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rewritten {
    /// The body of a function.
    pub text: String,
    /// Where in `text` a piece of the old text begins, and where it did there, in bytes.
    places: Vec<(usize, usize)>,
    /// Every name in it that is not after a dot.
    pub names: BTreeSet<String>,
    /// Those that are given a value without being declared.
    pub loose: BTreeSet<String>,
    /// It may give a value to others too, that are not known.
    pub untidy: bool,
}

impl Rewritten {
    /// The place in the old text of a place in the new one.
    pub fn old_place(&self, at: usize) -> usize {
        let i = self.places.partition_point(|p| p.0 <= at);
        let Some(&(new, old)) = i.checked_sub(1).and_then(|i| self.places.get(i)) else {
            return 0;
        };
        let end = self.places.get(i).map_or(usize::MAX, |p| p.1);
        (old + (at - new)).min(end)
    }
}

/// `None` if it is not understood.
pub fn rewrite(source: &str) -> Option<Rewritten> {
    let mut p = Parser {
        src: source,
        tok: Token::default(),
        before: 0,
        edits: Vec::new(),
        results: Vec::new(),
        functions: 0,
        nesting: 0,
        no_in: false,
        names: BTreeSet::new(),
        given: BTreeSet::new(),
        declared: BTreeSet::new(),
        untidy: false,
        blocks: 0,
    };
    p.program().ok()?;
    Some(p.finish())
}

/// It is not understood.
#[derive(Clone, Copy, Debug)]
struct Lost;
type Read<T> = Result<T, Lost>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    #[default]
    End,
    Name,
    Private,
    Number,
    Text,
    Template,
    Sign,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Token {
    pub(crate) kind: Kind,
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// It is on another line than what is before it.
    pub(crate) newline: bool,
}

/// The token at `from`. A `/` is a sign.
pub(crate) fn scan(src: &str, from: usize) -> Option<Token> {
    read_token(src, from).ok()
}

/// What an expression surely gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gives {
    Number,
    Text,
    Unknown,
}

struct Edit {
    /// What is between is replaced.
    from: usize,
    to: usize,
    text: String,
    /// It opens something that goes on to the right: of those at the same place the last one
    /// found is the outermost.
    opens: bool,
}

struct Parser<'a> {
    src: &'a str,
    tok: Token,
    /// Where the token before ended.
    before: usize,
    edits: Vec<Edit>,
    /// Expression statements outside of functions.
    results: Vec<(usize, usize)>,
    functions: usize,
    /// Blocks and loops around, but not functions.
    blocks: usize,
    nesting: usize,
    /// `in` ends an expression: the head of a loop.
    no_in: bool,
    names: BTreeSet<String>,
    given: BTreeSet<String>,
    /// Declared for all of the expression.
    declared: BTreeSet<String>,
    untidy: bool,
}

const SIGNS: &[&str] = &[
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=",
    "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "<<", ">>", "**", "{", "}", "(", ")", "[", "]", ";", ",", "<", ">", "+", "-", "*", "/", "%",
    "&", "|", "^", "!", "~", "?", ":", "=", ".",
];

/// Names that cannot begin an operand.
const RESERVED: &[&str] = &[
    "break",
    "case",
    "catch",
    "const",
    "continue",
    "debugger",
    "default",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "finally",
    "for",
    "if",
    "import",
    "in",
    "instanceof",
    "return",
    "switch",
    "throw",
    "try",
    "var",
    "while",
    "with",
];

fn name_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn name_part(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '\u{200c}' | '\u{200d}')
}

fn line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn read_token(src: &str, from: usize) -> Read<Token> {
    let mut i = from;
    let mut newline = false;
    loop {
        let rest = &src[i..];
        if rest.starts_with("//") {
            i += rest.find(line_end).unwrap_or(rest.len());
        } else if let Some(inside) = rest.strip_prefix("/*") {
            let n = inside.find("*/").ok_or(Lost)?;
            newline |= inside[..n].contains(line_end);
            i += n + 4;
        } else {
            match rest.chars().next() {
                Some(c) if c.is_whitespace() || c == '\u{feff}' || line_end(c) => {
                    newline |= line_end(c);
                    i += c.len_utf8();
                }
                _ => break,
            }
        }
    }
    let rest = &src[i..];
    let run = |s: &str, f: fn(char) -> bool| s.find(|c| !f(c)).unwrap_or(s.len());
    let (kind, len) = match rest.chars().next() {
        None => (Kind::End, 0),
        Some(c) if name_start(c) => (Kind::Name, run(rest, name_part)),
        Some('#') => (Kind::Private, 1 + run(&rest[1..], name_part)),
        Some(c) if c.is_ascii_digit() => (Kind::Number, number(rest)),
        Some('.') if rest[1..].starts_with(|c: char| c.is_ascii_digit()) => {
            (Kind::Number, number(rest))
        }
        Some(q @ ('"' | '\'')) => (Kind::Text, quoted(rest, q)?),
        Some('`') => (Kind::Template, 1),
        Some(_) => {
            let sign = SIGNS.iter().find(|s| rest.starts_with(**s)).ok_or(Lost)?;
            // `a?.5:1` is a choice.
            let choice = *sign == "?." && rest[2..].starts_with(|c: char| c.is_ascii_digit());
            (Kind::Sign, if choice { 1 } else { sign.len() })
        }
    };
    Ok(Token {
        kind,
        start: i,
        end: i + len,
        newline,
    })
}

impl<'a> Parser<'a> {
    fn at(&self, i: usize) -> Option<char> {
        self.src.get(i..)?.chars().next()
    }

    /// Reads the token at `from`. A `/` is a sign; where an operand is expected
    /// [`Parser::operand`] reads it again.
    fn scan(&self, from: usize) -> Read<Token> {
        read_token(self.src, from)
    }

    fn next(&mut self) -> Read<()> {
        self.before = self.tok.end;
        self.tok = self.scan(self.tok.end)?;
        Ok(())
    }

    fn text(&self) -> &'a str {
        &self.src[self.tok.start..self.tok.end]
    }

    fn is(&self, sign: &str) -> bool {
        self.tok.kind == Kind::Sign && self.text() == sign
    }

    fn word(&self, w: &str) -> bool {
        self.tok.kind == Kind::Name && self.text() == w
    }

    fn eat(&mut self, sign: &str) -> Read<bool> {
        let yes = self.is(sign);
        if yes {
            self.next()?;
        }
        Ok(yes)
    }

    fn eat_word(&mut self, w: &str) -> Read<bool> {
        let yes = self.word(w);
        if yes {
            self.next()?;
        }
        Ok(yes)
    }

    fn need(&mut self, sign: &str) -> Read<()> {
        if self.eat(sign)? { Ok(()) } else { Err(Lost) }
    }

    fn name(&mut self) -> Read<&'a str> {
        let t = self.text();
        if self.tok.kind != Kind::Name || RESERVED.contains(&t) {
            return Err(Lost);
        }
        self.names.insert(t.to_owned());
        self.next()?;
        Ok(t)
    }

    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Read<T>) -> Read<T> {
        if self.nesting >= MAX_NESTING {
            return Err(Lost);
        }
        self.nesting += 1;
        let r = f(self);
        self.nesting -= 1;
        r
    }

    fn open(&mut self, at: usize, text: impl Into<String>) {
        self.edits.push(Edit {
            from: at,
            to: at,
            text: text.into(),
            opens: true,
        });
    }

    fn close(&mut self, at: usize, text: impl Into<String>) {
        self.edits.push(Edit {
            from: at,
            to: at,
            text: text.into(),
            opens: false,
        });
    }

    /// What begins with `tok` is given a value.
    fn given_by(&mut self, tok: Token) {
        if tok.kind == Kind::Name {
            let name = &self.src[tok.start..tok.end];
            self.given.insert(name.to_owned());
        } else {
            self.untidy = true;
        }
    }

    fn replace(&mut self, tok: Token, text: impl Into<String>) {
        self.edits.push(Edit {
            from: tok.start,
            to: tok.end,
            text: text.into(),
            opens: false,
        });
    }

    fn program(&mut self) -> Read<()> {
        self.tok = self.scan(0)?;
        let mut last = None;
        while self.tok.kind != Kind::End {
            let (n, start) = (self.results.len(), self.tok.start);
            self.statement()?;
            last = self.results.get(n).copied().filter(|r| r.0 == start);
        }
        match last {
            Some((from, to)) => {
                self.open(from, "return (");
                self.close(to, ")");
            }
            // It ends with a choice or a loop: whatever was the last one.
            None => {
                for (from, to) in std::mem::take(&mut self.results) {
                    self.open(from, "__r = (");
                    self.close(to, ")");
                }
                let end = self.src.len();
                if end > 0 {
                    self.open(0, "let __r; ");
                }
                // On a line of its own, for the last one may be a comment.
                let result = if end > 0 { "__r" } else { "undefined" };
                self.close(end, format!("\nreturn {result}"));
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Rewritten {
        let mut order: Vec<usize> = (0..self.edits.len()).collect();
        order.sort_by_key(|&i| {
            let e = &self.edits[i];
            let turn = if e.opens { -(i as i64) } else { i as i64 };
            (e.from, e.opens, turn)
        });
        let mut out = Rewritten {
            names: std::mem::take(&mut self.names),
            loose: self.given.difference(&self.declared).cloned().collect(),
            untidy: self.untidy,
            ..Rewritten::default()
        };
        let mut at = 0;
        for i in order {
            let e = &self.edits[i];
            if e.from > at || out.places.is_empty() {
                out.places.push((out.text.len(), at));
                out.text.push_str(&self.src[at..e.from]);
            }
            out.places.push((out.text.len(), e.from));
            out.text.push_str(&e.text);
            at = e.to;
        }
        out.places.push((out.text.len(), at));
        out.text.push_str(&self.src[at..]);
        out
    }

    /// The end of a statement: a semicolon, or where one may be left out.
    fn end_statement(&mut self) -> Read<()> {
        if self.eat(";")? || self.is("}") || self.tok.kind == Kind::End || self.tok.newline {
            Ok(())
        } else {
            Err(Lost)
        }
    }

    fn block(&mut self) -> Read<()> {
        self.need("{")?;
        self.blocks += 1;
        while !self.is("}") {
            if self.tok.kind == Kind::End {
                return Err(Lost);
            }
            self.statement()?;
        }
        self.blocks -= 1;
        self.next()
    }

    fn condition(&mut self) -> Read<()> {
        self.need("(")?;
        self.expression()?;
        self.need(")")
    }

    fn statement(&mut self) -> Read<()> {
        self.deeper(Self::statement_here)
    }

    fn statement_here(&mut self) -> Read<()> {
        if self.is("{") {
            return self.block();
        }
        if self.eat(";")? {
            return Ok(());
        }
        let follows = self.scan(self.tok.end)?;
        let after = &self.src[follows.start..follows.end];
        let word = if self.tok.kind == Kind::Name {
            self.text()
        } else {
            ""
        };
        match word {
            "var" | "const" => {
                // A `var` is there everywhere, whatever block it is in.
                let inside = if word == "var" { 0 } else { self.blocks };
                let outside = std::mem::replace(&mut self.blocks, inside);
                self.next()?;
                self.declarations()?;
                self.blocks = outside;
                self.end_statement()
            }
            "let" if follows.kind == Kind::Name || matches!(after, "[" | "{") => {
                self.next()?;
                self.declarations()?;
                self.end_statement()
            }
            "function" => {
                self.next()?;
                self.eat("*")?;
                let name = self.name()?;
                self.declare(name);
                self.function()
            }
            "async" if after == "function" && !follows.newline => {
                self.next()?;
                self.next()?;
                self.eat("*")?;
                let name = self.name()?;
                self.declare(name);
                self.function()
            }
            "class" => {
                self.next()?;
                let name = self.name()?;
                self.declare(name);
                self.class()
            }
            "if" => {
                self.next()?;
                self.condition()?;
                self.statement()?;
                if self.eat_word("else")? {
                    self.statement()?;
                }
                Ok(())
            }
            "while" => {
                self.next()?;
                self.condition()?;
                self.statement()
            }
            "do" => {
                self.next()?;
                self.statement()?;
                if !self.eat_word("while")? {
                    return Err(Lost);
                }
                self.condition()?;
                self.eat(";")?;
                Ok(())
            }
            "for" => {
                self.blocks += 1;
                let r = self.for_loop();
                self.blocks -= 1;
                r
            }
            "try" => {
                self.next()?;
                self.block()?;
                if self.eat_word("catch")? {
                    if self.eat("(")? {
                        self.binding()?;
                        self.need(")")?;
                    }
                    self.block()?;
                }
                if self.eat_word("finally")? {
                    self.block()?;
                }
                Ok(())
            }
            "switch" => {
                self.next()?;
                self.condition()?;
                self.need("{")?;
                while !self.eat("}")? {
                    if self.eat_word("case")? {
                        self.expression()?;
                        self.need(":")?;
                    } else if self.eat_word("default")? {
                        self.need(":")?;
                    } else {
                        self.statement()?;
                    }
                }
                Ok(())
            }
            "return" | "throw" => {
                self.next()?;
                let none = self.is(";") || self.is("}") || self.tok.kind == Kind::End;
                if !none && !self.tok.newline {
                    self.expression()?;
                }
                self.end_statement()
            }
            "break" | "continue" => {
                self.next()?;
                if self.tok.kind == Kind::Name && !self.tok.newline {
                    self.next()?;
                }
                self.end_statement()
            }
            "debugger" => {
                self.next()?;
                self.end_statement()
            }
            // With it nobody can say what a name is; the others are not for expressions.
            "with" | "import" | "export" => Err(Lost),
            w if !w.is_empty() && after == ":" => {
                self.name()?;
                self.next()?;
                self.statement()
            }
            _ => {
                let from = self.tok.start;
                self.expression()?;
                if self.functions == 0 {
                    self.results.push((from, self.before));
                }
                self.end_statement()
            }
        }
    }

    fn declarations(&mut self) -> Read<()> {
        loop {
            self.binding()?;
            if self.eat("=")? {
                self.assignment()?;
            }
            if !self.eat(",")? {
                return Ok(());
            }
        }
    }

    /// A name, or a pattern of them.
    fn binding(&mut self) -> Read<()> {
        self.deeper(Self::binding_here)
    }

    fn binding_here(&mut self) -> Read<()> {
        if self.eat("[")? {
            while !self.eat("]")? {
                if self.eat(",")? {
                    continue;
                }
                self.eat("...")?;
                self.binding_or_default()?;
                if !self.is("]") {
                    self.need(",")?;
                }
            }
            return Ok(());
        }
        if self.eat("{")? {
            while !self.eat("}")? {
                if self.eat("...")? {
                    let name = self.name()?;
                    self.declare(name);
                } else {
                    let name = self.text();
                    let plain = self.tok.kind == Kind::Name;
                    self.key()?;
                    if self.eat(":")? {
                        self.binding_or_default()?;
                    } else if !plain {
                        return Err(Lost);
                    } else {
                        self.names.insert(name.to_owned());
                        self.declare(name);
                        if self.eat("=")? {
                            self.assignment()?;
                        }
                    }
                }
                if !self.is("}") {
                    self.need(",")?;
                }
            }
            return Ok(());
        }
        let name = self.name()?;
        self.declare(name);
        Ok(())
    }

    fn declare(&mut self, name: &str) {
        if self.functions == 0 && self.blocks == 0 {
            self.declared.insert(name.to_owned());
        }
    }

    fn binding_or_default(&mut self) -> Read<()> {
        self.binding()?;
        if self.eat("=")? {
            self.assignment()?;
        }
        Ok(())
    }

    fn for_loop(&mut self) -> Read<()> {
        self.next()?;
        self.need("(")?;
        let head = |p: &mut Self| -> Read<()> {
            if p.is(";") {
                return Ok(());
            }
            let outside = std::mem::replace(&mut p.no_in, true);
            let declared = ["var", "let", "const"].iter().any(|w| p.word(w));
            let r = if declared {
                p.next().and_then(|()| p.declarations())
            } else {
                // It is given a value if this is `for (x of y)`.
                p.given_by(p.tok);
                p.expression().map(|_| ())
            };
            p.no_in = outside;
            r
        };
        head(self)?;
        if self.eat_word("of")? || self.eat_word("in")? {
            self.expression()?;
        } else {
            self.need(";")?;
            if !self.is(";") {
                self.expression()?;
            }
            self.need(";")?;
            if !self.is(")") {
                self.expression()?;
            }
        }
        self.need(")")?;
        self.statement()
    }

    /// The parameters and the body.
    fn function(&mut self) -> Read<()> {
        self.need("(")?;
        self.functions += 1;
        while !self.is(")") {
            self.eat("...")?;
            self.binding_or_default()?;
            if !self.is(")") {
                self.need(",")?;
            }
        }
        self.next()?;
        let outside = std::mem::replace(&mut self.no_in, false);
        self.block()?;
        self.no_in = outside;
        self.functions -= 1;
        Ok(())
    }

    fn class(&mut self) -> Read<()> {
        if self.eat_word("extends")? {
            self.unary()?;
        }
        self.need("{")?;
        self.functions += 1;
        while !self.eat("}")? {
            if self.eat(";")? {
                continue;
            }
            for w in ["static", "async", "get", "set"] {
                let next = self.scan(self.tok.end)?;
                let sign = &self.src[next.start..next.end];
                if self.word(w) && !matches!(sign, "(" | "=" | ";" | "}") {
                    self.next()?;
                }
            }
            if self.is("{") {
                self.block()?;
                continue;
            }
            self.eat("*")?;
            self.key()?;
            if self.is("(") {
                self.function()?;
                continue;
            }
            if self.eat("=")? {
                self.assignment()?;
            }
            self.end_statement()?;
        }
        self.functions -= 1;
        Ok(())
    }

    /// The name of a member.
    fn key(&mut self) -> Read<()> {
        if self.eat("[")? {
            self.assignment()?;
            return self.need("]");
        }
        match self.tok.kind {
            Kind::Name | Kind::Private | Kind::Number | Kind::Text => self.next(),
            _ => Err(Lost),
        }
    }

    fn expression(&mut self) -> Read<Gives> {
        let mut g = self.assignment()?;
        while self.eat(",")? {
            g = self.assignment()?;
        }
        Ok(g)
    }

    /// Whether a `(` here opens the parameters of an arrow function.
    fn arrow_ahead(&self) -> bool {
        let mut p = Token {
            end: self.tok.end,
            ..self.tok
        };
        let mut depth = 1;
        while depth > 0 {
            let Ok(t) = self.scan(p.end) else {
                return false;
            };
            match &self.src[t.start..t.end] {
                "(" | "[" | "{" if t.kind == Kind::Sign => depth += 1,
                ")" | "]" | "}" if t.kind == Kind::Sign => depth -= 1,
                _ if t.kind == Kind::End => return false,
                _ => {}
            }
            p = t;
        }
        self.scan(p.end)
            .is_ok_and(|t| &self.src[t.start..t.end] == "=>" && !t.newline)
    }

    fn arrow_body(&mut self) -> Read<Gives> {
        self.need("=>")?;
        self.functions += 1;
        if self.is("{") {
            let outside = std::mem::replace(&mut self.no_in, false);
            self.block()?;
            self.no_in = outside;
        } else {
            self.assignment()?;
        }
        self.functions -= 1;
        Ok(Gives::Unknown)
    }

    fn assignment(&mut self) -> Read<Gives> {
        self.deeper(Self::assignment_here)
    }

    fn assignment_here(&mut self) -> Read<Gives> {
        if self.word("yield") {
            return Err(Lost);
        }
        if self.word("async") {
            let next = self.scan(self.tok.end)?;
            let sign = &self.src[next.start..next.end];
            if !next.newline && (next.kind == Kind::Name || sign == "(") && sign != "in" {
                self.next()?;
                if self.eat_word("function")? {
                    self.eat("*")?;
                    if self.tok.kind == Kind::Name {
                        self.name()?;
                    }
                    self.function()?;
                    return Ok(Gives::Unknown);
                }
            }
        }
        if self.is("(") && self.arrow_ahead() {
            self.next()?;
            while !self.is(")") {
                self.eat("...")?;
                self.binding_or_default()?;
                if !self.is(")") {
                    self.need(",")?;
                }
            }
            self.next()?;
            return self.arrow_body();
        }
        if self.tok.kind == Kind::Name {
            let next = self.scan(self.tok.end)?;
            if &self.src[next.start..next.end] == "=>" {
                self.name()?;
                return self.arrow_body();
            }
        }
        let start = self.tok;
        let g = self.binary(0)?;
        if self.eat("?")? {
            let outside = std::mem::replace(&mut self.no_in, false);
            let a = self.assignment()?;
            self.no_in = outside;
            self.need(":")?;
            let b = self.assignment()?;
            return Ok(if a == b { a } else { Gives::Unknown });
        }
        if self.tok.kind != Kind::Sign {
            return Ok(g);
        }
        let sign = self.tok;
        // Just a name, or something longer.
        let name = start.kind == Kind::Name && start.end == self.before;
        if sign.end > sign.start
            && self.text().ends_with('=')
            && self.strength() == 0
            && (name || start.kind != Kind::Name)
        {
            self.given_by(start);
        }
        match self.text() {
            "=" | "**=" | "<<=" | ">>=" | ">>>=" | "&=" | "|=" | "^=" | "&&=" | "||=" | "??=" => {
                self.next()?;
                self.assignment()
            }
            "+=" | "-=" | "*=" | "/=" | "%=" => {
                let f = function_of(self.text());
                self.next()?;
                // Only a name can be read twice without harm.
                if name {
                    let name = &self.src[start.start..start.end];
                    self.replace(sign, format!("= {f}({name},"));
                    self.assignment()?;
                    self.close(self.before, ")");
                } else {
                    self.assignment()?;
                }
                Ok(Gives::Unknown)
            }
            _ => Ok(g),
        }
    }

    /// How strongly the sign here binds, 0 if it joins nothing.
    fn strength(&self) -> u8 {
        match self.tok.kind {
            Kind::Name => match self.text() {
                "instanceof" => 7,
                "in" if !self.no_in => 7,
                _ => 0,
            },
            Kind::Sign => match self.text() {
                "||" | "??" => 1,
                "&&" => 2,
                "|" => 3,
                "^" => 4,
                "&" => 5,
                "==" | "!=" | "===" | "!==" => 6,
                "<" | ">" | "<=" | ">=" => 7,
                "<<" | ">>" | ">>>" => 8,
                "+" | "-" => 9,
                "*" | "/" | "%" => 10,
                "**" => 11,
                _ => 0,
            },
            _ => 0,
        }
    }

    fn binary(&mut self, least: u8) -> Read<Gives> {
        self.deeper(|p| p.binary_here(least))
    }

    fn binary_here(&mut self, least: u8) -> Read<Gives> {
        let from = self.tok.start;
        let mut left = self.unary()?;
        loop {
            let s = self.strength();
            if s == 0 || s < least {
                return Ok(left);
            }
            let sign = self.tok;
            let text = self.text();
            self.next()?;
            // `**` joins from the right.
            let right = self.binary(if s == 11 { 11 } else { s + 1 })?;
            left = match text {
                "+" if left == Gives::Text || right == Gives::Text => Gives::Text,
                "+" | "-" | "*" | "/" | "%" => {
                    if left == Gives::Number && right == Gives::Number {
                        Gives::Number
                    } else {
                        self.open(from, format!("{}(", function_of(text)));
                        self.replace(sign, ",");
                        self.close(self.before, ")");
                        Gives::Unknown
                    }
                }
                "**" | "|" | "^" | "&" | "<<" | ">>" | ">>>" => Gives::Number,
                _ => Gives::Unknown,
            };
        }
    }

    fn unary(&mut self) -> Read<Gives> {
        self.deeper(Self::unary_here)
    }

    fn unary_here(&mut self) -> Read<Gives> {
        let sign = self.tok;
        if sign.kind == Kind::Sign {
            match self.text() {
                "-" => {
                    self.next()?;
                    let g = self.unary()?;
                    if g != Gives::Number {
                        // Before what is closed: they are in the same place as an operand's.
                        self.edits.push(Edit {
                            from: sign.start,
                            to: sign.end,
                            text: "__neg(".to_owned(),
                            opens: true,
                        });
                        self.close(self.before, ")");
                    }
                    return Ok(g);
                }
                "+" | "~" | "++" | "--" => {
                    let step = sign.end - sign.start == 2;
                    self.next()?;
                    if step {
                        self.given_by(self.tok);
                    }
                    self.unary()?;
                    return Ok(Gives::Number);
                }
                "!" => {
                    self.next()?;
                    self.unary()?;
                    return Ok(Gives::Unknown);
                }
                _ => {}
            }
        }
        if ["typeof", "void", "delete", "await"]
            .iter()
            .any(|w| self.word(w))
        {
            self.next()?;
            self.unary()?;
            return Ok(Gives::Unknown);
        }
        let start = self.tok;
        let g = self.operand()?;
        if (self.is("++") || self.is("--")) && !self.tok.newline {
            if start.end == self.before {
                self.given_by(start);
            }
            self.next()?;
            return Ok(Gives::Number);
        }
        Ok(g)
    }

    fn arguments(&mut self) -> Read<()> {
        self.need("(")?;
        let outside = std::mem::replace(&mut self.no_in, false);
        while !self.is(")") {
            self.eat("...")?;
            self.assignment()?;
            if !self.is(")") {
                self.need(",")?;
            }
        }
        self.no_in = outside;
        self.next()
    }

    /// From the `` ` `` to the one that ends it, with the expressions in it.
    fn template(&mut self) -> Read<()> {
        let mut i = self.tok.start + 1;
        loop {
            match self.at(i).ok_or(Lost)? {
                '`' => break,
                '\\' => i += 1 + self.at(i + 1).ok_or(Lost)?.len_utf8(),
                '$' if self.at(i + 1) == Some('{') => {
                    self.tok = self.scan(i + 2)?;
                    let outside = std::mem::replace(&mut self.no_in, false);
                    self.expression()?;
                    self.no_in = outside;
                    if !self.is("}") {
                        return Err(Lost);
                    }
                    i = self.tok.end;
                }
                c => i += c.len_utf8(),
            }
        }
        self.tok.end = i + 1;
        self.next()
    }

    fn regex(&mut self) -> Read<()> {
        let from = self.tok.start;
        let (mut i, mut class) = (from + 1, false);
        loop {
            let c = self.at(i).filter(|c| !line_end(*c)).ok_or(Lost)?;
            i += c.len_utf8();
            match c {
                '\\' => i += self.at(i).ok_or(Lost)?.len_utf8(),
                '[' => class = true,
                ']' => class = false,
                '/' if !class => break,
                _ => {}
            }
        }
        while let Some(c) = self.at(i).filter(|c| name_part(*c)) {
            i += c.len_utf8();
        }
        self.tok.end = i;
        self.next()
    }

    fn operand(&mut self) -> Read<Gives> {
        let mut gives = Gives::Unknown;
        let mut math = false;
        match self.tok.kind {
            Kind::Number => {
                gives = Gives::Number;
                self.next()?;
            }
            Kind::Text => {
                gives = Gives::Text;
                self.next()?;
            }
            Kind::Template => {
                gives = Gives::Text;
                self.template()?;
            }
            Kind::Name => match self.text() {
                "function" => {
                    self.next()?;
                    self.eat("*")?;
                    if self.tok.kind == Kind::Name {
                        self.name()?;
                    }
                    self.function()?;
                }
                "class" => {
                    self.next()?;
                    if self.tok.kind == Kind::Name && !self.word("extends") {
                        self.name()?;
                    }
                    self.class()?;
                }
                "new" => {
                    self.next()?;
                    if self.eat(".")? {
                        self.next()?;
                    } else {
                        // Its arguments are read as those of a call.
                        self.unary()?;
                    }
                }
                w => {
                    math = w == "Math";
                    self.name()?;
                }
            },
            Kind::Sign => match self.text() {
                "(" => {
                    self.next()?;
                    let outside = std::mem::replace(&mut self.no_in, false);
                    gives = self.expression()?;
                    self.no_in = outside;
                    self.need(")")?;
                }
                "[" => {
                    self.next()?;
                    let outside = std::mem::replace(&mut self.no_in, false);
                    while !self.eat("]")? {
                        if self.eat(",")? {
                            continue;
                        }
                        self.eat("...")?;
                        self.assignment()?;
                        if !self.is("]") {
                            self.need(",")?;
                        }
                    }
                    self.no_in = outside;
                }
                "{" => self.object()?,
                "/" | "/=" => self.regex()?,
                _ => return Err(Lost),
            },
            Kind::End | Kind::Private => return Err(Lost),
        }
        loop {
            if self.tok.kind == Kind::Template {
                self.template()?;
                gives = Gives::Unknown;
                continue;
            }
            if self.tok.kind != Kind::Sign {
                return Ok(gives);
            }
            match self.text() {
                "." => {
                    self.next()?;
                    gives = if self.word("length") {
                        Gives::Number
                    } else {
                        Gives::Unknown
                    };
                    if !matches!(self.tok.kind, Kind::Name | Kind::Private) {
                        return Err(Lost);
                    }
                    self.next()?;
                    if math {
                        // All there is in it are numbers, and functions that give them.
                        gives = Gives::Number;
                        if self.is("(") {
                            self.arguments()?;
                        }
                        math = false;
                    }
                    continue;
                }
                "?." => {
                    self.next()?;
                    match self.tok.kind {
                        Kind::Name | Kind::Private => self.next()?,
                        _ if self.is("(") || self.is("[") => {}
                        _ => return Err(Lost),
                    }
                }
                "[" => {
                    self.next()?;
                    let outside = std::mem::replace(&mut self.no_in, false);
                    self.expression()?;
                    self.no_in = outside;
                    self.need("]")?;
                }
                "(" => self.arguments()?,
                _ => return Ok(gives),
            }
            gives = Gives::Unknown;
            math = false;
        }
    }

    fn object(&mut self) -> Read<()> {
        self.need("{")?;
        let outside = std::mem::replace(&mut self.no_in, false);
        while !self.eat("}")? {
            if self.eat("...")? {
                self.assignment()?;
            } else {
                for w in ["async", "get", "set"] {
                    let next = self.scan(self.tok.end)?;
                    let sign = &self.src[next.start..next.end];
                    if self.word(w) && !matches!(sign, "(" | ":" | "," | "}" | "=") {
                        self.next()?;
                    }
                }
                self.eat("*")?;
                let plain = self.tok.kind == Kind::Name;
                let text = self.text();
                self.key()?;
                if self.is("(") {
                    self.function()?;
                } else if self.eat(":")? {
                    self.assignment()?;
                } else if plain {
                    self.names.insert(text.to_owned());
                    // As in `({a = 1} = b)`.
                    if self.eat("=")? {
                        self.assignment()?;
                    }
                } else {
                    return Err(Lost);
                }
            }
            if !self.is("}") {
                self.need(",")?;
            }
        }
        self.no_in = outside;
        Ok(())
    }
}

fn function_of(sign: &str) -> &'static str {
    match sign.as_bytes().first() {
        Some(b'+') => "__add",
        Some(b'-') => "__sub",
        Some(b'*') => "__mul",
        Some(b'/') => "__div",
        _ => "__mod",
    }
}

/// How long the number at the start of `s` is.
fn number(s: &str) -> usize {
    let b = s.as_bytes();
    let radix = matches!(b, [b'0', b'x' | b'X' | b'o' | b'O' | b'b' | b'B', ..]);
    let mut dot = false;
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        let exponent = !radix && i > 0 && matches!(b[i - 1], b'e' | b'E');
        let part = c.is_ascii_alphanumeric()
            || c == b'_'
            || (c == b'.' && !dot && !radix)
            || (exponent && matches!(c, b'+' | b'-'));
        if !part {
            break;
        }
        dot |= c == b'.' || matches!(c, b'e' | b'E');
        i += 1;
    }
    i
}

/// How long the text in quotes at the start of `s` is.
fn quoted(s: &str, quote: char) -> Read<usize> {
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\n' | '\r' => return Err(Lost),
            c if c == quote => return Ok(i + 1),
            _ => {}
        }
    }
    Err(Lost)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(s: &str) -> String {
        rewrite(s).unwrap_or_else(|| panic!("{s}")).text
    }

    #[test]
    fn arithmetic_becomes_calls_where_there_may_be_vectors() {
        for (old, new) in [
            ("2 * 3 + 1", "return (2 * 3 + 1)"),
            ("a + b", "return (__add(a , b))"),
            ("a + b * c", "return (__add(a , __mul(b , c)))"),
            ("(a - 1) * -b", "return (__mul((__sub(a , 1)) , __neg(b)))"),
            ("a + b - c", "return (__sub(__add(a , b) , c))"),
            ("'n ' + a", "return ('n ' + a)"),
            ("Math.sin(a * 2) * 3", "return (Math.sin(__mul(a , 2)) * 3)"),
            ("-1 - -a[0]", "return (__sub(-1 , __neg(a[0])))"),
            ("a.b += 1; x += y", "a.b += 1; return (x = __add(x, y))"),
            ("`${a + 1}`", "return (`${__add(a , 1)}`)"),
            ("a < b / 2", "return (a < __div(b , 2))"),
        ] {
            assert_eq!(now(old), new);
        }
    }

    #[test]
    fn the_last_value_is_the_result() {
        for (old, new) in [
            ("x = 5\n[x, x]", "return (x = 5\n[x, x])"),
            (
                "var x = 5\n-x;",
                "let __r; var x = __sub(5\n,x);\nreturn __r",
            ),
            ("a; // b", "return (a); // b"),
            ("a /* ;b */", "return (a) /* ;b */"),
            (
                "if (a) 1; else { 2 }",
                "let __r; if (a) __r = (1); else { __r = (2) }\nreturn __r",
            ),
            (
                "function f(x) { x + 1; return x }\nf(2)",
                "function f(x) { __add(x , 1); return x }\nreturn (f(2))",
            ),
            ("var a = 1;", "let __r; var a = 1;\nreturn __r"),
            ("", "\nreturn undefined"),
        ] {
            assert_eq!(now(old), new);
        }
    }

    #[test]
    fn everyday_javascript_is_read() {
        for s in [
            "for (var i = 0; i < 3; i++) { a[i] = i } a",
            "for (const k in o) x += k; for (let [a, b] of c) {} x",
            "while (true) { if (x-- < 0) break; continue } x",
            "do x++; while (x < 5) x",
            "try { f() } catch (e) { 0 } finally { g() }",
            "try { f() } catch { 0 }",
            "switch (a) { case 1: 5; break; default: 7 }",
            "const {a, b: [c = 1], ...d} = o; c",
            "const f = (a, {b} = {}, ...c) => a + b; f(1)",
            "x => ({y: x})",
            "s.replace(/[/]\\/(\\d+)/gi, '$1') / 2 / 3",
            "a ? .5 : b?.c?.[1]",
            "a?.5:1",
            "new Date(2020, 1).getTime() + 1",
            "class A extends B { static x = 1; #y; get z() { return 1 } constructor() { super() } }",
            "({a, b() {}, get c() { return 1 }, ['d']: 2, 'e': 3, async f() {}, ...g})",
            "a\n++b\nc",
            "outer: for (;;) { break outer }",
            "0x1F + 1e-5 + 1_000 + .5e+3 + 5..toFixed(1)",
            "`a${b ? `c${d}` : '}'}e` + 1",
            "[a, b] = [b, a]; a",
            "async () => { await x }",
            "x = function () { return 1 }",
            "'\\u{44f} \\' ' + \"\\\"\"",
            "typeof a === 'number' && !(b instanceof C) || 'x' in d",
        ] {
            assert!(rewrite(s).is_some(), "{s}");
        }
        for s in [
            "(",
            "a b",
            "1 +",
            "'a",
            "`${a",
            "with (a) b",
            "if a",
            "/a",
            "}",
            "a..b",
        ] {
            assert!(rewrite(s).is_none(), "{s}");
        }
    }

    #[test]
    fn what_is_not_declared_is_known() {
        for (s, loose, untidy) in [
            ("x = 1; y += x; z++; --w", "w x y z", false),
            (
                "var x = 1; let y; const {z, a: [w]} = x; x = y = z = w",
                "",
                false,
            ),
            ("function x() { y = 1 } class z {} x = z = 1", "y", false),
            ("if (a) { var x; let y } x = y = 1", "y", false),
            (
                "for (let i = 0; i < 3; i++) {} for (k in o) {} a.b = 1",
                "i k",
                false,
            ),
            ("[x, y] = [y, x]", "", true),
            ("a == b", "", false),
        ] {
            let r = rewrite(s).expect(s);
            let names: Vec<_> = r.loose.iter().map(String::as_str).collect();
            assert_eq!((names.join(" ").as_str(), r.untidy), (loose, untidy), "{s}");
        }
    }

    #[test]
    fn places_are_found_again() {
        let old = "var a = [1];\nb * 2 + foo(a);";
        let r = rewrite(old).expect("read");
        for (w, _) in old.match_indices("foo").chain(old.match_indices("var")) {
            let at = r.text.find(&old[w..w + 3]).expect("there");
            assert_eq!(r.old_place(at), w);
        }
        assert!(r.old_place(10_000) >= old.len());
        assert!(r.names.contains("foo") && !r.names.contains("var"));
    }

    #[test]
    fn nothing_makes_it_fail() {
        for s in [
            "(".repeat(100_000),
            "[".repeat(5000),
            "a+".repeat(50_000) + "a",
            "`${".repeat(3000),
            "-".repeat(9999),
            "a=>".repeat(9999),
            "if(a)".repeat(9999),
            "\u{2028}/*\u{44f}".to_owned(),
            "\\".to_owned(),
            "'\\".to_owned(),
            "`\\".to_owned(),
            "/\\".to_owned(),
        ] {
            let _ = rewrite(&s);
        }
        // Whatever it is cut to.
        let all = "x = `a${b}`; /[/]я/.test('я\\'') ? {a: 1} : (c, d) => -c ** 2 // я";
        for (i, _) in all.char_indices() {
            for (j, _) in all.char_indices().filter(|(j, _)| *j >= i) {
                if let Some(r) = rewrite(&all[i..j]) {
                    r.old_place(r.text.len());
                }
            }
        }
    }
}
