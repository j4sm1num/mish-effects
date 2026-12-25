// SPDX-License-Identifier: GPL-3.0-only
//! The fast path: common forms of expressions, worked out without the engine.
//!
//! What is read here is a small part of JavaScript: numbers and vectors, names of ours,
//! variables and `if`. A text with anything else in it has no [`Program`], and a program that
//! comes upon something unusual while it runs gives up. In both cases the engine runs the
//! text as if nothing had been tried, so every error and every oddity of the language is
//! still its own. NOTE: whatever is worked out here has to be the same to the last bit; the
//! test `both_ways_give_the_same` compares the two.

use crate::engine::{
    State, Which, back, effect_of, looped_of, param_of, size_of, time_of, wiggled,
};
use crate::motion::{self, LoopKind};
use crate::rewrite::{Kind, Token, scan};
use mish_anim::transform::{IDENTITY, Mat4, Transform};
use mish_core::layer::{AutoOrient, props};
use mish_core::{Time, Value};
use std::collections::HashSet;

/// Deeper than this the engine takes over, both in a text and from property to property.
const MAX_NESTING: usize = 60;
/// Steps for one value with all it asks for: far below the limit of time.
const FUEL: usize = 50_000;

/// Up to four numbers.
#[derive(Clone, Copy, Debug)]
struct List {
    n: usize,
    v: [f64; 4],
}

impl List {
    fn new(all: &[f64]) -> Option<List> {
        let mut v = [0.0; 4];
        v.get_mut(..all.len())?.copy_from_slice(all);
        (!all.is_empty()).then_some(List { n: all.len(), v })
    }

    fn all(&self) -> &[f64] {
        &self.v[..self.n]
    }

    fn map(self, f: impl Fn(usize, f64) -> f64) -> List {
        let mut v = self.v;
        for (i, x) in v.iter_mut().enumerate().take(self.n) {
            *x = f(i, *x);
        }
        List { v, ..self }
    }
}

#[derive(Clone, Copy, Debug)]
enum V<'p> {
    Num(f64),
    Bool(bool),
    List(List),
    Text(&'p str),
    /// A property: its value is asked for where it is needed.
    Prop(usize),
    Layer(usize),
    Transform(usize),
    Comp(usize),
    /// A layer and the place of an effect in it.
    Effect(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

impl Op {
    fn of(self, a: f64, b: f64) -> f64 {
        match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => a / b,
            Op::Mod => a % b,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Test {
    Less,
    More,
    LessEqual,
    MoreEqual,
    Equal,
    Other,
}

#[derive(Clone, Copy, Debug)]
enum Curve {
    Linear,
    Ease,
    In,
    Out,
}

/// What is called by its name alone.
#[derive(Clone, Copy, Debug)]
enum Call {
    Between(Curve),
    Clamp,
    Length,
    Normalize,
    Plain(Op),
    Radians,
    Degrees,
    Random,
    SeedRandom,
    Noise,
    Posterize,
    Comp,
}

#[derive(Clone, Copy, Debug)]
enum Sum {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sqrt,
    Abs,
    Floor,
    Ceil,
    Round,
    Trunc,
    Min,
    Max,
    Pow,
    Exp,
    Log,
}

/// What comes after a dot.
#[derive(Clone, Copy, Debug)]
enum Member {
    /// A property of the transform.
    Transform(&'static str),
    Group,
    Index,
    Width,
    Height,
    InPoint,
    OutPoint,
    StartTime,
    Duration,
    FrameDuration,
    NumLayers,
    Value,
    NumKeys,
    Layer,
    Effect,
    ValueAtTime,
    Wiggle,
    /// After the last key or before the first, and whether how much is a time.
    Loop(bool, bool),
    /// From the layer to the composition, or back.
    Space(bool),
}

#[derive(Debug)]
enum Node {
    Num(f64),
    Bool(bool),
    Text(String),
    List(Vec<Node>),
    Local(usize),
    Time,
    Value,
    Property,
    Layer,
    Comp,
    Neg(Box<Node>),
    Plus(Box<Node>),
    Not(Box<Node>),
    Op(Op, Box<[Node; 2]>),
    Test(Test, Box<[Node; 2]>),
    And(Box<[Node; 2]>),
    Or(Box<[Node; 2]>),
    Choice(Box<[Node; 3]>),
    Sum(Sum, Vec<Node>),
    Call(Call, Vec<Node>),
    Member(Box<Node>, Member),
    Method(Box<Node>, Member, Vec<Node>),
    /// `effect("a")("b")`.
    Param(Box<[Node; 2]>),
    At(Box<[Node; 2]>),
}

#[derive(Debug)]
enum Step {
    /// Its value is the result, unless there is another one after it.
    Show(Node),
    /// The variable, and whether what it is given is shown.
    Give(usize, Node, bool),
    If(Node, Vec<Step>, Vec<Step>),
}

/// A text that can be worked out here.
#[derive(Debug)]
pub(crate) struct Program {
    steps: Vec<Step>,
    locals: usize,
}

// ---- Reading ----

struct Local {
    name: String,
    /// The block it can be seen in, and whether it can be given another value.
    block: usize,
    fixed: bool,
}

struct Reader<'a> {
    src: &'a str,
    tok: Token,
    nesting: usize,
    locals: Vec<Local>,
    /// The blocks around, by number, the first being the whole text.
    blocks: Vec<usize>,
    block_count: usize,
    /// Names of ours that were used: they cannot become variables later.
    used: HashSet<&'a str>,
    is_ours: &'a dyn Fn(&str) -> bool,
}

/// What it cannot be, `is_ours` says which names have a meaning of their own.
pub(crate) fn read(src: &str, is_ours: &dyn Fn(&str) -> bool) -> Option<Program> {
    let mut r = Reader {
        src,
        tok: scan(src, 0)?,
        nesting: 0,
        locals: Vec::new(),
        blocks: vec![0],
        block_count: 1,
        used: HashSet::new(),
        is_ours,
    };
    let mut steps = Vec::new();
    while r.tok.kind != Kind::End {
        r.statement(&mut steps)?;
    }
    Some(Program {
        steps,
        locals: r.locals.len(),
    })
}

fn pair(a: Node, b: Node) -> Box<[Node; 2]> {
    Box::new([a, b])
}

/// The parameters of the function a text becomes.
const PARAMETERS: [&str; 5] = ["time", "value", "thisProperty", "thisLayer", "thisComp"];

impl<'a> Reader<'a> {
    fn next(&mut self) -> Option<()> {
        self.tok = scan(self.src, self.tok.end)?;
        Some(())
    }

    fn text(&self) -> &'a str {
        &self.src[self.tok.start..self.tok.end]
    }

    fn is(&self, sign: &str) -> bool {
        self.tok.kind == Kind::Sign && self.text() == sign
    }

    fn eat(&mut self, sign: &str) -> Option<bool> {
        let yes = self.is(sign);
        if yes {
            self.next()?;
        }
        Some(yes)
    }

    fn need(&mut self, sign: &str) -> Option<()> {
        self.eat(sign)?.then_some(())
    }

    fn word(&self, w: &str) -> bool {
        self.tok.kind == Kind::Name && self.text() == w
    }

    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.nesting >= MAX_NESTING {
            return None;
        }
        self.nesting += 1;
        let r = f(self)?;
        self.nesting -= 1;
        Some(r)
    }

    fn end_statement(&mut self) -> Option<()> {
        let ends = self.eat(";")? || self.is("}") || self.tok.kind == Kind::End || self.tok.newline;
        ends.then_some(())
    }

    fn known(&self, name: &str) -> Option<usize> {
        let seen = |l: &Local| l.name == name && self.blocks.contains(&l.block);
        self.locals.iter().position(seen)
    }

    /// One name is one variable in all of the text, or it is not for here.
    fn declare(&mut self, name: &'a str, block: usize, fixed: bool) -> Option<usize> {
        let taken = self.locals.iter().any(|l| l.name == name);
        if taken || self.used.contains(name) || PARAMETERS.contains(&name) || !plain_name(name) {
            return None;
        }
        self.locals.push(Local {
            name: name.to_owned(),
            block,
            fixed,
        });
        Some(self.locals.len() - 1)
    }

    fn statement(&mut self, out: &mut Vec<Step>) -> Option<()> {
        self.deeper(|r| r.statement_here(out))
    }

    fn block(&mut self) -> Option<Vec<Step>> {
        let mut out = Vec::new();
        self.blocks.push(self.block_count);
        self.block_count += 1;
        if self.eat("{")? {
            while !self.eat("}")? {
                if self.tok.kind == Kind::End {
                    return None;
                }
                self.statement(&mut out)?;
            }
        } else {
            // Nothing can be declared in here but by `var`.
            if self.word("let") || self.word("const") {
                return None;
            }
            self.statement(&mut out)?;
        }
        self.blocks.pop();
        Some(out)
    }

    fn statement_here(&mut self, out: &mut Vec<Step>) -> Option<()> {
        if self.eat(";")? {
            return Some(());
        }
        if self.is("{") {
            let inside = self.block()?;
            out.extend(inside);
            return Some(());
        }
        if self.word("if") {
            self.next()?;
            self.need("(")?;
            let test = self.expression()?;
            self.need(")")?;
            let then = self.block()?;
            let mut other = Vec::new();
            if self.word("else") {
                self.next()?;
                other = self.block()?;
            }
            out.push(Step::If(test, then, other));
            return Some(());
        }
        let kind = ["var", "let", "const"].into_iter().find(|w| self.word(w));
        if let Some(kind) = kind {
            self.next()?;
            loop {
                if self.tok.kind != Kind::Name {
                    return None;
                }
                let name = self.text();
                self.next()?;
                // What it is given cannot see it yet.
                let given = if self.eat("=")? {
                    Some(self.expression()?)
                } else {
                    None
                };
                let block = match kind {
                    "var" => 0,
                    _ => *self.blocks.last()?,
                };
                let l = self.declare(name, block, kind == "const")?;
                match given {
                    Some(v) => out.push(Step::Give(l, v, false)),
                    None if kind == "const" => return None,
                    None => {}
                }
                if !self.eat(",")? {
                    return self.end_statement();
                }
            }
        }
        if self.tok.kind == Kind::Name {
            let name = self.text();
            let sign = scan(self.src, self.tok.end)?;
            let op = match &self.src[sign.start..sign.end] {
                "=" => Some(None),
                "+=" => Some(Some(Op::Add)),
                "-=" => Some(Some(Op::Sub)),
                "*=" => Some(Some(Op::Mul)),
                "/=" => Some(Some(Op::Div)),
                "%=" => Some(Some(Op::Mod)),
                _ => None,
            };
            if let Some(op) = op {
                self.next()?;
                self.next()?;
                let given = self.expression()?;
                let l = match (self.known(name), op) {
                    (Some(l), _) if !self.locals[l].fixed => l,
                    (None, None) if !(self.is_ours)(name) => self.declare(name, 0, false)?,
                    _ => return None,
                };
                let given = match op {
                    Some(op) => Node::Op(op, pair(Node::Local(l), given)),
                    None => given,
                };
                out.push(Step::Give(l, given, true));
                return self.end_statement();
            }
        }
        out.push(Step::Show(self.expression()?));
        self.end_statement()
    }

    fn expression(&mut self) -> Option<Node> {
        self.deeper(Self::expression_here)
    }

    fn expression_here(&mut self) -> Option<Node> {
        let test = self.binary(1)?;
        if !self.eat("?")? {
            return Some(test);
        }
        let a = self.expression()?;
        self.need(":")?;
        let b = self.expression()?;
        Some(Node::Choice(Box::new([test, a, b])))
    }

    fn binary(&mut self, least: u8) -> Option<Node> {
        let mut left = self.unary()?;
        loop {
            if self.tok.kind != Kind::Sign {
                return Some(left);
            }
            let sign = self.text();
            let strength = match sign {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" | "===" | "!==" => 6,
                "<" | ">" | "<=" | ">=" => 7,
                "+" | "-" => 9,
                "*" | "/" | "%" => 10,
                _ => return Some(left),
            };
            if strength < least {
                return Some(left);
            }
            self.next()?;
            let both = pair(left, self.deeper(|r| r.binary(strength + 1))?);
            left = match sign {
                "||" => Node::Or(both),
                "&&" => Node::And(both),
                "==" | "===" => Node::Test(Test::Equal, both),
                "!=" | "!==" => Node::Test(Test::Other, both),
                "<" => Node::Test(Test::Less, both),
                ">" => Node::Test(Test::More, both),
                "<=" => Node::Test(Test::LessEqual, both),
                ">=" => Node::Test(Test::MoreEqual, both),
                "+" => Node::Op(Op::Add, both),
                "-" => Node::Op(Op::Sub, both),
                "*" => Node::Op(Op::Mul, both),
                "/" => Node::Op(Op::Div, both),
                _ => Node::Op(Op::Mod, both),
            };
        }
    }

    fn unary(&mut self) -> Option<Node> {
        for (sign, make) in [
            ("-", Node::Neg as fn(Box<Node>) -> Node),
            ("+", Node::Plus),
            ("!", Node::Not),
        ] {
            if self.eat(sign)? {
                return Some(make(Box::new(self.deeper(Self::unary)?)));
            }
        }
        self.operand()
    }

    fn arguments(&mut self) -> Option<Vec<Node>> {
        self.need("(")?;
        self.items(")")
    }

    fn items(&mut self, end: &str) -> Option<Vec<Node>> {
        let mut all = Vec::new();
        while !self.eat(end)? {
            all.push(self.expression()?);
            if !self.is(end) {
                self.need(",")?;
            }
        }
        Some(all)
    }

    fn operand(&mut self) -> Option<Node> {
        let text = self.text();
        let mut node = match self.tok.kind {
            Kind::Number => {
                let odd =
                    text.contains(|c: char| !matches!(c, '0'..='9' | '.' | 'e' | 'E' | '+' | '-'));
                let old =
                    text.starts_with('0') && text[1..].starts_with(|c: char| c.is_ascii_digit());
                if odd || old {
                    return None;
                }
                self.next()?;
                Node::Num(text.parse().ok()?)
            }
            Kind::Text => {
                self.next()?;
                let inside = &text[1..text.len() - 1];
                if inside.contains('\\') {
                    return None;
                }
                Node::Text(inside.to_owned())
            }
            Kind::Sign if text == "(" => {
                self.next()?;
                let inside = self.expression()?;
                self.need(")")?;
                inside
            }
            Kind::Sign if text == "[" => {
                self.next()?;
                Node::List(self.items("]")?)
            }
            Kind::Name => {
                self.next()?;
                self.named(text)?
            }
            _ => return None,
        };
        loop {
            if self.eat(".")? {
                if self.tok.kind != Kind::Name {
                    return None;
                }
                let name = member(self.text())?;
                self.next()?;
                node = self.member(node, name)?;
            } else if self.eat("[")? {
                let i = self.expression()?;
                self.need("]")?;
                node = Node::At(pair(node, i));
            } else if self.is("(") {
                // Only an effect can be called again.
                let mut all = self.arguments()?;
                if !matches!(node, Node::Method(_, Member::Effect, _)) || all.len() != 1 {
                    return None;
                }
                node = Node::Param(pair(node, all.pop()?));
            } else if self.tok.kind == Kind::Template {
                return None;
            } else {
                return Some(node);
            }
        }
    }

    fn member(&mut self, of: Node, name: Member) -> Option<Node> {
        let of = Box::new(of);
        let called = matches!(
            name,
            Member::Layer
                | Member::Effect
                | Member::ValueAtTime
                | Member::Wiggle
                | Member::Loop(..)
                | Member::Space(_)
        );
        match called {
            true => Some(Node::Method(of, name, self.arguments()?)),
            false => Some(Node::Member(of, name)),
        }
    }

    fn named(&mut self, name: &'a str) -> Option<Node> {
        if let Some(l) = self.known(name) {
            return Some(Node::Local(l));
        }
        self.used.insert(name);
        let call = match name {
            "time" => return Some(Node::Time),
            "value" => return Some(Node::Value),
            "thisProperty" => return Some(Node::Property),
            "thisLayer" => return Some(Node::Layer),
            "thisComp" => return Some(Node::Comp),
            "true" => return Some(Node::Bool(true)),
            "false" => return Some(Node::Bool(false)),
            "Math" => return self.math(),
            "linear" => Call::Between(Curve::Linear),
            "ease" => Call::Between(Curve::Ease),
            "easeIn" => Call::Between(Curve::In),
            "easeOut" => Call::Between(Curve::Out),
            "clamp" => Call::Clamp,
            "length" => Call::Length,
            "normalize" => Call::Normalize,
            "add" => Call::Plain(Op::Add),
            "sub" => Call::Plain(Op::Sub),
            "mul" => Call::Plain(Op::Mul),
            "div" => Call::Plain(Op::Div),
            "degreesToRadians" => Call::Radians,
            "radiansToDegrees" => Call::Degrees,
            "random" => Call::Random,
            "seedRandom" => Call::SeedRandom,
            "noise" => Call::Noise,
            "posterizeTime" => Call::Posterize,
            "comp" => Call::Comp,
            _ => {
                // What belongs to the layer or the property needs no name in front.
                let m = member(name)?;
                let of = match m {
                    Member::Duration
                    | Member::FrameDuration
                    | Member::NumLayers
                    | Member::Layer => return None,
                    Member::NumKeys | Member::ValueAtTime | Member::Wiggle | Member::Loop(..) => {
                        Node::Property
                    }
                    _ => Node::Layer,
                };
                return self.member(of, m);
            }
        };
        Some(Node::Call(call, self.arguments()?))
    }

    fn math(&mut self) -> Option<Node> {
        self.need(".")?;
        let name = self.text();
        self.next()?;
        let sum = match name {
            "PI" => return Some(Node::Num(std::f64::consts::PI)),
            "E" => return Some(Node::Num(std::f64::consts::E)),
            "random" => {
                let none = self.arguments()?.is_empty();
                return none.then(|| Node::Call(Call::Random, Vec::new()));
            }
            "sin" => Sum::Sin,
            "cos" => Sum::Cos,
            "tan" => Sum::Tan,
            "asin" => Sum::Asin,
            "acos" => Sum::Acos,
            "atan" => Sum::Atan,
            "atan2" => Sum::Atan2,
            "sqrt" => Sum::Sqrt,
            "abs" => Sum::Abs,
            "floor" => Sum::Floor,
            "ceil" => Sum::Ceil,
            "round" => Sum::Round,
            "trunc" => Sum::Trunc,
            "min" => Sum::Min,
            "max" => Sum::Max,
            "pow" => Sum::Pow,
            "exp" => Sum::Exp,
            "log" => Sum::Log,
            _ => return None,
        };
        let all = self.arguments()?;
        let wanted = match sum {
            Sum::Atan2 | Sum::Pow => all.len() == 2,
            Sum::Min | Sum::Max => !all.is_empty(),
            _ => all.len() == 1,
        };
        wanted.then_some(Node::Sum(sum, all))
    }
}

/// Words of the language that are not names, whatever is around them.
fn plain_name(name: &str) -> bool {
    !matches!(
        name,
        "break"
            | "case"
            | "catch"
            | "class"
            | "const"
            | "continue"
            | "debugger"
            | "default"
            | "delete"
            | "do"
            | "else"
            | "enum"
            | "export"
            | "extends"
            | "false"
            | "finally"
            | "for"
            | "function"
            | "if"
            | "import"
            | "in"
            | "instanceof"
            | "new"
            | "null"
            | "return"
            | "super"
            | "switch"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "typeof"
            | "var"
            | "void"
            | "while"
            | "with"
            | "let"
            | "static"
            | "yield"
            | "await"
            | "async"
            | "of"
            | "get"
            | "set"
            | "arguments"
            | "eval"
            | "undefined"
            | "NaN"
            | "Infinity"
            | "globalThis"
            | "__r"
    )
}

fn member(name: &str) -> Option<Member> {
    Some(match name {
        "anchorPoint" => Member::Transform("anchor_point"),
        "position" => Member::Transform("position"),
        "xPosition" => Member::Transform("position_x"),
        "yPosition" => Member::Transform("position_y"),
        "zPosition" => Member::Transform("position_z"),
        "scale" => Member::Transform("scale"),
        "orientation" => Member::Transform("orientation"),
        "rotation" | "rotationZ" | "zRotation" => Member::Transform("rotation"),
        "rotationX" | "xRotation" => Member::Transform("rotation_x"),
        "rotationY" | "yRotation" => Member::Transform("rotation_y"),
        "opacity" => Member::Transform("opacity"),
        "transform" => Member::Group,
        "index" => Member::Index,
        "width" => Member::Width,
        "height" => Member::Height,
        "inPoint" => Member::InPoint,
        "outPoint" => Member::OutPoint,
        "startTime" => Member::StartTime,
        "duration" => Member::Duration,
        "frameDuration" => Member::FrameDuration,
        "numLayers" => Member::NumLayers,
        "value" => Member::Value,
        "numKeys" => Member::NumKeys,
        "layer" => Member::Layer,
        "effect" => Member::Effect,
        "valueAtTime" => Member::ValueAtTime,
        "wiggle" => Member::Wiggle,
        "loopOut" => Member::Loop(true, false),
        "loopIn" => Member::Loop(false, false),
        "loopOutDuration" => Member::Loop(true, true),
        "loopInDuration" => Member::Loop(false, true),
        // There are no cameras yet: the world is the composition.
        "toComp" | "toWorld" => Member::Space(true),
        "fromComp" | "fromWorld" => Member::Space(false),
        _ => return None,
    })
}

// ---- Working out ----

/// The expression that runs, as `cur` in the prelude.
struct Run<'s, 'p> {
    st: &'s mut State,
    h: usize,
    layer: usize,
    start: f64,
    t: f64,
    seed: f64,
    still: bool,
    count: f64,
    varies: bool,
    locals: Vec<Option<V<'p>>>,
    fuel: &'s mut usize,
    asking: &'s mut Vec<(usize, Time)>,
}

/// What property `h` is at `t`, and whether it may be another at another time. It is kept.
/// `None`: nobody but the engine can say.
pub(crate) fn value(st: &mut State, h: usize, t: Time) -> Option<(Value, bool)> {
    if st.slow.contains(&(h, t)) {
        return None;
    }
    let mut asking = Vec::new();
    let got = ask(st, h, t, &mut asking, &mut { FUEL });
    if got.is_none() {
        // Those on the way to what failed are left to the engine: in a long chain each would
        // go the same way again.
        st.leave(asking);
    }
    got
}

fn ask(
    st: &mut State,
    h: usize,
    t: Time,
    asking: &mut Vec<(usize, Time)>,
    fuel: &mut usize,
) -> Option<(Value, bool)> {
    let program = st.program(h)?;
    // A circle, or so many that it would be an error.
    if asking.len() >= MAX_NESTING
        || asking.iter().any(|a| a.0 == h)
        || !st.may_ask(h, asking.len())
    {
        return None;
    }
    let layer = st.layer_of(h)?;
    asking.push((h, t));
    let mut run = Run {
        st,
        h,
        layer,
        start: t.as_seconds_f64(),
        t: t.as_seconds_f64(),
        seed: 0.0,
        still: false,
        count: 0.0,
        varies: false,
        locals: vec![None; program.locals],
        fuel,
        asking,
    };
    let mut shown = None;
    run.steps(&program.steps, &mut shown)?;
    let numbers = match shown? {
        V::Bool(b) => List::new(&[f64::from(u8::from(b))])?,
        v => match run.plain(v)? {
            V::Num(v) => List::new(&[v])?,
            V::List(l) => l,
            _ => return None,
        },
    };
    let varies = run.varies;
    asking.pop();
    let v = st.keep(h, t, numbers.all(), varies)?;
    Some((v, varies))
}

fn number(v: V<'_>) -> Option<f64> {
    match v {
        V::Num(v) => Some(v),
        V::Bool(b) => Some(f64::from(u8::from(b))),
        _ => None,
    }
}

fn arithmetic<'p>(op: Op, a: V<'_>, b: V<'_>) -> Option<V<'p>> {
    let both = matches!(op, Op::Add | Op::Sub);
    Some(match (a, b) {
        (V::Num(a), V::Num(b)) => V::Num(op.of(a, b)),
        (V::List(a), V::List(b)) if both => {
            let n = a.n.max(b.n);
            // What is beyond the end of the shorter one is 0 in it.
            V::List(List { n, ..a }.map(|i, v| op.of(v, b.v[i])))
        }
        (V::List(a), V::Num(b)) => {
            V::List(a.map(|i, v| if both && i > 0 { v } else { op.of(v, b) }))
        }
        (V::Num(a), V::List(b)) if both => {
            V::List(b.map(|i, v| op.of(if i == 0 { a } else { 0.0 }, v)))
        }
        (V::Num(a), V::List(b)) if op == Op::Mul => V::List(b.map(|_, v| op.of(a, v))),
        (V::Num(_) | V::Bool(_), V::Num(_) | V::Bool(_)) => V::Num(op.of(number(a)?, number(b)?)),
        _ => return None,
    })
}

/// The smaller one, as JavaScript has it: nothing is smaller than what is not a number.
fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

fn most(a: f64, b: f64) -> f64 {
    -least(-a, -b)
}

fn sum(f: Sum, all: &[f64]) -> Option<f64> {
    let x = *all.first()?;
    Some(match f {
        Sum::Sin => x.sin(),
        Sum::Cos => x.cos(),
        Sum::Tan => x.tan(),
        Sum::Asin => x.asin(),
        Sum::Acos => x.acos(),
        Sum::Atan => x.atan(),
        Sum::Atan2 => x.atan2(*all.get(1)?),
        Sum::Sqrt => x.sqrt(),
        Sum::Abs => x.abs(),
        Sum::Floor => x.floor(),
        Sum::Ceil => x.ceil(),
        // A half goes up, whatever the sign.
        Sum::Round => {
            let down = x.floor();
            (if x - down >= 0.5 { down + 1.0 } else { down }).copysign(x)
        }
        Sum::Trunc => x.trunc(),
        Sum::Min => all.iter().copied().fold(f64::INFINITY, least),
        Sum::Max => all.iter().copied().fold(f64::NEG_INFINITY, most),
        Sum::Pow => {
            let y = *all.get(1)?;
            if x.abs() == 1.0 && !y.is_finite() {
                f64::NAN
            } else {
                x.powf(y)
            }
        }
        Sum::Exp => x.exp(),
        Sum::Log => x.ln(),
    })
}

fn truth(v: V<'_>) -> Option<bool> {
    match v {
        V::Num(v) => Some(v != 0.0 && !v.is_nan()),
        V::Bool(b) => Some(b),
        V::Text(_) => None,
        _ => Some(true),
    }
}

impl<'p> Run<'_, 'p> {
    fn steps(&mut self, all: &'p [Step], shown: &mut Option<V<'p>>) -> Option<()> {
        for s in all {
            match s {
                Step::Show(n) => *shown = Some(self.eval(n)?),
                Step::Give(l, n, show) => {
                    let v = self.eval(n)?;
                    self.locals[*l] = Some(v);
                    if *show {
                        *shown = Some(v);
                    }
                }
                Step::If(test, then, other) => {
                    let yes = self.eval(test).and_then(truth)?;
                    self.steps(if yes { then } else { other }, shown)?;
                }
            }
        }
        Some(())
    }

    fn now(&mut self) -> f64 {
        self.varies = true;
        self.t
    }

    /// The value of the keyframes of `h`.
    fn raw(&mut self, h: usize, t: f64) -> Option<V<'p>> {
        let (v, moves) = self.st.keyed(h, time_of(t))?;
        self.varies |= moves;
        self.shown(h, &v)
    }

    fn shown(&mut self, h: usize, v: &Value) -> Option<V<'p>> {
        let mut own = List::new(&[0.0])?;
        let list = |v: &[f64]| List::new(v).map(V::List);
        match v {
            Value::Scalar(v) => {
                own.v[0] = *v;
                Some(V::Num(own.v[0]))
            }
            Value::Vec2(c) => list(c),
            Value::Vec3(c) => list(&c[..self.st.dims(h)?.clamp(2, 3)]),
            Value::Color(c) => list(c),
            Value::Enum(v) => {
                let from = if self.st.is_switch(h) { 0.0 } else { 1.0 };
                Some(V::Num(f64::from(*v) + from))
            }
            _ => None,
        }
    }

    /// The value of property `h` with its expression.
    fn value_of(&mut self, h: usize, t: f64) -> Option<V<'p>> {
        if h == self.h {
            return self.raw(h, t);
        }
        self.st.asks(self.h, h);
        if !self.st.has_code(h)? {
            return self.raw(h, t);
        }
        let t = time_of(t);
        let (v, varies) = match self.st.known_value(h, t) {
            Some(known) => known?,
            None => ask(self.st, h, t, self.asking, self.fuel)?,
        };
        self.varies |= varies;
        self.shown(h, &v)
    }

    fn plain(&mut self, v: V<'p>) -> Option<V<'p>> {
        match v {
            V::Prop(h) => self.value_of(h, self.t),
            V::Num(_) | V::List(_) | V::Bool(_) => Some(v),
            _ => None,
        }
    }

    fn eval_plain(&mut self, n: &'p Node) -> Option<V<'p>> {
        let v = self.eval(n)?;
        self.plain(v)
    }

    fn eval_number(&mut self, n: &'p Node) -> Option<f64> {
        self.eval_plain(n).and_then(number)
    }

    fn eval(&mut self, n: &'p Node) -> Option<V<'p>> {
        *self.fuel = self.fuel.checked_sub(1)?;
        Some(match n {
            Node::Num(v) => V::Num(*v),
            Node::Bool(b) => V::Bool(*b),
            Node::Text(t) => V::Text(t),
            Node::List(all) => {
                let mut l = [0.0; 4];
                for (i, n) in all.iter().enumerate() {
                    // A property in a list stays one until it is read, which is for the engine.
                    let V::Num(v) = self.eval(n)? else {
                        return None;
                    };
                    *l.get_mut(i)? = v;
                }
                V::List(List::new(&l[..all.len()])?)
            }
            Node::Local(l) => self.locals[*l]?,
            Node::Time => V::Num(self.now()),
            Node::Value => self.raw(self.h, self.t)?,
            Node::Property => V::Prop(self.h),
            Node::Layer => V::Layer(self.layer),
            Node::Comp => V::Comp(self.st.comp_of(self.layer)?),
            Node::Neg(n) => match self.eval_plain(n)? {
                V::Num(v) => V::Num(-v),
                V::List(l) => V::List(l.map(|_, v| -v)),
                _ => return None,
            },
            Node::Plus(n) => V::Num(self.eval_number(n)?),
            Node::Not(n) => V::Bool(!self.eval(n).and_then(truth)?),
            Node::Op(op, both) => {
                let (a, b) = (self.eval(&both[0])?, self.eval(&both[1])?);
                let (a, b) = (self.plain(a)?, self.plain(b)?);
                arithmetic(*op, a, b)?
            }
            Node::Test(test, both) => {
                let (a, b) = (self.eval(&both[0])?, self.eval(&both[1])?);
                if let Test::Equal | Test::Other = test {
                    let (V::Num(a), V::Num(b)) = (a, b) else {
                        return None;
                    };
                    return Some(V::Bool((a == b) == matches!(test, Test::Equal)));
                }
                let (a, b) = (self.plain(a)?, self.plain(b)?);
                let (a, b) = (number(a)?, number(b)?);
                V::Bool(match test {
                    Test::Less => a < b,
                    Test::More => a > b,
                    Test::LessEqual => a <= b,
                    _ => a >= b,
                })
            }
            Node::And(both) => {
                let a = self.eval(&both[0])?;
                if truth(a)? { self.eval(&both[1])? } else { a }
            }
            Node::Or(both) => {
                let a = self.eval(&both[0])?;
                if truth(a)? { a } else { self.eval(&both[1])? }
            }
            Node::Choice(all) => {
                let yes = self.eval(&all[0]).and_then(truth)?;
                self.eval(&all[if yes { 1 } else { 2 }])?
            }
            Node::Sum(f, all) => {
                let mut own = Vec::with_capacity(all.len());
                for n in all {
                    own.push(self.eval_number(n)?);
                }
                V::Num(sum(*f, &own)?)
            }
            Node::Call(f, all) => self.call(*f, all)?,
            Node::Member(of, name) => {
                let of = self.eval(of)?;
                self.member(of, *name)?
            }
            Node::Method(of, name, all) => {
                let of = self.eval(of)?;
                self.method(of, *name, all)?
            }
            Node::Param(both) => {
                let V::Effect(l, e) = self.eval(&both[0])? else {
                    return None;
                };
                let which = self.eval(&both[1])?;
                let which = self.which(which)?;
                V::Prop(param_of(self.st, l, e, &which)?)
            }
            Node::At(both) => {
                let (of, i) = (self.eval(&both[0])?, self.eval(&both[1])?);
                let (V::List(l), V::Num(i)) = (self.plain(of)?, i) else {
                    return None;
                };
                let own = l.all().iter().enumerate();
                let mut own = own.filter(|(k, _)| *k as f64 == i);
                V::Num(*own.next()?.1)
            }
        })
    }

    fn which(&mut self, v: V<'p>) -> Option<Which<'p>> {
        match v {
            V::Text(t) => Some(Which::Name(t.into())),
            v => match self.plain(v)? {
                V::Num(n) => Some(Which::Place(n)),
                _ => None,
            },
        }
    }

    fn member(&mut self, of: V<'p>, name: Member) -> Option<V<'p>> {
        Some(match (of, name) {
            (V::Layer(l), Member::Group) => V::Transform(l),
            (V::Layer(l) | V::Transform(l), Member::Transform(p)) => {
                V::Prop(self.st.transform(l, p)?)
            }
            (V::Prop(h), Member::Value) => self.value_of(h, self.t)?,
            (V::Prop(h), Member::NumKeys) => V::Num(self.st.key_count(h)? as f64),
            (V::Layer(l), Member::Index) => V::Num(self.st.index_of(l)? as f64),
            (V::Layer(l), name) => {
                let layer = self.st.layer(l)?;
                V::Num(match name {
                    Member::Width => size_of(self.st, l, &layer)?[0],
                    Member::Height => size_of(self.st, l, &layer)?[1],
                    Member::InPoint => layer.in_point.as_seconds_f64(),
                    Member::OutPoint => layer.out_point.as_seconds_f64(),
                    Member::StartTime => layer.start_time.as_seconds_f64(),
                    _ => return None,
                })
            }
            (V::Comp(c), name) => {
                let (_, c) = self.st.comp(c)?;
                let set = &c.settings;
                V::Num(match name {
                    Member::Width => f64::from(set.width),
                    Member::Height => f64::from(set.height),
                    Member::Duration => set.duration.as_seconds_f64(),
                    Member::FrameDuration => 1.0 / set.frame_rate.as_f64(),
                    Member::NumLayers => c.layers.len() as f64,
                    _ => return None,
                })
            }
            _ => return None,
        })
    }

    fn method(&mut self, of: V<'p>, name: Member, all: &'p [Node]) -> Option<V<'p>> {
        let mut v = [None; 5];
        for (i, n) in all.iter().enumerate() {
            *v.get_mut(i)? = Some(self.eval(n)?);
        }
        match (of, name) {
            (V::Comp(c), Member::Layer) => {
                let which = match (v[0]?, v[1]) {
                    (V::Layer(l), by) => {
                        let by = by.map_or(Some(0.0), |b| self.plain(b).and_then(number))?;
                        Which::Place(self.st.index_of(l)? as f64 + by)
                    }
                    (w, _) => self.which(w)?,
                };
                self.st.layer_in(c, &which).map(V::Layer)
            }
            (V::Layer(l), Member::Effect) if all.len() == 1 => {
                let which = self.which(v[0]?)?;
                let layer = self.st.layer(l)?;
                Some(V::Effect(l, effect_of(&layer, &which)?))
            }
            (V::Prop(h), Member::ValueAtTime) => {
                let t = match v[0] {
                    Some(t) => self.plain(t).and_then(number)?,
                    None => self.now(),
                };
                self.value_of(h, t)
            }
            (V::Prop(h), Member::Wiggle) => {
                let amp = self.plain(v[1]?)?;
                let mut n = |i: usize, or: f64| match v[i] {
                    Some(v) => self.plain(v).and_then(number),
                    None => Some(or),
                };
                let (freq, octaves, mult) = (n(0, 0.0)?, n(2, 1.0)?, n(3, 0.5)?);
                let t = match v[4] {
                    Some(t) => self.plain(t).and_then(number)?,
                    None => self.now(),
                };
                let amp = match amp {
                    V::Num(a) => List::new(&[a])?,
                    V::List(l) => l,
                    _ => return None,
                };
                let own = self.st.seed_of(h, self.seed);
                self.varies = true;
                let base = self.value_of(h, t)?;
                let moved = |i, v| wiggled(own, amp.all(), i, v, [freq, octaves, mult, t]);
                Some(match base {
                    V::Num(v) => V::Num(moved(0, v)),
                    V::List(l) => V::List(l.map(moved)),
                    _ => return None,
                })
            }
            (V::Prop(h), Member::Loop(after, long)) => {
                let kind = match v[0] {
                    Some(V::Text(t)) => LoopKind::from_name(t)?,
                    None => LoopKind::Cycle,
                    _ => return None,
                };
                let much = v[1].map_or(Some(0.0), |v| self.plain(v).and_then(number))?;
                let (keys, long) = if long { (0.0, much) } else { (much, -1.0) };
                let t = self.now();
                let v = looped_of(self.st, h, t, after, kind, keys, long)?;
                self.shown(h, &v)
            }
            (V::Layer(l), Member::Space(out)) => {
                let p = match self.plain(v[0]?)? {
                    V::Num(v) => List::new(&[v])?,
                    V::List(p) => p,
                    _ => return None,
                };
                let t = match v[1] {
                    Some(t) => self.plain(t).and_then(number)?,
                    None => self.now(),
                };
                let m = self.world(l, t)?;
                let v = [p.v[0], p.v[1], p.v[2]];
                let to = if out {
                    [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3])
                } else {
                    back(&m, v, 1.0)?
                };
                let deep = p.n > 2 || self.st.layer(l)?.switches.three_d;
                Some(V::List(List::new(&to[..if deep { 3 } else { 2 }])?))
            }
            _ => None,
        }
    }

    /// A property of the transform, if the layer has it.
    fn turned(&mut self, l: usize, name: &str, t: f64) -> Option<Option<V<'p>>> {
        match self.st.transform(l, name) {
            Some(h) => self.value_of(h, t).map(Some),
            None => Some(None),
        }
    }

    fn one(&mut self, l: usize, name: &str, t: f64) -> Option<f64> {
        match self.turned(l, name, t)? {
            Some(V::Num(v)) => Some(v),
            Some(_) => None,
            None => Some(0.0),
        }
    }

    fn three(&mut self, l: usize, name: &str, or: f64, t: f64) -> Option<[f64; 3]> {
        match self.turned(l, name, t)? {
            Some(V::List(p)) if p.n > 1 => {
                Some([p.v[0], p.v[1], if p.n > 2 { p.v[2] } else { or }])
            }
            Some(_) => None,
            None => Some([or; 3]),
        }
    }

    fn spot(&mut self, l: usize, t: f64) -> Option<[f64; 3]> {
        if self.st.transform(l, props::POSITION).is_some() {
            return self.three(l, props::POSITION, 0.0, t);
        }
        let mut all = [0.0; 3];
        for (v, n) in all
            .iter_mut()
            .zip(["position_x", "position_y", "position_z"])
        {
            *v = self.one(l, n, t)?;
        }
        Some(all)
    }

    /// From a layer to its composition, step by step as in the prelude.
    fn world(&mut self, l: usize, t: f64) -> Option<Mat4> {
        let (mut m, mut next) = (IDENTITY, Some(l));
        while let Some(l) = next {
            *self.fuel = self.fuel.checked_sub(20)?;
            let layer = self.st.layer(l)?;
            let mut turn = self.one(l, "rotation", t)?;
            if layer.auto_orient == AutoOrient::AlongPath {
                let (a, b) = (self.spot(l, t + 0.001)?, self.spot(l, t - 0.001)?);
                let d = [a[0] - b[0], a[1] - b[1]];
                if d[0] != 0.0 || d[1] != 0.0 {
                    turn += d[1].atan2(d[0]) * 180.0 / std::f64::consts::PI;
                }
            }
            let own = Transform {
                anchor: self.three(l, "anchor_point", 0.0, t)?,
                position: self.spot(l, t)?,
                scale: self.three(l, "scale", 100.0, t)?,
                orientation: self.three(l, "orientation", 0.0, t)?,
                rotation: [
                    self.one(l, "rotation_x", t)?,
                    self.one(l, "rotation_y", t)?,
                    turn,
                ],
                opacity: 100.0,
            };
            m = own.matrix().map(|r| {
                [0, 1, 2, 3]
                    .map(|c| r[0] * m[0][c] + r[1] * m[1][c] + r[2] * m[2][c] + r[3] * m[3][c])
            });
            next = self.st.parent_of(l)?;
        }
        Some(m)
    }

    fn chance(&mut self) -> f64 {
        let t = if self.still { 0.0 } else { self.now() };
        let n = self.count;
        self.count += 1.0;
        self.st.chance(self.h, self.seed, t, n)
    }

    fn call(&mut self, f: Call, all: &'p [Node]) -> Option<V<'p>> {
        let mut own = [V::Num(0.0); 5];
        for (i, n) in all.iter().enumerate() {
            *own.get_mut(i)? = self.eval(n)?;
        }
        if let Call::Comp = f {
            let ([V::Text(name), ..], 1) = (own, all.len()) else {
                return None;
            };
            return self.st.comp_named(name).map(V::Comp);
        }
        let mut v = [V::Num(0.0); 5];
        for i in 0..all.len() {
            v[i] = self.plain(own[i])?;
        }
        let list = |v: V<'_>| match v {
            V::Num(v) => List::new(&[v]),
            V::List(l) => Some(l),
            _ => None,
        };
        Some(match (f, all.len()) {
            (Call::Plain(op), 2) => arithmetic(op, v[0], v[1])?,
            (Call::Between(curve), n @ (3 | 5)) => {
                let t = number(v[0])?;
                let (lo, hi, from, to) = if n == 3 {
                    (0.0, 1.0, v[1], v[2])
                } else {
                    (number(v[1])?, number(v[2])?, v[3], v[4])
                };
                if t <= lo {
                    return Some(from);
                }
                if t >= hi {
                    return Some(to);
                }
                let x = (t - lo) / (hi - lo);
                let k = match curve {
                    Curve::Linear => x,
                    Curve::Ease => x * x * (3.0 - 2.0 * x),
                    Curve::In => x * x * (2.0 - x),
                    Curve::Out => x * (1.0 + x * (1.0 - x)),
                };
                let way = arithmetic(Op::Sub, to, from)?;
                arithmetic(Op::Add, from, arithmetic(Op::Mul, way, V::Num(k))?)?
            }
            (Call::Clamp, 3) => {
                let one = |x, lo, hi| least(most(x, least(lo, hi)), most(lo, hi));
                match v[0] {
                    V::List(l) => {
                        let bound = |b: V<'_>| match b {
                            V::Num(b) => Some([b; 4]),
                            V::List(b) if b.n >= l.n => Some(b.v),
                            _ => None,
                        };
                        let (lo, hi) = (bound(v[1])?, bound(v[2])?);
                        V::List(l.map(|i, x| one(x, lo[i], hi[i])))
                    }
                    V::Num(x) => match (v[1], v[2]) {
                        (V::Num(lo), V::Num(hi)) => V::Num(one(x, lo, hi)),
                        _ => return None,
                    },
                    _ => return None,
                }
            }
            (Call::Length, 1 | 2) => {
                let d = match all.len() {
                    1 => v[0],
                    _ => arithmetic(Op::Sub, v[0], v[1])?,
                };
                V::Num(long(list(d)?))
            }
            (Call::Normalize, 1) => {
                let l = list(v[0])?;
                let n = long(l);
                V::List(if n == 0.0 { l } else { l.map(|_, v| v / n) })
            }
            (Call::Radians, 1) => V::Num(number(v[0])? * std::f64::consts::PI / 180.0),
            (Call::Degrees, 1) => V::Num(number(v[0])? * 180.0 / std::f64::consts::PI),
            (Call::Noise, 1) => {
                let l = list(v[0])?;
                V::Num(motion::noise([l.v[0], l.v[1], l.v[2]]))
            }
            (Call::SeedRandom, 1 | 2) => {
                self.seed = number(v[0])?;
                self.still = all.len() == 2 && truth(own[1])?;
                self.count = 0.0;
                // It gives nothing, which is an error if it is the result.
                V::Text("")
            }
            (Call::Posterize, 1) => {
                let fps = number(v[0])?;
                if fps > 0.0 {
                    self.t = (self.start * fps + 1e-6).floor() / fps;
                }
                V::Num(self.now())
            }
            (Call::Random, n @ 0..=2) => {
                let (a, b) = match (n, v[0]) {
                    (0, _) => (V::Num(0.0), V::Num(1.0)),
                    (1, V::List(l)) => (V::List(l.map(|_, _| 0.0)), v[0]),
                    (1, _) => (V::Num(0.0), v[0]),
                    _ => (v[0], v[1]),
                };
                let mut one = |a: f64, b: f64| a + (b - a) * self.chance();
                match (a, b) {
                    (V::Num(a), V::Num(b)) => V::Num(one(a, b)),
                    (V::Num(_) | V::List(_), V::Num(_) | V::List(_)) => {
                        let all = |v| match v {
                            V::Num(v) => [v; 4],
                            V::List(l) => l.v.map(|v| if v.is_nan() { 0.0 } else { v }),
                            _ => [0.0; 4],
                        };
                        let (lo, hi) = (all(a), all(b));
                        let mut out = list(if let V::List(_) = a { a } else { b })?;
                        for i in 0..out.n {
                            out.v[i] = one(lo[i], hi[i]);
                        }
                        V::List(out)
                    }
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
}

fn long(l: List) -> f64 {
    l.all().iter().fold(0.0, |s, v| s + v * v).sqrt()
}
