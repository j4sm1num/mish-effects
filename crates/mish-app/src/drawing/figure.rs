// SPDX-License-Identifier: GPL-3.0-only
//! Rectangles, ellipses, polygons and stars drawn with a drag.

use super::*;
use crate::items::{Maker, path_of};
use mish_anim::drawing;
use mish_core::LayerKind;
use mish_core::Time;
use mish_core::drawing::{Shape, ShapeKind};
use mish_vector::geometry::{self, Polygon};

/// A drag that draws a figure.
#[derive(Clone, Debug)]
pub(super) struct Figure {
    kind: ShapeKind,
    /// Where it began, in the composition.
    from: Point,
    target: Target,
    /// From the composition to where the figure is drawn.
    back: Affine,
    made: Option<Made>,
    gesture: Gesture,
}

/// What a tool draws on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    /// A new shape layer.
    New,
    /// A shape layer; into one of its groups if that is selected.
    Shapes(Id, Option<Id>),
    Mask(Id),
}

/// What has been added to the project, and where its place is kept.
#[derive(Clone, Debug)]
struct Made {
    layer: Id,
    /// The mask, or the shape with the numbers of the figure.
    item: Item,
    /// The property with the middle of the figure; a mask has it in its path.
    place: Option<Vec<String>>,
}

/// A figure in numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Numbers {
    center: [f64; 2],
    size: [f64; 2],
    radius: f64,
    rotation: f64,
}

/// The figure of a drag between two points: from corner to corner, or with `middle` from its
/// middle, with `even` as high as wide. Polygons grow from their middle and turn after the
/// pointer, or stand upright with `even`.
fn numbers(kind: &ShapeKind, a: Point, b: Point, even: bool, middle: bool) -> Numbers {
    let d = b - a;
    if matches!(kind, ShapeKind::Polygon { .. }) {
        let turned = d.atan2().to_degrees() + 90.0;
        return Numbers {
            center: [a.x, a.y],
            size: [0.0; 2],
            radius: d.hypot(),
            rotation: if even { 0.0 } else { turned },
        };
    }
    let (center, size) = span(a, b, even, middle);
    Numbers {
        center,
        size,
        radius: 0.0,
        rotation: 0.0,
    }
}

/// The middle and the size of a rectangle dragged from `a` to `b`: from corner to corner, or
/// with `middle` from its middle, with `even` as high as wide.
pub(super) fn span(a: Point, b: Point, even: bool, middle: bool) -> ([f64; 2], [f64; 2]) {
    let d = b - a;
    let mut span = [d.x, d.y];
    if even {
        let long = d.x.abs().max(d.y.abs());
        span = span.map(|v| if v < 0.0 { -long } else { long });
    }
    let (center, k) = if middle {
        ([a.x, a.y], 2.0)
    } else {
        ([a.x + span[0] / 2.0, a.y + span[1] / 2.0], 1.0)
    };
    (center, span.map(|v| v.abs() * k))
}

impl Numbers {
    /// The properties of the shape that have them.
    fn values(&self, kind: &ShapeKind) -> Vec<(&'static str, Value)> {
        let mut out = match kind {
            ShapeKind::Polygon { .. } => vec![
                (props::OUTER_RADIUS, Value::Scalar(self.radius)),
                (props::ROTATION_Z, Value::Scalar(self.rotation)),
            ],
            _ => vec![(props::SIZE, Value::Vec2(self.size))],
        };
        if let ShapeKind::Polygon { star: true } = kind {
            out.push((props::INNER_RADIUS, Value::Scalar(self.radius / 2.0)));
        }
        out
    }

    /// The same figure as a path of its own.
    fn path(&self, kind: &ShapeKind) -> BezierPath {
        let path = match kind {
            ShapeKind::Rectangle => geometry::rectangle(self.size, self.center, 0.0),
            ShapeKind::Polygon { star } => geometry::polygon(&Polygon {
                points: 5.0,
                center: self.center,
                rotation: self.rotation,
                outer: self.radius,
                outer_roundness: 0.0,
                inner: star.then_some([self.radius / 2.0, 0.0]),
            }),
            _ => geometry::ellipse(self.size, self.center),
        };
        geometry::to_beziers(&path).pop().unwrap_or_default()
    }
}

/// What a tool would draw on: the topmost selected layer. None if that is locked.
pub(super) fn target(h: &Handles<'_>) -> Option<Target> {
    let mut layers = h.comp.layers_in_order();
    let Some((id, l)) = layers.find(|(id, _)| h.st.selected.contains(id)) else {
        return Some(Target::New);
    };
    if l.switches.lock {
        return None;
    }
    if l.kind == LayerKind::Shape {
        let chosen: Vec<Item> = h.st.items_of(id, l).into_iter().collect();
        let group = match chosen[..] {
            [Item::Shape(s)] if h.drawing.fresh != Some((id, chosen[0])) => {
                let s = mish_core::drawing::find(&l.shapes, s);
                s.filter(|s| s.items().is_some()).map(|s| s.id)
            }
            _ => None,
        };
        return Some(Target::Shapes(id, group));
    }
    // A null has nothing to cut out: the shape goes on a layer of its own above it.
    let picture = crate::timeline::has_picture(h.project, l);
    Some(if picture {
        Target::Mask(id)
    } else {
        Target::New
    })
}

/// From where the target draws to the composition.
pub(super) fn target_space(h: &Handles<'_>, t: Target) -> Option<Affine> {
    let (id, group) = match t {
        Target::New => return Some(Affine::IDENTITY),
        Target::Mask(id) => (id, None),
        Target::Shapes(id, group) => (id, group),
    };
    let l = h.drawn.layers.get(&id)?;
    let own = match group {
        Some(g) => mish_render::vector::group_space(l, g, layer_time(l, h.t))?,
        None => Affine::IDENTITY,
    };
    Some(affine(&h.world(id)) * own)
}

pub(super) fn cursor(ui: &Ui, area: &Response, target: Option<Target>) {
    if area.hovered() {
        ui.ctx().set_cursor_icon(match target {
            Some(_) => egui::CursorIcon::Crosshair,
            None => egui::CursorIcon::NotAllowed,
        });
    }
}

pub(super) fn input(ui: &Ui, area: &Response, h: &mut Handles<'_>, tool: Tool) -> bool {
    let target = target(h);
    cursor(ui, area, target);
    if h.drawing.grab.is_none() && finished(ui, h).1 {
        h.drawing.take(Tool::Select);
        return true;
    }
    if area.drag_started_by(PointerButton::Primary)
        && let Some(q) = ui.input(|i| i.pointer.press_origin())
        && let Some(target) = target
        && let Some(back) = target_space(h, target).and_then(|m| inverse(&m))
    {
        let kind = match tool {
            Tool::Rectangle => ShapeKind::Rectangle,
            Tool::Ellipse => ShapeKind::Ellipse,
            Tool::Star => ShapeKind::Polygon { star: true },
            _ => ShapeKind::Polygon { star: false },
        };
        h.drawing.grab = Some(Grab::Figure(Figure {
            kind,
            from: h.under(q),
            target,
            back,
            made: None,
            gesture: Gesture::fresh(),
        }));
    }
    true
}

pub(super) fn drag(h: &mut Handles<'_>, f: &mut Figure, q: Pos2, m: egui::Modifiers) {
    let (a, b) = (f.back * f.from, f.back * h.under(q));
    let n = numbers(&f.kind, a, b, m.shift, m.alt);
    let Some(made) = &f.made else {
        f.made = make(h, f, &n);
        return;
    };
    let at = h.at(made.layer);
    let there = |path: &Vec<String>| {
        let l = h.comp.layers.get(&made.layer)?;
        l.props.get(path)
    };
    let mut set: Vec<(Vec<String>, Value)> = Vec::new();
    if let Item::Mask(_) = made.item {
        let path = Value::Path(n.path(&f.kind));
        set.push((made.item.prop(props::PATH), path));
    } else {
        let values = n.values(&f.kind).into_iter();
        set.extend(values.map(|(name, v)| (made.item.prop(name), v)));
    }
    if let Some(place) = &made.place
        && let Some(p) = there(place)
    {
        let v = match p.value {
            Value::Vec3(_) => Value::Vec3([n.center[0], n.center[1], 0.0]),
            _ => Value::Vec2(n.center),
        };
        set.push((place.clone(), v));
    }
    let changed = |(path, v): &(Vec<String>, Value)| there(path).is_some_and(|p| p.value != *v);
    let commands: Vec<Command> = set
        .into_iter()
        .filter(changed)
        .map(|(path, value)| Command::SetValue { at, path, value })
        .collect();
    if !commands.is_empty() {
        let label = "cmd-new-shape".into();
        let set = Command::Batch { label, commands };
        h.edits.push((set, Some(f.gesture)));
    }
}

/// Add the figure to the project and select it.
fn make(h: &mut Handles<'_>, f: &Figure, n: &Numbers) -> Option<Made> {
    let values = n.values(&f.kind);
    let place = Value::Vec2(n.center);
    let (command, made, chosen) = match f.target {
        Target::Mask(layer) => {
            let l = h.comp.layers.get(&layer)?;
            let mut maker = Maker::new(h.project.peek_id(), Some(l), h.drawing.style);
            let (add, item) = maker.mask(h.at(layer), l, n.path(&f.kind));
            let made = Made {
                layer,
                item,
                place: None,
            };
            (add, made, Some(item))
        }
        Target::Shapes(layer, into) => {
            let l = h.comp.layers.get(&layer)?;
            let mut maker = Maker::new(h.project.peek_id(), Some(l), h.drawing.style);
            // On its own into a group: the paint there is for all of its paths.
            let (mut shape, mut own) = match into {
                Some(_) => maker.shape(f.kind.clone(), &values),
                None => maker.figure(f.kind.clone(), &values),
            };
            let top = Item::Shape(shape.id);
            let id = shape.id.0.to_string();
            if let Some(p) = own.get_mut(&[id, props::POSITION.to_owned()]) {
                p.value = place;
            }
            shape.visible = true;
            let made = Made {
                layer,
                item: Item::Shape(path_of(&shape)?),
                place: Some(top.prop(props::POSITION)),
            };
            let add = Command::AddShape {
                at: h.at(layer),
                parent: into,
                index: 0,
                shape,
                props: own,
            };
            (add, made, Some(top))
        }
        Target::New => {
            let layer = h.project.peek_id();
            let mut maker = Maker::new(Id(layer.0 + 1), None, h.drawing.style);
            let figure = maker.figure(f.kind.clone(), &values);
            let made = Made {
                layer,
                item: Item::Shape(path_of(&figure.0)?),
                place: Some(mish_core::property::path(&[
                    props::TRANSFORM,
                    props::POSITION,
                ])),
            };
            (new_layer(h, layer, figure, n.center), made, None)
        }
    };
    h.edits.push((command, Some(f.gesture)));
    match chosen {
        Some(item) => {
            h.st.choose_items(made.layer, [item]);
            h.drawing.fresh = Some((made.layer, item));
        }
        None => h.st.choose([made.layer]),
    }
    Some(made)
}

/// The command that adds a shape layer with one shape, its middle at `at`, above the topmost
/// selected layer.
pub(super) fn new_layer(
    h: &Handles<'_>,
    id: Id,
    (shape, own): (Shape, mish_core::property::PropGroup),
    at: [f64; 2],
) -> Command {
    let mut l = empty_layer(h.comp, at);
    for (path, prop) in own.walk() {
        let path = [&[props::SHAPES.to_owned()], &path[..]].concat();
        l.props.insert(&path, prop.clone());
    }
    l.shapes.push_back(shape);
    let top = h.comp.order.iter().position(|l| h.st.selected.contains(l));
    Command::AddLayer {
        comp: h.comp_id,
        id,
        index: top.unwrap_or(0),
        layer: Box::new(l),
    }
}

/// A shape layer without shapes, as long as the composition.
pub fn empty_layer(comp: &mish_core::Comp, at: [f64; 2]) -> Layer {
    let taken = |n: &String| comp.layers.values().any(|l| l.name == *n);
    let named = |n: i64| crate::i18n::trf("shape-default-name", &[("n", n.into())]);
    let name = (1..).map(named).find(|n| !taken(n)).unwrap_or_default();
    let mut l = Layer::new(name, LayerKind::Shape, Time::ZERO, comp.settings.duration);
    let place = mish_core::property::path(&[props::TRANSFORM, props::POSITION]);
    if let Some(p) = l.props.get_mut(&place) {
        p.value = Value::Vec3([at[0], at[1], 0.0]);
    }
    l
}

/// The mask that covers a rectangle of its layer.
pub fn full_mask(next: Id, at: LayerRef, l: &Layer, r: [f64; 4]) -> (Command, Item) {
    let size = [r[2] - r[0], r[3] - r[1]];
    let center = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    let path = geometry::to_beziers(&geometry::rectangle(size, center, 0.0));
    let path = path.into_iter().next().unwrap_or_default();
    Maker::new(next, Some(l), Style::default()).mask(at, l, path)
}

/// Whether the layer still has what was made.
pub(super) fn there(h: &Handles<'_>, id: Id, item: Item) -> bool {
    let l = h.comp.layers.get(&id);
    l.is_some_and(|l| !l.switches.lock && drawing::is_free(l, item))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_makes_a_figure() {
        let (a, b) = (Point::new(10.0, 20.0), Point::new(-30.0, 40.0));
        let of = |even, middle| numbers(&ShapeKind::Rectangle, a, b, even, middle);
        let n = of(false, false);
        assert_eq!((n.center, n.size), ([-10.0, 30.0], [40.0, 20.0]));
        let n = of(true, false);
        assert_eq!((n.center, n.size), ([-10.0, 40.0], [40.0, 40.0]));
        let n = of(false, true);
        assert_eq!((n.center, n.size), ([10.0, 20.0], [80.0, 40.0]));
        assert_eq!(n.path(&ShapeKind::Rectangle).vertices[0], [50.0, 0.0]);

        let star = ShapeKind::Polygon { star: true };
        let n = numbers(&star, a, Point::new(40.0, 60.0), false, false);
        assert_eq!((n.center, n.radius), ([10.0, 20.0], 50.0));
        let path = n.path(&star);
        assert!(path.closed && path.vertices.len() == 10);
        // Its first corner is under the pointer.
        let [x, y] = path.vertices[0];
        assert!((x - 40.0).abs() < 1e-9 && (y - 60.0).abs() < 1e-9);
        assert_eq!(numbers(&star, a, b, true, false).rotation, 0.0);
        assert_eq!(n.values(&star).len(), 3);
    }
}
