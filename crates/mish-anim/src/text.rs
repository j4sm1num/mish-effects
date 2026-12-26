// SPDX-License-Identifier: GPL-3.0-only
//! A text that changes over time: which one a layer shows at a moment, and writing it.
//!
//! A text is a part of its layer. Once it is animated, or an expression makes it, the layer has a
//! property for it that counts instead. Letters with a look of their own are the ones of the text
//! that was written last; in the others they are where the same letters are.

use crate::eval::value_at;
use crate::time::layer_time;
use mish_core::layer::props;
use mish_core::letters::Letters;
use mish_core::property::{Interp, Keyframe, Property, path};
use mish_core::value::Value;
use mish_core::{Command, Comp, Layer, LayerKind, LayerRef, Time};
use std::borrow::Cow;

/// The path of the property for the text itself.
pub fn source() -> Vec<String> {
    path(&[props::TEXT, props::SOURCE_TEXT])
}

/// The layer with the text that it shows at its time `tau` as its own.
pub fn shown(l: &Layer, tau: Time) -> Cow<'_, Layer> {
    let LayerKind::Text { text, letters } = &l.kind else {
        return Cow::Borrowed(l);
    };
    let now = l.props.get(&source()).map(|p| value_at(p, tau));
    let Some(Value::Text(now)) = now.filter(|v| !matches!(v, Value::Text(t) if t == text)) else {
        return Cow::Borrowed(l);
    };
    // No sign that only steers comes from an expression.
    let now: String = now.chars().filter(|c| *c != '\0').collect();
    let mut l = l.clone();
    l.kind = LayerKind::Text {
        letters: letters.follow(text, &now),
        text: now,
    };
    Cow::Owned(l)
}

/// A composition whose texts are those that are shown at its time `t`.
pub fn settled(c: &Comp, t: Time) -> Cow<'_, Comp> {
    let mut out = Cow::Borrowed(c);
    for (id, l) in &c.layers {
        if let Cow::Owned(now) = shown(l, layer_time(l, t)) {
            out.to_mut().layers.insert(*id, now);
        }
    }
    out
}

fn hold(tau: Time, text: String, prop: &Property) -> Keyframe {
    let key = Keyframe::linear(tau, Value::Text(text), prop.temporal_dims());
    key.with_interp(Interp::Hold)
}

/// Commands that write a text into a layer at its time `tau`: a keyframe, if it is animated.
pub fn write(at: LayerRef, l: &Layer, tau: Time, text: String, letters: Letters) -> Vec<Command> {
    let path = source();
    let own = l.props.get(&path).map(|prop| match prop.is_animated() {
        true => Command::SetKey {
            at,
            path: path.clone(),
            key: hold(tau, text.clone(), prop),
        },
        false => Command::SetValue {
            at,
            path: path.clone(),
            value: Value::Text(text.clone()),
        },
    });
    let kind = LayerKind::Text { text, letters };
    std::iter::once(Command::SetLayerKind { at, kind })
        .chain(own)
        .collect()
}

/// Commands that begin to animate a text with a keyframe at `tau`, or end it with the text that
/// is shown there.
pub fn toggle(at: LayerRef, l: &Layer, tau: Time) -> Vec<Command> {
    let path = source();
    if l.props.get(&path).is_some() {
        let kind = shown(l, tau).kind.clone();
        return vec![
            Command::RemoveProperty { at, path },
            Command::SetLayerKind { at, kind },
        ];
    }
    let LayerKind::Text { text, .. } = &l.kind else {
        return Vec::new();
    };
    let mut prop = Property::new(Value::Text(text.clone()));
    let key = hold(tau, text.clone(), &prop);
    prop.set_key(key);
    vec![Command::InsertProperty { at, path, prop }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Id;

    const AT: LayerRef = LayerRef {
        comp: Id(1),
        layer: Id(2),
    };

    fn text_of(l: &Layer) -> (&str, &Letters) {
        match &l.kind {
            LayerKind::Text { text, letters } => (text, letters),
            other => panic!("{other:?}"),
        }
    }

    /// What the commands do to a layer that nothing else is asked of.
    fn after(l: &Layer, commands: Vec<Command>) -> Layer {
        let mut l = l.clone();
        for c in commands {
            match c {
                Command::SetLayerKind { kind, .. } => l.kind = kind,
                Command::InsertProperty { path, prop, .. } => l.props.insert(&path, prop),
                Command::RemoveProperty { path, .. } => {
                    l.props.remove(&path);
                }
                Command::SetKey { path, key, .. } => {
                    l.props.get_mut(&path).expect("there").set_key(key);
                }
                Command::SetValue { path, value, .. } => {
                    l.props.get_mut(&path).expect("there").value = value;
                }
                other => panic!("{other:?}"),
            }
        }
        l
    }

    #[test]
    fn a_text_holds_until_its_next_keyframe() {
        let l = Layer::text("t", "One", "f", 20.0, Time::ZERO, Time(100));
        assert!(matches!(shown(&l, Time(5)), Cow::Borrowed(_)));
        let l = after(&l, toggle(AT, &l, Time(10)));
        let l = after(
            &l,
            write(AT, &l, Time(20), "Two".into(), Letters::default()),
        );
        let at = |t: i64| text_of(&shown(&l, Time(t))).0.to_owned();
        assert_eq!(
            [0, 10, 19, 20, 90].map(at),
            ["One", "One", "One", "Two", "Two"]
        );
        // Written again at the same time it is the same keyframe.
        let l = after(
            &l,
            write(AT, &l, Time(20), "Three".into(), Letters::default()),
        );
        assert_eq!(l.props.get(&source()).expect("animated").keys.len(), 2);
        // Taken off it is the text that is seen.
        let l = after(&l, toggle(AT, &l, Time(15)));
        assert_eq!(text_of(&l).0, "One");
        assert!(l.props.get(&source()).is_none());
    }

    #[test]
    fn letters_keep_their_look_in_what_stays_of_a_text() {
        let mut l = Layer::text("t", "Take 1", "f", 20.0, Time::ZERO, Time(100));
        let mut letters = Letters::default();
        letters.set(0..4, props::FONT_SIZE, Some(&Value::Scalar(9.0)));
        l.kind = LayerKind::Text {
            text: "Take 1".into(),
            letters: letters.clone(),
        };
        let mut l = after(&l, toggle(AT, &l, Time(0)));
        let next = Value::Text("Take\0 27".into());
        l.props.get_mut(&source()).expect("there").keys[0].value = next;
        let now = shown(&l, Time(3));
        assert_eq!(text_of(&now), ("Take 27", &letters));
    }
}
