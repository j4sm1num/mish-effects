// SPDX-License-Identifier: GPL-3.0-only
//! Drawing in the viewer: the tools that make masks and shapes, and the paths of the
//! selected layers with their vertices and tangents.
//!
//! On a layer with a picture the tools draw masks; on a shape layer they draw shapes, and
//! where nothing is selected a new shape layer. The text tool always makes layers of its own.
//! A drag is one step to undo.

use crate::actions::{Action, Keymap};
use crate::handles::{Affine2, Handles};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::items::Style;
use crate::widgets;
use crate::widgets::Marks as _;
use egui::{CornerRadius, PointerButton, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2};
use mish_anim::drawing::Item;
use mish_anim::time::layer_time;
use mish_core::layer::props;
use mish_core::value::{BezierPath, Value};
use mish_core::{Command, Gesture, Id, Layer, LayerRef, Property};
use mish_vector::kurbo::{Affine, Point};

pub mod convert;
pub mod edit;
mod figure;
pub mod frame;
mod paths;
mod pen;
pub mod soft;
mod text;
pub mod text_shapes;
mod writing;

pub use figure::{empty_layer, full_mask};
pub use paths::delete_vertices;

/// How near the pointer has to be to a vertex or a path, in points.
const NEAR: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Pen,
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    Text,
}

impl Tool {
    const ALL: [Tool; 7] = [
        Tool::Select,
        Tool::Pen,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::Polygon,
        Tool::Star,
        Tool::Text,
    ];

    pub fn action(self) -> Action {
        match self {
            Tool::Select => Action::ToolSelect,
            Tool::Pen => Action::ToolPen,
            Tool::Rectangle => Action::ToolRectangle,
            Tool::Ellipse => Action::ToolEllipse,
            Tool::Polygon => Action::ToolPolygon,
            Tool::Star => Action::ToolStar,
            Tool::Text => Action::ToolText,
        }
    }

    /// The tool that an action takes up.
    pub fn of(a: Action) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.action() == a)
    }

    fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::Pen => Icon::Pen,
            Tool::Rectangle => Icon::Rectangle,
            Tool::Ellipse => Icon::Ellipse,
            Tool::Polygon => Icon::Polygon,
            Tool::Star => Icon::Star,
            Tool::Text => Icon::Text,
        }
    }
}

/// The tool in use and what it is doing.
#[derive(Clone, Debug, Default)]
pub struct Drawing {
    tool: Tool,
    /// Enter and Escape are for the tool: no window, menu or text has them in this frame.
    pub keys: bool,
    pub style: Style,
    /// The open path that the pen goes on with.
    pen: Option<(Id, Item)>,
    /// The figure drawn last. It is selected, but the next one does not go into it.
    fresh: Option<(Id, Item)>,
    grab: Option<Grab>,
    /// The text that is written in the viewer.
    writing: Option<writing::Writing>,
}

/// What a drag does.
#[derive(Clone, Debug)]
enum Grab {
    Figure(figure::Figure),
    Move(paths::Move),
    Tangent(paths::Tangent),
    Frame(frame::Frame),
    Feather(soft::Pull),
    Text(text::Draw),
    TextBox(Box<text::Pull>),
}

impl Drawing {
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// The keyboard writes in the viewer.
    pub fn is_writing(&self, ctx: &egui::Context) -> bool {
        self.writing
            .as_ref()
            .is_some_and(|w| writing::has_keys(ctx, w))
    }

    /// Something is being dragged.
    pub fn is_busy(&self) -> bool {
        self.grab.is_some()
    }

    /// Take up a tool. The path being drawn is done.
    pub fn take(&mut self, tool: Tool) {
        self.tool = tool;
        self.pen = None;
        self.grab = None;
        self.writing = None;
    }
}

/// A map of the viewer in the form the paths are drawn with.
fn affine(m: &Affine2) -> Affine {
    Affine::new([m.a, m.d, m.b, m.e, m.c, m.f])
}

fn point(p: [f64; 2]) -> Point {
    Point::new(p[0], p[1])
}

/// A direction or a distance under a map, without its shift.
fn along(m: &Affine, v: [f64; 2]) -> [f64; 2] {
    let c = m.as_coeffs();
    [c[0] * v[0] + c[2] * v[1], c[1] * v[0] + c[3] * v[1]]
}

/// The way back, if the map leaves something of what it maps.
fn inverse(m: &Affine) -> Option<Affine> {
    let det = m.determinant();
    (det.is_finite() && det.abs() > 1e-12).then(|| m.inverse())
}

impl Handles<'_> {
    /// From composition pixels to the screen.
    fn to_screen(&self) -> Affine {
        let at = self.img.min;
        Affine::translate((f64::from(at.x), f64::from(at.y)))
            * Affine::scale_non_uniform(self.scale.x.into(), self.scale.y.into())
    }

    /// Where the pointer is in the composition.
    fn under(&self, q: Pos2) -> Point {
        let d = (q - self.img.min) / self.scale;
        Point::new(d.x.into(), d.y.into())
    }

    /// From the space the path of a mask or a shape is in to the composition.
    fn space(&self, id: Id, item: Item) -> Option<Affine> {
        let l = self.drawn.layers.get(&id)?;
        let world = affine(&self.world(id));
        match item {
            Item::Mask(_) => Some(world),
            Item::Shape(s) => {
                let own = mish_render::vector::shape_space(l, s, layer_time(l, self.t))?;
                Some(world * own)
            }
            // These have no path.
            Item::Effect(_) | Item::Animator(_) => None,
        }
    }

    /// The path of a mask or a shape as it is now, with its property.
    fn path(&self, id: Id, item: Item) -> Option<(&Property, BezierPath)> {
        let l = self.comp.layers.get(&id)?;
        let prop = l.props.get(&item.prop(props::PATH))?;
        match mish_anim::value_at(prop, layer_time(l, self.t)) {
            Value::Path(p) => Some((prop, p)),
            _ => None,
        }
    }

    /// Change the path of a mask or a shape at the current time.
    fn set_path(&mut self, id: Id, item: Item, path: BezierPath, gesture: Gesture) {
        let Some(l) = self.comp.layers.get(&id) else {
            return;
        };
        let name = item.prop(props::PATH);
        if let Some(prop) = l.props.get(&name) {
            let tau = layer_time(l, self.t);
            let v = Value::Path(path);
            let set = crate::properties::set_command(self.at(id), &name, prop, tau, v);
            self.edits.push((set, Some(gesture)));
        }
    }

    /// Change the number of vertices of a path, in all keyframes that have as many as now.
    fn reshape(&mut self, id: Id, item: Item, gesture: Gesture, f: impl Fn(&mut BezierPath)) {
        let at: LayerRef = self.at(id);
        if let Some((prop, now)) = self.path(id, item) {
            let prop = edit::vertices_everywhere(prop, &now, f);
            let path = item.prop(props::PATH);
            let set = Command::SetProperty { at, path, prop };
            self.edits.push((set, Some(gesture)));
        }
    }
}

/// Let the tool act on the pointer. True if a click or a drag on the image is its own and
/// means nothing to the layers.
pub fn input(ui: &mut Ui, area: &Response, h: &mut Handles<'_>) -> bool {
    let tool = h.drawing.tool;
    let q = ui.input(|i| i.pointer.interact_pos());
    let taken = match tool {
        Tool::Select => paths::take(ui, area, h),
        Tool::Pen => pen::input(ui, area, h),
        Tool::Text => text::input(ui, area, h),
        _ => figure::input(ui, area, h, tool),
    };
    // A drag goes on until the button is up; the last move can come together with that.
    let (down, released, m) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.modifiers,
        )
    });
    if let Some(mut grab) = h.drawing.grab.take() {
        if let Some(q) = q
            && (down || released)
        {
            match &mut grab {
                Grab::Figure(f) => figure::drag(h, f, q, m),
                Grab::Move(g) => paths::drag(h, g, q, m.shift),
                Grab::Tangent(g) => paths::pull(h, g, q),
                Grab::Frame(f) => frame::drag(h, f, q, m),
                Grab::Feather(f) => soft::pull(h, f, q),
                Grab::Text(d) => text::draw(h, d, q, m),
                Grab::TextBox(p) => text::pull(h, p, q),
            }
        }
        if down {
            h.drawing.grab = Some(grab);
        }
    }
    taken || h.drawing.grab.is_some()
}

/// Draw the paths of the selected layers and let their vertices be moved.
pub fn show(ui: &mut Ui, area: &Response, h: &mut Handles<'_>) {
    frame::show(ui, h);
    text::show(ui, h);
    writing::show(ui, h);
    paths::show(ui, h);
    if h.drawing.tool == Tool::Pen {
        pen::preview(ui, area, h);
    }
}

/// The tools down the left side of the viewer. Returns the action of one that was clicked.
pub fn strip(
    ui: &mut Ui,
    rect: Rect,
    d: &mut Drawing,
    keymap: &Keymap,
    encoded: bool,
) -> Option<Action> {
    let p = widgets::palette(ui);
    ui.painter().rect_filled(rect, CornerRadius::ZERO, p.panel);
    ui.painter().line_segment(
        [rect.right_top(), rect.right_bottom()],
        Stroke::new(1.0, p.line),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(1.0, 4.0)))
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.y = 2.0;
    let ui = &mut child;
    let mut out = None;
    for t in Tool::ALL {
        let a = t.action();
        let name = tr(a.label_key());
        let tip = match keymap.first(a) {
            Some(c) => format!("{name} ({})", c.text()),
            None => name.to_owned(),
        };
        if widgets::toggle(ui, t.icon(), d.tool == t, &tip).clicked() {
            out = Some(a);
        }
    }
    ui.add_space(6.0);
    let style = &mut d.style;
    let what = (tr("shape-fill"), tr("tool-fill"));
    paint_button(
        ui,
        what,
        true,
        &mut style.fill,
        &mut style.fill_color,
        None,
        encoded,
    );
    let what = (tr("shape-stroke"), tr("tool-stroke"));
    let width = Some(&mut style.width);
    paint_button(
        ui,
        what,
        false,
        &mut style.stroke,
        &mut style.stroke_color,
        width,
        encoded,
    );
    out
}

/// How new shapes are filled or outlined: a chip with the colour, and a window under it.
fn paint_button(
    ui: &mut Ui,
    (name, tip): (&str, &str),
    solid: bool,
    on: &mut bool,
    color: &mut [f64; 4],
    width: Option<&mut f64>,
    encoded: bool,
) {
    let p = widgets::palette(ui);
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(4), p.hover);
    }
    let chip = Rect::from_center_size(r.center(), Vec2::splat(14.0));
    let shown = crate::colour::on_screen(*color, encoded);
    if !*on {
        let line = Stroke::new(1.0, p.text_faint);
        let inside = egui::StrokeKind::Inside;
        ui.painter()
            .rect_stroke(chip, CornerRadius::same(2), line, inside);
        icons::paint(ui, Icon::Close, chip.shrink(1.0), p.text_faint);
    } else if solid {
        ui.painter().rect_filled(chip, CornerRadius::same(2), shown);
    } else {
        let line = Stroke::new(3.5, shown);
        let inside = egui::StrokeKind::Inside;
        ui.painter()
            .rect_stroke(chip, CornerRadius::same(2), line, inside);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, tip));
    let resp = resp.on_hover_text(tip);
    egui::Popup::menu(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.horizontal(|ui| {
                ui.check(on, name);
                if let Some(width) = width {
                    let label = tr("prop-stroke-width");
                    let fmt = crate::properties::format_of("prop-stroke-width");
                    let id = egui::Id::unique("tool_stroke_width");
                    let field = crate::fields::number(ui, id, *width, fmt, 64.0, false, label);
                    if let Some(c) = field {
                        *width = c.value;
                    }
                }
            });
            ui.add_space(4.0);
            let id = egui::Id::unique(("tool_color", solid));
            if let Some(c) = crate::colour::picker(ui, id, *color, encoded, true) {
                *color = c;
                *on = true;
            }
        });
}

/// Whether Enter and Escape were pressed for the tool.
fn finished(ui: &Ui, h: &Handles<'_>) -> (bool, bool) {
    let ours = h.drawing.keys && !ui.ctx().text_edit_focused();
    let pressed = |key| ours && ui.input(|i| i.key_pressed(key));
    (pressed(egui::Key::Enter), pressed(egui::Key::Escape))
}

/// A press of the primary button on the image itself, not on something over it.
fn pressed(ui: &Ui, area: &Response) -> Option<Pos2> {
    let (now, q) = ui.input(|i| {
        let now = i.pointer.button_pressed(PointerButton::Primary);
        (now, i.pointer.interact_pos())
    });
    let ours = now && area.is_pointer_button_down_on() && !egui::Popup::is_any_open(ui.ctx());
    q.filter(|_| ours)
}

fn on_screen(p: Point) -> Pos2 {
    pos2(p.x as f32, p.y as f32)
}
