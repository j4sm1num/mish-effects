// SPDX-License-Identifier: GPL-3.0-only
//! A shape layer out of a text, with a group for every letter.

use crate::i18n::trf;
use crate::items::{FILL, STROKE};
use mish_anim::time::layer_time;
use mish_core::drawing::{LineJoin, Shape, ShapeKind};
use mish_core::layer::{Switch, props, text_default};
use mish_core::property::{PropGroup, PropNode, path};
use mish_core::value::Value;
use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Project};
use mish_render::vector::{LetterShape, letter_shapes};
use mish_vector::geometry::to_beziers;

/// Commands that put the letters of a text, as they are in frame `frame` of the composition, into
/// a new shape layer in its place and hide the text. The new layer has the transform, masks,
/// effects and times of the text. None if there are no letters. Also the new layer. `drawn` is
/// the layer with the text of this moment and the values that its expressions give.
pub fn to_shapes(
    p: &Project,
    at: LayerRef,
    frame: i64,
    drawn: Option<&Layer>,
) -> Option<(Vec<Command>, Id)> {
    let c = p.comp(at.comp)?;
    let l = c.layers.get(&at.layer)?;
    let LayerKind::Text { text, .. } = &drawn.unwrap_or(l).kind else {
        return None;
    };
    let tau = layer_time(l, c.settings.frame_rate.frame_to_time(frame));
    let choice = |name: &str| {
        let own = l.props.get(&path(&[props::TEXT, name]));
        match own
            .map(|p| mish_anim::value_at(p, tau))
            .or_else(|| text_default(name))
        {
            Some(Value::Enum(i)) => i,
            _ => 0,
        }
    };
    let join = match choice(props::STROKE_JOIN) {
        1 => LineJoin::Round,
        2 => LineJoin::Bevel,
        _ => LineJoin::Miter,
    };
    let above = choice(props::STROKE_ORDER) == 1;
    let id = p.peek_id();
    let mut next = id.0 + 1;
    let mut shapes = PropGroup::default();
    let mut new = Layer {
        name: trf("text-shapes-name", &[("name", l.name.as_str().into())]),
        kind: LayerKind::Shape,
        text_path: None,
        ..l.clone()
    };
    new.animators.clear();
    for name in [props::TEXT, props::ANIMATORS] {
        new.props.0.remove(name);
    }
    for letter in letter_shapes(drawn.unwrap_or(l), text, tau) {
        let end = mish_text::Step::Letter.next(text, letter.byte);
        let name = &text[letter.byte..end];
        let group = figure(&letter, name, join, above, &mut next, &mut shapes);
        // The first letter is the first in the list, and above the others as text has it below.
        new.shapes.push_back(group);
    }
    if new.shapes.is_empty() {
        return None;
    }
    new.props
        .0
        .insert(props::SHAPES.to_owned(), PropNode::Group(shapes));
    let index = c.order.iter().position(|o| *o == at.layer)?;
    let add = Command::AddLayer {
        comp: at.comp,
        id,
        index,
        layer: Box::new(new),
    };
    let hide = Command::SetSwitch {
        at,
        switch: Switch::Visible,
        on: false,
    };
    Some((vec![add, hide], id))
}

/// The group of a letter: its contours and what paints them. `all` gets the properties.
fn figure(
    letter: &LetterShape,
    name: &str,
    join: LineJoin,
    above: bool,
    next: &mut u64,
    all: &mut PropGroup,
) -> Shape {
    let mut make = |name: String, kind: ShapeKind, own: &[(&str, Value)]| {
        let shape = Shape::new(Id(*next), name, kind);
        *next += 1;
        let mut group = shape.kind.props();
        for (n, v) in own {
            if let Some(p) = group.get_mut(&[(*n).to_owned()]) {
                p.value = v.clone();
            }
        }
        all.0.insert(shape.id.0.to_string(), PropNode::Group(group));
        shape
    };
    let tr = crate::i18n::tr;
    let mut items: Vec<Shape> = to_beziers(&letter.path)
        .into_iter()
        .map(|p| {
            let own = [(props::PATH, Value::Path(p))];
            make(tr("shape-path").to_owned(), ShapeKind::Path, &own)
        })
        .collect();
    let fill = [(props::COLOR, Value::Color(letter.fill))];
    let fill = make(tr("shape-fill").to_owned(), FILL, &fill);
    let mut paint = vec![fill];
    if letter.width > 0.0 {
        let stroke = match STROKE {
            ShapeKind::Stroke {
                paint, cap, width, ..
            } => ShapeKind::Stroke {
                paint,
                cap,
                join,
                width,
            },
            other => other,
        };
        let own = [
            (props::COLOR, Value::Color(letter.stroke)),
            (props::STROKE_WIDTH, Value::Scalar(letter.width)),
        ];
        let stroke = make(tr("shape-stroke").to_owned(), stroke, &own);
        paint.insert(if above { 0 } else { 1 }, stroke);
    }
    items.extend(paint);
    let kind = ShapeKind::Group {
        items: items.into_iter().collect(),
    };
    make(name.to_owned(), kind, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::tests::text_doc;
    use mish_core::{Property, Time};
    use mish_render::vector::{shape_bounds, text_bounds};

    /// The box around what is drawn stays, and every letter has a group with its paint.
    #[test]
    fn a_text_becomes_a_group_for_each_letter() {
        let (mut doc, at) = text_doc("Oh é!");
        let give = |name: &str, v: Value| Command::InsertProperty {
            at,
            path: path(&[props::TEXT, name]),
            prop: Property::new(v),
        };
        for c in [
            give(props::STROKE_WIDTH, Value::Scalar(4.0)),
            give(props::STROKE_JOIN, Value::Enum(1)),
        ] {
            doc.apply(c).expect("applies");
        }
        let before = doc.project().clone();
        let (commands, id) = to_shapes(doc.project(), at, 0, None).expect("letters");
        for c in commands {
            doc.apply(c).expect("applies");
        }
        let c = doc.project().comp(at.comp).expect("comp");
        assert_eq!(c.order.iter().copied().collect::<Vec<_>>(), [id, at.layer]);
        let (new, old) = (&c.layers[&id], &c.layers[&at.layer]);
        assert!(new.switches.visible && !old.switches.visible);
        let names: Vec<&str> = new.shapes.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["O", "h", "é", "!"], "a space is nothing");
        // The ring of the O and its hole, the fill, and the line below it.
        let kinds: Vec<bool> = new.shapes[0]
            .items()
            .expect("a group")
            .iter()
            .map(|s| s.kind.is_path())
            .collect();
        assert_eq!(kinds, [true, true, false, false]);
        let a = shape_bounds(new, Time::ZERO).expect("shapes");
        let b = text_bounds(old, "Oh é!", Time::ZERO).expect("letters");
        let far = [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1];
        assert!(far.iter().all(|d| d.abs() < 0.01), "{a:?} {b:?}");
        assert_ne!(*doc.project(), before);
    }

    #[test]
    fn a_text_without_letters_makes_nothing() {
        let (doc, at) = text_doc("  \n ");
        assert!(to_shapes(doc.project(), at, 0, None).is_none());
    }
}
