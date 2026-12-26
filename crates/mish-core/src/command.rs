// SPDX-License-Identifier: GPL-3.0-only
//! Commands: the only way to change a project.
//!
//! A command either applies completely and leaves a valid project, or fails and changes
//! nothing. Commands carry every id they create, so replaying a list of commands is
//! deterministic (the crash journal relies on this).

use crate::Id;
use crate::animator::Animator;
use crate::drawing::{self, Mask, Shape, ShapeKind};
use crate::effect::Effect;
use crate::layer::{
    AutoOrient, BlendMode, Layer, LayerKind, Marker, Stretch, Switch, TextPath, TrackMatte, props,
};
use crate::project::{
    Comp, CompSettings, Footage, Guide, Item, ItemKind, Project, ProjectSettings,
};
use crate::property::{Expression, Keyframe, PropGroup, PropNode, Property};
use crate::time::Time;
use crate::validate;
use crate::value::{Value, ValueKind};
use serde::{Deserialize, Serialize};

/// A layer inside a composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LayerRef {
    pub comp: Id,
    pub layer: Id,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    SetProjectSettings {
        settings: ProjectSettings,
    },

    AddFolder {
        id: Id,
        name: String,
        parent: Option<Id>,
    },
    AddFootage {
        id: Id,
        name: String,
        parent: Option<Id>,
        footage: Footage,
    },
    AddComp {
        id: Id,
        name: String,
        parent: Option<Id>,
        settings: CompSettings,
    },
    RenameItem {
        id: Id,
        name: String,
    },
    MoveItem {
        id: Id,
        parent: Option<Id>,
    },
    /// Fails if the item is used by a layer, or is a folder that is not empty.
    RemoveItem {
        id: Id,
    },
    SetFootage {
        id: Id,
        footage: Footage,
    },

    SetCompSettings {
        comp: Id,
        settings: CompSettings,
    },
    SetWorkArea {
        comp: Id,
        range: [Time; 2],
    },
    SetCompMarkers {
        comp: Id,
        markers: Vec<Marker>,
    },
    SetGuides {
        comp: Id,
        guides: Vec<Guide>,
    },

    /// Insert a layer at `index` in the stacking order (0 = top).
    AddLayer {
        comp: Id,
        id: Id,
        index: usize,
        layer: Box<Layer>,
    },
    /// Children are unparented; layer references to it become empty.
    RemoveLayer {
        at: LayerRef,
    },
    MoveLayer {
        at: LayerRef,
        index: usize,
    },
    RenameLayer {
        at: LayerRef,
        name: String,
    },
    SetLayerLabel {
        at: LayerRef,
        label: u8,
    },
    SetLayerKind {
        at: LayerRef,
        kind: LayerKind,
    },
    SetSwitch {
        at: LayerRef,
        switch: Switch,
        on: bool,
    },
    SetParent {
        at: LayerRef,
        parent: Option<Id>,
    },
    SetTiming {
        at: LayerRef,
        in_point: Time,
        out_point: Time,
        start_time: Time,
        stretch: Stretch,
    },
    SetAutoOrient {
        at: LayerRef,
        mode: AutoOrient,
    },
    SetBlendMode {
        at: LayerRef,
        mode: BlendMode,
    },
    /// Use another layer of the same composition as this layer's matte, or none.
    SetTrackMatte {
        at: LayerRef,
        matte: Option<TrackMatte>,
    },
    SetPreserveTransparency {
        at: LayerRef,
        on: bool,
    },
    SetLayerMarkers {
        at: LayerRef,
        markers: Vec<Marker>,
    },
    /// Switch between one spatial `position` and `position_x/y/z`. `position` holds the
    /// new properties: one Vec3 when joining, three scalars (x, y, z) when separating.
    SetPositionSeparated {
        at: LayerRef,
        separated: bool,
        position: Vec<Property>,
    },

    /// Set the static value of a property.
    SetValue {
        at: LayerRef,
        path: Vec<String>,
        value: Value,
    },
    /// Add a keyframe, replacing one at the same time.
    SetKey {
        at: LayerRef,
        path: Vec<String>,
        key: Keyframe,
    },
    RemoveKey {
        at: LayerRef,
        path: Vec<String>,
        time: Time,
    },
    /// Give a property an expression, change it, or take it away.
    SetExpression {
        at: LayerRef,
        path: Vec<String>,
        expression: Option<Expression>,
    },
    /// Replace a whole property (value and keys). Kind and spatiality must not change.
    SetProperty {
        at: LayerRef,
        path: Vec<String>,
        prop: Property,
    },
    InsertProperty {
        at: LayerRef,
        path: Vec<String>,
        prop: Property,
    },
    RemoveProperty {
        at: LayerRef,
        path: Vec<String>,
    },

    /// Put a mask at `index` in the layer's list, with its properties by name.
    AddMask {
        at: LayerRef,
        index: usize,
        mask: Mask,
        props: PropGroup,
    },
    RemoveMask {
        at: LayerRef,
        mask: Id,
    },
    MoveMask {
        at: LayerRef,
        mask: Id,
        index: usize,
    },
    /// Everything of a mask that is not a property: name, mode, inverted, locked, colour.
    SetMask {
        at: LayerRef,
        mask: Mask,
    },
    /// Put a shape at `index` in the group `parent`, or in the layer's own list. `props` has
    /// a group of properties for it and for each shape in it, named by their ids.
    AddShape {
        at: LayerRef,
        parent: Option<Id>,
        index: usize,
        shape: Shape,
        props: PropGroup,
    },
    RemoveShape {
        at: LayerRef,
        shape: Id,
    },
    MoveShape {
        at: LayerRef,
        shape: Id,
        parent: Option<Id>,
        index: usize,
    },
    /// Name, visibility and kind of a shape. A group stays a group and keeps its shapes, a
    /// path stays a path; properties that only the old kind has go, and new ones come.
    SetShape {
        at: LayerRef,
        shape: Shape,
    },

    /// Put an effect at `index` in the layer's list, with its parameters by name. Those that
    /// are missing count as their defaults.
    AddEffect {
        at: LayerRef,
        index: usize,
        effect: Effect,
        props: PropGroup,
    },
    RemoveEffect {
        at: LayerRef,
        effect: Id,
    },
    MoveEffect {
        at: LayerRef,
        effect: Id,
        index: usize,
    },
    /// The name of an effect and whether it is on. It stays the same kind of effect.
    SetEffect {
        at: LayerRef,
        effect: Effect,
    },

    /// Put an animator at `index` in the list of a text. `props` has the properties of it and of
    /// its selectors, each in a group named by its id; those that are missing count as their
    /// defaults.
    AddAnimator {
        at: LayerRef,
        index: usize,
        animator: Animator,
        props: PropGroup,
    },
    RemoveAnimator {
        at: LayerRef,
        animator: Id,
    },
    MoveAnimator {
        at: LayerRef,
        animator: Id,
        index: usize,
    },
    /// All that does not change over time: names, switches and selectors. A selector that is no
    /// longer there takes its properties with it; those of a new one are in `props`.
    SetAnimator {
        at: LayerRef,
        animator: Animator,
        props: PropGroup,
    },

    /// Put a text on a mask of its layer, or back on a straight line.
    SetTextPath {
        at: LayerRef,
        path: Option<TextPath>,
    },

    /// Several commands as one undo step. All apply or none.
    Batch {
        label: String,
        commands: Vec<Command>,
    },
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum CmdError {
    #[error("no item {0}")]
    NoItem(Id),
    #[error("item {0} is not a composition")]
    NotComp(Id),
    #[error("item {0} is not a folder")]
    NotFolder(Id),
    #[error("item {0} is not footage")]
    NotFootage(Id),
    #[error("no layer {1} in composition {0}")]
    NoLayer(Id, Id),
    #[error("id {0} is already in use")]
    IdInUse(Id),
    #[error("no property {0}")]
    NoProperty(String),
    #[error("property {0} already exists")]
    PropertyExists(String),
    #[error("expected a {expected:?} value, got {got:?}")]
    WrongKind { expected: ValueKind, got: ValueKind },
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("this change would create a cycle")]
    Cycle,
    #[error("item {0} is used by a layer")]
    InUse(Id),
    #[error("folder {0} is not empty")]
    FolderNotEmpty(Id),
    #[error("layer {0} is locked")]
    Locked(Id),
}

impl Command {
    /// The undo menu entry, as a translation key: the app turns `cmd-*` keys into text.
    /// A batch carries its own key.
    pub fn label(&self) -> String {
        use Command::*;
        match self {
            SetProjectSettings { .. } => "cmd-project-settings",
            AddFolder { .. } => "cmd-new-folder",
            AddFootage { .. } => "cmd-import",
            AddComp { .. } => "cmd-new-composition",
            RenameItem { .. } | RenameLayer { .. } => "cmd-rename",
            MoveItem { .. } => "cmd-move-item",
            RemoveItem { .. } => "cmd-delete-item",
            SetFootage { .. } => "cmd-interpret-footage",
            SetCompSettings { .. } => "cmd-composition-settings",
            SetWorkArea { .. } => "cmd-work-area",
            SetCompMarkers { .. } | SetLayerMarkers { .. } => "cmd-markers",
            SetGuides { .. } => "cmd-guides",
            AddLayer { .. } => "cmd-new-layer",
            RemoveLayer { .. } => "cmd-delete-layer",
            MoveLayer { .. } => "cmd-reorder-layers",
            SetLayerLabel { .. } => "cmd-label",
            SetLayerKind { .. } => "cmd-replace-source",
            SetSwitch { .. } => "cmd-layer-switch",
            SetParent { .. } => "cmd-parent",
            SetTiming { .. } => "cmd-layer-timing",
            SetAutoOrient { .. } => "cmd-auto-orient",
            SetBlendMode { .. } => "cmd-blending-mode",
            SetTrackMatte { .. } => "cmd-track-matte",
            SetPreserveTransparency { .. } => "cmd-preserve-transparency",
            SetPositionSeparated { .. } => "cmd-separate-dimensions",
            SetValue { .. } | SetProperty { .. } => "cmd-change-value",
            SetExpression { .. } => "cmd-expression",
            SetKey { .. } => "cmd-keyframe",
            RemoveKey { .. } => "cmd-delete-keyframe",
            InsertProperty { .. } => "cmd-add-property",
            RemoveProperty { .. } => "cmd-remove-property",
            AddMask { .. } => "cmd-new-mask",
            RemoveMask { .. } => "cmd-delete-mask",
            MoveMask { .. } | SetMask { .. } => "cmd-mask",
            AddShape { .. } => "cmd-new-shape",
            RemoveShape { .. } => "cmd-delete-shape",
            MoveShape { .. } | SetShape { .. } => "cmd-shape",
            AddEffect { .. } => "cmd-new-effect",
            RemoveEffect { .. } => "cmd-delete-effect",
            MoveEffect { .. } | SetEffect { .. } => "cmd-effect",
            SetTextPath { .. } => "cmd-text-path",
            AddAnimator { .. } => "cmd-new-animator",
            RemoveAnimator { .. } => "cmd-delete-animator",
            MoveAnimator { .. } | SetAnimator { .. } => "cmd-animator",
            Batch { label, .. } => return label.clone(),
        }
        .to_owned()
    }

    /// Apply to `project`. On error the project is unchanged.
    pub fn apply(&self, project: &mut Project) -> Result<(), CmdError> {
        let mut next = project.clone();
        apply_one(self, &mut next)?;
        *project = next;
        Ok(())
    }
}

fn apply_one(cmd: &Command, p: &mut Project) -> Result<(), CmdError> {
    use Command::*;
    match cmd {
        SetProjectSettings { settings } => {
            validate::project_settings(settings)?;
            p.settings = settings.clone();
        }
        AddFolder { id, name, parent } => add_item(p, *id, name, *parent, ItemKind::Folder)?,
        AddFootage {
            id,
            name,
            parent,
            footage,
        } => {
            validate::footage(footage)?;
            add_item(p, *id, name, *parent, ItemKind::Footage(footage.clone()))?;
        }
        AddComp {
            id,
            name,
            parent,
            settings,
        } => {
            validate::comp_settings(settings)?;
            add_item(
                p,
                *id,
                name,
                *parent,
                ItemKind::Comp(Comp::new(settings.clone())),
            )?;
        }
        RenameItem { id, name } => {
            validate::name(name)?;
            item_mut(p, *id)?.name = name.clone();
        }
        MoveItem { id, parent } => {
            item(p, *id)?;
            check_folder(p, *parent)?;
            if let Some(f) = parent
                && folder_reaches(p, *f, *id)
            {
                return Err(CmdError::Cycle);
            }
            item_mut(p, *id)?.parent = *parent;
        }
        RemoveItem { id } => {
            let it = item(p, *id)?;
            if matches!(it.kind, ItemKind::Folder)
                && p.items.values().any(|i| i.parent == Some(*id))
            {
                return Err(CmdError::FolderNotEmpty(*id));
            }
            if p.item_is_used(*id) {
                return Err(CmdError::InUse(*id));
            }
            p.items.remove(id);
        }
        SetFootage { id, footage } => {
            validate::footage(footage)?;
            match &mut item_mut(p, *id)?.kind {
                ItemKind::Footage(f) => *f = footage.clone(),
                _ => return Err(CmdError::NotFootage(*id)),
            }
        }
        SetCompSettings { comp, settings } => {
            validate::comp_settings(settings)?;
            let c = comp_mut(p, *comp)?;
            c.settings = settings.clone();
            let end = settings.duration;
            c.work_area = c.work_area.map(|t| t.min(end));
            // It was all after the new end: nothing would play or be rendered.
            if c.work_area[0] >= c.work_area[1] {
                c.work_area = [Time::ZERO, end];
            }
        }
        SetWorkArea { comp, range } => {
            let c = comp_mut(p, *comp)?;
            if !(Time::ZERO <= range[0] && range[0] < range[1] && range[1] <= c.settings.duration) {
                return Err(CmdError::Invalid(
                    "work area outside the composition".into(),
                ));
            }
            c.work_area = *range;
        }
        SetCompMarkers { comp, markers } => {
            validate::markers(markers)?;
            comp_mut(p, *comp)?.markers = markers.iter().cloned().collect();
        }
        SetGuides { comp, guides } => {
            if guides.iter().any(|g| !g.position.is_finite()) {
                return Err(CmdError::Invalid("guide position is not a number".into()));
            }
            comp_mut(p, *comp)?.guides = guides.iter().copied().collect();
        }
        AddLayer {
            comp,
            id,
            index,
            layer,
        } => {
            free_id(p, *id)?;
            let c = comp_ref(p, *comp)?;
            if *index > c.order.len() {
                return Err(CmdError::Invalid(format!(
                    "layer index {index} out of range"
                )));
            }
            let mut c = c.clone();
            c.layers.insert(*id, (**layer).clone());
            c.order.insert(*index, *id);
            validate::layer(p, *comp, &c, *id)?;
            *comp_mut(p, *comp)? = c;
            // Above those of its masks, shapes and effects too: the next ones of the layer get
            // new ids.
            let shapes = layer.shapes.iter().flat_map(|s| s.walk()).map(|s| s.id);
            let own = layer.masks.iter().map(|m| m.id).chain(shapes);
            let own = own.chain(layer.effects.iter().map(|e| e.id));
            let last = own.max().map_or(id.0, |own| own.0.max(id.0));
            p.next_id = p.next_id.max(last.saturating_add(1));
        }
        RemoveLayer { at } => {
            unlocked(p, *at)?;
            let c = comp_mut(p, at.comp)?;
            c.layers.remove(&at.layer);
            crate::vector::retain(&mut c.order, |l| *l != at.layer);
            let ids: Vec<Id> = c.layers.keys().copied().collect();
            for id in ids {
                if let Some(l) = c.layers.get_mut(&id) {
                    if l.parent == Some(at.layer) {
                        l.parent = None;
                    }
                    if l.track_matte.is_some_and(|m| m.layer == at.layer) {
                        l.track_matte = None;
                    }
                    clear_layer_refs(l, at.layer);
                }
            }
        }
        MoveLayer { at, index } => {
            unlocked(p, *at)?;
            let c = comp_mut(p, at.comp)?;
            if *index >= c.order.len() {
                return Err(CmdError::Invalid(format!(
                    "layer index {index} out of range"
                )));
            }
            crate::vector::retain(&mut c.order, |l| *l != at.layer);
            c.order.insert(*index, at.layer);
        }
        RenameLayer { at, name } => {
            validate::name(name)?;
            edit_layer(p, *at, |l| {
                l.name = name.clone();
                Ok(())
            })?;
        }
        SetLayerLabel { at, label } => edit_layer(p, *at, |l| {
            l.label = *label;
            Ok(())
        })?,
        SetLayerKind { at, kind } => edit_layer(p, *at, |l| {
            l.kind = kind.clone();
            Ok(())
        })?,
        SetSwitch { at, switch, on } => {
            // Switches work on locked layers too (that is how a layer is unlocked).
            let c = comp_mut(p, at.comp)?;
            let l = c
                .layers
                .get_mut(&at.layer)
                .ok_or(CmdError::NoLayer(at.comp, at.layer))?;
            l.switches.set(*switch, *on);
        }
        SetParent { at, parent } => edit_layer(p, *at, |l| {
            l.parent = *parent;
            Ok(())
        })?,
        SetTiming {
            at,
            in_point,
            out_point,
            start_time,
            stretch,
        } => edit_layer(p, *at, |l| {
            l.in_point = *in_point;
            l.out_point = *out_point;
            l.start_time = *start_time;
            l.stretch = *stretch;
            Ok(())
        })?,
        SetAutoOrient { at, mode } => edit_layer(p, *at, |l| {
            l.auto_orient = *mode;
            Ok(())
        })?,
        SetBlendMode { at, mode } => edit_layer(p, *at, |l| {
            l.blend_mode = *mode;
            Ok(())
        })?,
        SetTrackMatte { at, matte } => edit_layer(p, *at, |l| {
            l.track_matte = *matte;
            Ok(())
        })?,
        SetPreserveTransparency { at, on } => edit_layer(p, *at, |l| {
            l.preserve_transparency = *on;
            Ok(())
        })?,
        SetLayerMarkers { at, markers } => {
            validate::markers(markers)?;
            edit_layer(p, *at, |l| {
                l.markers = markers.iter().cloned().collect();
                Ok(())
            })?;
        }
        SetPositionSeparated {
            at,
            separated,
            position,
        } => edit_layer(p, *at, |l| {
            let t = |n: &str| vec![props::TRANSFORM.to_owned(), n.to_owned()];
            let names: &[&str] = if *separated {
                &[props::POSITION_X, props::POSITION_Y, props::POSITION_Z]
            } else {
                &[props::POSITION]
            };
            if position.len() != names.len() {
                return Err(CmdError::Invalid(format!(
                    "expected {} position properties",
                    names.len()
                )));
            }
            for n in [
                props::POSITION,
                props::POSITION_X,
                props::POSITION_Y,
                props::POSITION_Z,
            ] {
                l.props.remove(&t(n));
            }
            for (n, prop) in names.iter().zip(position) {
                l.props.insert(&t(n), prop.clone());
            }
            l.position_separated = *separated;
            Ok(())
        })?,
        SetValue { at, path, value } => edit_layer(p, *at, |l| {
            let prop = prop_mut(l, path)?;
            kind_matches(prop.kind, value.kind())?;
            prop.value = value.clone();
            Ok(())
        })?,
        SetExpression {
            at,
            path,
            expression,
        } => {
            if let Some(e) = expression {
                validate::expression(e)?;
            }
            edit_layer(p, *at, |l| {
                prop_mut(l, path)?.expression = expression.clone().map(Box::new);
                Ok(())
            })?;
        }
        SetKey { at, path, key } => edit_layer(p, *at, |l| {
            let prop = prop_mut(l, path)?;
            kind_matches(prop.kind, key.value.kind())?;
            prop.set_key(key.clone());
            Ok(())
        })?,
        RemoveKey { at, path, time } => edit_layer(p, *at, |l| {
            let prop = prop_mut(l, path)?;
            prop.remove_key(*time)
                .ok_or_else(|| CmdError::Invalid(format!("no keyframe at {time}")))?;
            Ok(())
        })?,
        SetProperty { at, path, prop } => edit_layer(p, *at, |l| {
            let old = prop_mut(l, path)?;
            kind_matches(old.kind, prop.kind)?;
            if old.spatial != prop.spatial {
                return Err(CmdError::Invalid(
                    "spatiality of a property cannot change".into(),
                ));
            }
            *old = prop.clone();
            Ok(())
        })?,
        InsertProperty { at, path, prop } => edit_layer(p, *at, |l| {
            if path.is_empty() {
                return Err(CmdError::Invalid("empty property path".into()));
            }
            validate::prop_depth(path.len())?;
            if node_exists(l, path) {
                return Err(CmdError::PropertyExists(path.join(".")));
            }
            l.props.insert(path, prop.clone());
            Ok(())
        })?,
        RemoveProperty { at, path } => edit_layer(p, *at, |l| {
            if is_core_property(path) {
                return Err(CmdError::Invalid(format!(
                    "{} cannot be removed",
                    path.join(".")
                )));
            }
            l.props
                .remove(path)
                .ok_or_else(|| CmdError::NoProperty(path.join(".")))?;
            Ok(())
        })?,
        AddMask {
            at,
            index,
            mask,
            props: own,
        } => {
            edit_layer(p, *at, |l| {
                in_list(*index, l.masks.len() + 1, "mask")?;
                l.masks.insert(*index, mask.clone());
                put_group(l, props::MASKS, mask.id, own.clone())
            })?;
            p.next_id = p.next_id.max(mask.id.0.saturating_add(1));
        }
        RemoveMask { at, mask } => edit_layer(p, *at, |l| {
            let i = mask_place(l, *mask)?;
            l.masks.remove(i);
            drop_group(l, props::MASKS, *mask);
            Ok(())
        })?,
        MoveMask { at, mask, index } => edit_layer(p, *at, |l| {
            in_list(*index, l.masks.len(), "mask")?;
            let i = mask_place(l, *mask)?;
            let m = l.masks.remove(i);
            l.masks.insert(*index, m);
            Ok(())
        })?,
        SetMask { at, mask } => edit_layer(p, *at, |l| {
            let i = mask_place(l, mask.id)?;
            l.masks.set(i, mask.clone());
            Ok(())
        })?,
        AddShape {
            at,
            parent,
            index,
            shape,
            props: own,
        } => {
            let ids: Vec<Id> = shape.walk().iter().map(|s| s.id).collect();
            edit_layer(p, *at, |l| {
                let known = |name: &String| ids.iter().any(|id| id.0.to_string() == *name);
                if !own.0.keys().all(known) {
                    return Err(CmdError::Invalid("properties of another shape".into()));
                }
                put_shape(l, *parent, *index, shape.clone())?;
                for id in &ids {
                    let given = match own.0.get(&id.0.to_string()) {
                        Some(PropNode::Group(g)) => g.clone(),
                        Some(PropNode::Prop(_)) => {
                            return Err(CmdError::Invalid("a shape is a group".into()));
                        }
                        None => PropGroup::default(),
                    };
                    put_group(l, props::SHAPES, *id, given)?;
                }
                Ok(())
            })?;
            let last = ids.iter().map(|id| id.0).max().unwrap_or(0);
            p.next_id = p.next_id.max(last.saturating_add(1));
        }
        RemoveShape { at, shape } => edit_layer(p, *at, |l| {
            for s in take_shape(l, *shape)?.walk() {
                drop_group(l, props::SHAPES, s.id);
            }
            Ok(())
        })?,
        MoveShape {
            at,
            shape,
            parent,
            index,
        } => edit_layer(p, *at, |l| {
            let s = take_shape(l, *shape)?;
            // Not into itself: it is out of the tree now, so its groups are not found.
            put_shape(l, *parent, *index, s)
        })?,
        SetShape { at, shape } => edit_layer(p, *at, |l| set_shape(l, shape))?,
        AddEffect {
            at,
            index,
            effect,
            props: own,
        } => {
            edit_layer(p, *at, |l| {
                in_list(*index, l.effects.len() + 1, "effect")?;
                l.effects.insert(*index, effect.clone());
                put_group(l, props::EFFECTS, effect.id, own.clone())
            })?;
            p.next_id = p.next_id.max(effect.id.0.saturating_add(1));
        }
        RemoveEffect { at, effect } => edit_layer(p, *at, |l| {
            let i = effect_place(l, *effect)?;
            l.effects.remove(i);
            drop_group(l, props::EFFECTS, *effect);
            Ok(())
        })?,
        MoveEffect { at, effect, index } => edit_layer(p, *at, |l| {
            in_list(*index, l.effects.len(), "effect")?;
            let i = effect_place(l, *effect)?;
            let e = l.effects.remove(i);
            l.effects.insert(*index, e);
            Ok(())
        })?,
        SetEffect { at, effect } => edit_layer(p, *at, |l| {
            let i = effect_place(l, effect.id)?;
            if l.effects[i].kind != effect.kind {
                return Err(CmdError::Invalid("an effect of another kind".into()));
            }
            l.effects.set(i, effect.clone());
            Ok(())
        })?,
        AddAnimator {
            at,
            index,
            animator,
            props: own,
        } => {
            edit_layer(p, *at, |l| {
                in_list(*index, l.animators.len() + 1, "animator")?;
                l.animators.insert(*index, animator.clone());
                put_groups(l, props::ANIMATORS, animator.ids(), own)
            })?;
            after_ids(p, animator.ids());
        }
        RemoveAnimator { at, animator } => edit_layer(p, *at, |l| {
            let i = animator_place(l, *animator)?;
            for id in l.animators.remove(i).ids() {
                drop_group(l, props::ANIMATORS, id);
            }
            Ok(())
        })?,
        MoveAnimator {
            at,
            animator,
            index,
        } => edit_layer(p, *at, |l| {
            in_list(*index, l.animators.len(), "animator")?;
            let i = animator_place(l, *animator)?;
            let a = l.animators.remove(i);
            l.animators.insert(*index, a);
            Ok(())
        })?,
        SetAnimator {
            at,
            animator,
            props: own,
        } => {
            edit_layer(p, *at, |l| {
                let i = animator_place(l, animator.id)?;
                let old = l.animators.set(i, animator.clone());
                let gone = old.ids().filter(|id| !animator.ids().any(|new| new == *id));
                for id in gone {
                    drop_group(l, props::ANIMATORS, id);
                }
                let new = animator.ids().filter(|id| !old.ids().any(|had| had == *id));
                put_groups(l, props::ANIMATORS, new, own)
            })?;
            after_ids(p, animator.ids());
        }
        SetTextPath { at, path } => edit_layer(p, *at, |l| {
            l.text_path = *path;
            Ok(())
        })?,
        Batch { label: _, commands } => {
            for c in commands {
                apply_one(c, p)?;
            }
        }
    }
    Ok(())
}

/// An id a new item or layer may take. The last one is never used, as `next_id` is above
/// every id in use.
fn free_id(p: &Project, id: Id) -> Result<(), CmdError> {
    if p.id_in_use(id) || id == Id(0) || id == Id(u64::MAX) {
        return Err(CmdError::IdInUse(id));
    }
    Ok(())
}

fn add_item(
    p: &mut Project,
    id: Id,
    name: &str,
    parent: Option<Id>,
    kind: ItemKind,
) -> Result<(), CmdError> {
    free_id(p, id)?;
    validate::name(name)?;
    check_folder(p, parent)?;
    p.items.insert(
        id,
        Item {
            name: name.to_owned(),
            parent,
            kind,
        },
    );
    p.next_id = p.next_id.max(id.0 + 1);
    Ok(())
}

fn item(p: &Project, id: Id) -> Result<&Item, CmdError> {
    p.items.get(&id).ok_or(CmdError::NoItem(id))
}

fn item_mut(p: &mut Project, id: Id) -> Result<&mut Item, CmdError> {
    p.items.get_mut(&id).ok_or(CmdError::NoItem(id))
}

fn comp_ref(p: &Project, id: Id) -> Result<&Comp, CmdError> {
    match &item(p, id)?.kind {
        ItemKind::Comp(c) => Ok(c),
        _ => Err(CmdError::NotComp(id)),
    }
}

fn comp_mut(p: &mut Project, id: Id) -> Result<&mut Comp, CmdError> {
    match &mut item_mut(p, id)?.kind {
        ItemKind::Comp(c) => Ok(c),
        _ => Err(CmdError::NotComp(id)),
    }
}

fn check_folder(p: &Project, folder: Option<Id>) -> Result<(), CmdError> {
    match folder {
        None => Ok(()),
        Some(f) => match item(p, f)?.kind {
            ItemKind::Folder => Ok(()),
            _ => Err(CmdError::NotFolder(f)),
        },
    }
}

/// True if folder `from` is `target` or lies inside it.
fn folder_reaches(p: &Project, from: Id, target: Id) -> bool {
    let mut cur = Some(from);
    let mut steps = 0usize;
    while let Some(c) = cur {
        if c == target {
            return true;
        }
        steps += 1;
        if steps > p.items.len() {
            return true;
        }
        cur = p.items.get(&c).and_then(|i| i.parent);
    }
    false
}

fn unlocked(p: &Project, at: LayerRef) -> Result<(), CmdError> {
    let l = comp_ref(p, at.comp)?
        .layers
        .get(&at.layer)
        .ok_or(CmdError::NoLayer(at.comp, at.layer))?;
    if l.switches.lock {
        return Err(CmdError::Locked(at.layer));
    }
    Ok(())
}

fn in_list(index: usize, len: usize, what: &str) -> Result<(), CmdError> {
    if index < len {
        return Ok(());
    }
    Err(CmdError::Invalid(format!(
        "{what} index {index} out of range"
    )))
}

fn mask_place(l: &Layer, mask: Id) -> Result<usize, CmdError> {
    let i = l.masks.iter().position(|m| m.id == mask);
    i.ok_or_else(|| CmdError::Invalid(format!("no mask {mask}")))
}

fn effect_place(l: &Layer, effect: Id) -> Result<usize, CmdError> {
    let i = l.effects.iter().position(|e| e.id == effect);
    i.ok_or_else(|| CmdError::Invalid(format!("no effect {effect}")))
}

fn animator_place(l: &Layer, animator: Id) -> Result<usize, CmdError> {
    let i = l.animators.iter().position(|a| a.id == animator);
    i.ok_or_else(|| CmdError::Invalid(format!("no animator {animator}")))
}

/// Store the properties of those that are new. Groups for anybody else are refused.
fn put_groups(
    l: &mut Layer,
    all: &str,
    new: impl Iterator<Item = Id>,
    own: &PropGroup,
) -> Result<(), CmdError> {
    let mut rest = own.clone();
    for id in new {
        match rest.0.remove(&id.0.to_string()) {
            Some(PropNode::Group(g)) => put_group(l, all, id, g)?,
            Some(PropNode::Prop(_)) => {
                return Err(CmdError::Invalid(format!("{all}.{id} is not a group")));
            }
            None => {}
        }
    }
    match rest.0.keys().next() {
        Some(id) => Err(CmdError::Invalid(format!("{all}.{id} belongs to nothing"))),
        None => Ok(()),
    }
}

/// Ids that are given out next come after these.
fn after_ids(p: &mut Project, ids: impl Iterator<Item = Id>) {
    let last = ids.map(|id| id.0).max().unwrap_or(0);
    p.next_id = p.next_id.max(last.saturating_add(1));
}

/// Store the properties of a mask, a shape or an effect under its id.
fn put_group(l: &mut Layer, all: &str, id: Id, own: PropGroup) -> Result<(), CmdError> {
    let node = l
        .props
        .0
        .entry(all.to_owned())
        .or_insert_with(|| PropNode::Group(PropGroup::default()));
    let PropNode::Group(g) = node else {
        return Err(CmdError::Invalid(format!("{all} is not a group")));
    };
    if g.0.insert(id.0.to_string(), PropNode::Group(own)).is_some() {
        return Err(CmdError::IdInUse(id));
    }
    Ok(())
}

fn drop_group(l: &mut Layer, all: &str, id: Id) {
    let empty = match l.props.0.get_mut(all) {
        Some(PropNode::Group(g)) => {
            g.0.remove(&id.0.to_string());
            g.0.is_empty()
        }
        _ => false,
    };
    if empty {
        l.props.0.remove(all);
    }
}

fn no_shape(id: Id) -> CmdError {
    CmdError::Invalid(format!("no shape {id}"))
}

fn take_shape(l: &mut Layer, id: Id) -> Result<Shape, CmdError> {
    let taken = drawing::edit_list(&mut l.shapes, id, &mut |list, i| list.remove(i));
    taken.ok_or_else(|| no_shape(id))
}

fn put_shape(
    l: &mut Layer,
    parent: Option<Id>,
    index: usize,
    shape: Shape,
) -> Result<(), CmdError> {
    let put = |list: &mut imbl::Vector<Shape>| {
        in_list(index, list.len() + 1, "shape")?;
        list.insert(index, shape.clone());
        Ok(())
    };
    let Some(parent) = parent else {
        return put(&mut l.shapes);
    };
    let done = drawing::edit_list(&mut l.shapes, parent, &mut |list, i| match list
        .get_mut(i)
        .map(|s| &mut s.kind)
    {
        Some(ShapeKind::Group { items }) => put(items),
        _ => Err(CmdError::Invalid(format!("shape {parent} is not a group"))),
    });
    done.unwrap_or_else(|| Err(no_shape(parent)))
}

fn set_shape(l: &mut Layer, new: &Shape) -> Result<(), CmdError> {
    let done = drawing::edit_list(&mut l.shapes, new.id, &mut |list, i| {
        let mut s = new.clone();
        let sort = |k: &ShapeKind| match k {
            ShapeKind::Group { .. } => 0,
            k if k.is_path() => 1,
            k if k.is_operation() => 2,
            _ => 3,
        };
        if sort(&list[i].kind) != sort(&s.kind) {
            return Err(CmdError::Invalid("a shape of another sort".into()));
        }
        if let Some(items) = list[i].items() {
            s.kind = ShapeKind::Group {
                items: items.clone(),
            };
        }
        list.set(i, s);
        Ok(())
    });
    done.unwrap_or_else(|| Err(no_shape(new.id)))?;
    // Colour or gradient, polygon or star: the properties follow the kind.
    let wanted = new.kind.defaults();
    if let Some(PropNode::Group(all)) = l.props.0.get_mut(props::SHAPES)
        && let Some(PropNode::Group(own)) = all.0.get_mut(&new.id.0.to_string())
    {
        let stays = |name: &String| wanted.iter().any(|(n, _)| n == name);
        let gone: Vec<String> = own.0.keys().filter(|n| !stays(n)).cloned().collect();
        for name in gone {
            own.0.remove(&name);
        }
        for (name, prop) in wanted {
            own.0.entry(name.to_owned()).or_insert(PropNode::Prop(prop));
        }
    }
    Ok(())
}

/// Edit a copy of an unlocked layer, validate it in place, then store it.
fn edit_layer(
    p: &mut Project,
    at: LayerRef,
    f: impl FnOnce(&mut Layer) -> Result<(), CmdError>,
) -> Result<(), CmdError> {
    unlocked(p, at)?;
    let mut c = comp_ref(p, at.comp)?.clone();
    let l = c
        .layers
        .get_mut(&at.layer)
        .ok_or(CmdError::NoLayer(at.comp, at.layer))?;
    f(l)?;
    validate::layer(p, at.comp, &c, at.layer)?;
    *comp_mut(p, at.comp)? = c;
    Ok(())
}

fn prop_mut<'a>(l: &'a mut Layer, path: &[String]) -> Result<&'a mut Property, CmdError> {
    l.props
        .get_mut(path)
        .ok_or_else(|| CmdError::NoProperty(path.join(".")))
}

fn node_exists(l: &Layer, path: &[String]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };
    let mut g = &l.props;
    for name in parents {
        match g.0.get(name) {
            Some(PropNode::Group(inner)) => g = inner,
            Some(PropNode::Prop(_)) => return true,
            None => return false,
        }
    }
    g.0.contains_key(last)
}

fn kind_matches(expected: ValueKind, got: ValueKind) -> Result<(), CmdError> {
    if expected == got {
        Ok(())
    } else {
        Err(CmdError::WrongKind { expected, got })
    }
}

/// Transform properties every layer keeps. Position is handled by `SetPositionSeparated`.
fn is_core_property(path: &[String]) -> bool {
    match path {
        [g, name] if g == props::TRANSFORM => [
            props::ANCHOR,
            props::POSITION,
            props::POSITION_X,
            props::POSITION_Y,
            props::POSITION_Z,
            props::SCALE,
            props::ORIENTATION,
            props::ROTATION_X,
            props::ROTATION_Y,
            props::ROTATION_Z,
            props::OPACITY,
        ]
        .contains(&name.as_str()),
        [g] => g == props::TRANSFORM,
        _ => false,
    }
}

fn clear_layer_refs(l: &mut Layer, removed: Id) {
    let paths: Vec<Vec<String>> = l
        .props
        .walk()
        .into_iter()
        .filter(|(_, p)| p.kind == ValueKind::Layer)
        .map(|(path, _)| path)
        .collect();
    for path in paths {
        if let Some(prop) = l.props.get_mut(&path) {
            if prop.value == Value::Layer(Some(removed)) {
                prop.value = Value::Layer(None);
            }
            for i in 0..prop.keys.len() {
                if prop.keys[i].value == Value::Layer(Some(removed)) {
                    let mut k = prop.keys[i].clone();
                    k.value = Value::Layer(None);
                    prop.keys.set(i, k);
                }
            }
        }
    }
}
