// SPDX-License-Identifier: GPL-3.0-only
//! Actions: what each one does, when it can run, what it is called, and the keys that
//! start it.

use super::MishApp;
use crate::actions::Action;
use crate::dialogs::{self, After, Dialog};
use crate::drawing::Tool;
use crate::files;
use crate::i18n::{command_label, tr, trf};
use crate::workspace::Workspaces;
use mish_core::Id;

impl MishApp {
    pub(super) fn run(&mut self, a: Action) {
        self.put_expression();
        if self.on_items() && self.run_on_items(a) {
            return;
        }
        match a {
            Action::NewProject => self.leave(After::New),
            Action::OpenProject => self.open_dialog(),
            Action::Save => {
                self.save();
            }
            Action::SaveAs => {
                self.save_as();
            }
            Action::Versions => self.versions_dialog(),
            Action::Import => self.import_dialog(),
            Action::ImportFolder => self.import(files::pick_folders()),
            Action::NewFolder => self.new_folder(),
            Action::ProjectSettings => {
                if let Some(s) = &self.session {
                    let form = crate::project_settings::Form::new(&s.doc.project().settings);
                    self.dialog = Dialog::Project(form);
                }
            }
            Action::FootageSettings => self.footage_dialog(),
            Action::ReplaceFootage => self.replace_dialog(),
            Action::UseProxy => self.toggle_proxy(),
            Action::MakeProxy => self.make_proxies(),
            Action::FindMissing => self.find_missing_dialog(),
            Action::Collect => self.collect_dialog(),
            Action::Export => self.export_dialog(),
            Action::ExportLottie => self.export_lottie(),
            Action::NewComp => {
                self.dialog = Dialog::Comp(Box::new(dialogs::CompForm::new(self.new_comp_name())));
            }
            Action::CompSettings => {
                if let Some(id) = self.active_comp {
                    self.comp_settings_dialog(id);
                }
            }
            Action::NewText | Action::NewSolid | Action::NewAdjustment | Action::NewNull => {
                self.new_layer(a);
            }
            Action::NewShape => self.new_shape_layer(),
            Action::NewMask => self.new_mask(),
            Action::FindEffect => self.find_effect(),
            Action::SavePreset => self.save_preset_dialog(),
            Action::GroupShapes => self.group_shapes(),
            Action::UngroupShapes => self.ungroup_shapes(),
            Action::ShapesToPaths => self.shapes_to_paths(),
            Action::RoundPaths => self.round_paths(),
            Action::TextToShapes => self.text_to_paths(false),
            Action::TextToMasks => self.text_to_paths(true),
            Action::ToolSelect
            | Action::ToolPen
            | Action::ToolRectangle
            | Action::ToolEllipse
            | Action::ToolPolygon
            | Action::ToolStar
            | Action::ToolText => {
                self.drawing.take(Tool::of(a).unwrap_or_default());
            }
            Action::Precompose => self.precompose_dialog(),
            Action::StretchLayer => self.stretch_dialog(),
            Action::ReverseLayer
            | Action::TimeRemap
            | Action::FreezeFrame
            | Action::SeparatePosition
            | Action::AutoOrient => self.change_time(a),
            Action::KeyPathLinear | Action::KeyPathAuto | Action::KeyRoving => {
                self.change_path_keys(a);
            }
            Action::BakeExpressions => self.bake_expressions(),
            Action::OpenLayer => self.open_layer(),
            Action::ReplaceSource => self.replace_source(),
            Action::LayerAbove | Action::LayerBelow => self.step_layer(a == Action::LayerBelow),
            Action::StartHere | Action::EndHere | Action::TrimStart | Action::TrimEnd => {
                self.retime(a);
            }
            Action::PrevKey | Action::NextKey => self.go_to_key(a == Action::NextKey),
            Action::KeysEarlier => self.nudge_keys(-1),
            Action::KeysLater => self.nudge_keys(1),
            Action::KeysEarlier10 => self.nudge_keys(-10),
            Action::KeysLater10 => self.nudge_keys(10),
            Action::KeyHere => self.key_here(),
            Action::KeysReverse
            | Action::KeysBack
            | Action::KeysEven
            | Action::StaggerMore
            | Action::StaggerLess => self.assist_keys(a),
            Action::KeysAll | Action::KeysBefore | Action::KeysAfter | Action::KeysEqual => {
                self.select_more_keys(a);
            }
            Action::NextPanel | Action::PrevPanel => self.step_panel(a == Action::NextPanel),
            Action::KeyEase
            | Action::KeyEaseIn
            | Action::KeyEaseOut
            | Action::KeyEaseStrong
            | Action::KeyLinear
            | Action::KeyAuto
            | Action::KeyHold => self.interpolate(a),
            Action::GraphEditor => {
                if let Some(id) = self.active_comp {
                    let st = self.timelines.entry(id).or_default();
                    st.graph.on = !st.graph.on;
                }
            }
            Action::Grid
            | Action::SafeZones
            | Action::Rulers
            | Action::Region
            | Action::Transparency
            | Action::Compare => {
                if let Some(id) = self.active_comp {
                    crate::viewport::toggle(self.views.entry(id).or_default(), a);
                }
            }
            Action::FullScreen => self.toggle_full_screen(),
            Action::Snapshot => {
                if let Some(v) = self.viewer.as_mut()
                    && !v.take_snapshot()
                {
                    self.notice = Some(tr("viewer-no-frame").to_owned());
                }
            }
            Action::Undo | Action::Redo => self.go_through_history(a == Action::Redo),
            Action::WorkspaceStandard
            | Action::WorkspaceAnimation
            | Action::WorkspaceText
            | Action::WorkspaceReview => {
                if let Some(p) = a.preset() {
                    self.open_workspace(p.key());
                }
            }
            Action::WorkspaceReset => self.dock = self.settings.workspaces.reset().to_dock(),
            Action::WorkspaceSave => {
                let current = &self.settings.workspaces.current;
                let mut own = self.settings.workspaces.names();
                let name = own.find(|n| Workspaces::own_key(n) == *current);
                self.dialog = Dialog::Workspace(name.unwrap_or_default().to_owned());
            }
            Action::Settings => self.dialog = Dialog::Settings(Default::default()),
            Action::ScaleUp | Action::ScaleDown | Action::ScaleReset => self.change_scale(a),
            Action::Palette => self.dialog = Dialog::Palette(Default::default()),
            Action::Shortcuts => self.dialog = Dialog::Shortcuts(Default::default()),
            Action::ClearCache => {
                if let Some(v) = &self.viewer {
                    v.clear_cache();
                }
            }
            Action::CheckUpdates => {
                self.updates.check();
                self.dialog = Dialog::Update;
            }
            Action::ZoomIn | Action::ZoomOut | Action::ZoomFit | Action::Zoom100 => {
                self.zoom(a);
            }
            Action::Cut => {
                if self.copy() {
                    self.delete_selection(true);
                }
            }
            Action::Copy => {
                self.copy();
            }
            Action::Paste => self.paste(),
            Action::Duplicate => self.duplicate(),
            Action::Delete => self.delete_selection(false),
            Action::RenameLayer => self.rename_layer(),
            Action::ToggleVideo
            | Action::ToggleSound
            | Action::ToggleSolo
            | Action::ToggleLock
            | Action::ToggleShy
            | Action::ToggleCollapse
            | Action::ToggleMotionBlur
            | Action::ToggleFrameBlend
            | Action::ToggleFrameMotion
            | Action::ToggleAdjustment
            | Action::ToggleGuide => self.toggle_switch(a),
            Action::CompMotionBlur => self.toggle_motion_blur(),
            Action::HideShy => {
                if let Some(id) = self.active_comp {
                    let st = self.timelines.entry(id).or_default();
                    st.hide_shy = !st.hide_shy;
                }
            }
            Action::LayerUp | Action::LayerDown | Action::LayerTop | Action::LayerBottom => {
                self.reorder(a);
            }
            Action::SplitLayer => self.split_layers(),
            Action::SelectAll | Action::Deselect => {
                let Some((id, _, _)) = self.comp_info() else {
                    return;
                };
                let st = self.timelines.entry(id).or_default();
                // Those in the list: nobody deletes what they do not see.
                let c = self.session.as_ref().and_then(|s| s.doc.project().comp(id));
                let rows = c.map(|c| crate::timeline::rows(c, st)).unwrap_or_default();
                let all: Vec<Id> = rows.into_iter().map(|r| r.layer).collect();
                st.clear_parts();
                st.selected = if a == Action::SelectAll {
                    all.into_iter().collect()
                } else {
                    Default::default()
                };
            }
            Action::Mark | Action::MarkComp => self.mark(a == Action::MarkComp),
            Action::PrevMarker | Action::NextMarker => self.go_to_marker(a == Action::NextMarker),
            Action::WorkAreaStart
            | Action::WorkAreaEnd
            | Action::WorkAreaLayers
            | Action::WorkAreaWhole => self.set_work_area(a),
            Action::Play => self.toggle_play(),
            Action::PrevFrame
            | Action::NextFrame
            | Action::Back10
            | Action::Forward10
            | Action::FirstFrame
            | Action::LastFrame => {
                self.playback = None;
                self.step_time(a);
            }
        }
    }

    fn go_through_history(&mut self, forward: bool) {
        let Some(s) = &mut self.session else {
            return;
        };
        let before = s.doc.project().clone();
        if forward {
            s.redo();
        } else {
            s.undo();
        }
        // The status says what it was.
        self.notice = None;
        let now = s.doc.project();
        for (id, st) in &mut self.timelines {
            match (before.comp(*id), now.comp(*id)) {
                (Some(before), Some(now)) => st.catch_up(before, now),
                (None, Some(now)) => st.forget_gone(now),
                // Another one may get its number.
                (_, None) => st.choose([]),
            }
        }
    }

    /// Whether an action can run now; menus grey out the others.
    pub(super) fn enabled(&self, a: Action) -> bool {
        let s = self.session.as_ref();
        if self.on_items()
            && let Some(on) = self.enabled_on_items(a)
        {
            return on;
        }
        match a {
            Action::Save
            | Action::SaveAs
            | Action::Import
            | Action::ImportFolder
            | Action::NewFolder
            | Action::ProjectSettings
            | Action::NewComp => s.is_some(),
            Action::FootageSettings
            | Action::ReplaceFootage
            | Action::UseProxy
            | Action::MakeProxy
            | Action::FindMissing
            | Action::Collect => self.can_footage(a),
            Action::Export => self.comp_info().is_some(),
            Action::ExportLottie => self.comp_info().is_some() && !self.jobs.busy(),
            Action::Versions => {
                self.store.is_some()
                    && (!self.left_behind.is_empty() || s.is_some_and(|s| s.path.is_some()))
            }
            Action::NewProject | Action::OpenProject => !self.jobs.busy(),
            Action::CompSettings
            | Action::NewText
            | Action::NewSolid
            | Action::NewAdjustment
            | Action::NewShape
            | Action::ToolSelect
            | Action::ToolPen
            | Action::ToolRectangle
            | Action::ToolEllipse
            | Action::ToolPolygon
            | Action::ToolStar
            | Action::ToolText
            | Action::NewNull => self.comp_info().is_some(),
            Action::NewMask => self.mask_place().is_some(),
            Action::FindEffect => self.comp_info().is_some(),
            Action::SavePreset => self.can_save_preset(),
            Action::GroupShapes => self.can_group(false),
            Action::UngroupShapes => self.can_group(true),
            Action::ShapesToPaths => self.can_be_paths(),
            Action::RoundPaths => self.paths_are_round().is_some(),
            Action::TextToShapes | Action::TextToMasks => !self.texts_to_shape().is_empty(),
            Action::Precompose => self.can_precompose(),
            Action::StretchLayer
            | Action::ReverseLayer
            | Action::TimeRemap
            | Action::FreezeFrame
            | Action::SeparatePosition
            | Action::AutoOrient => self.can_change_time(a),
            Action::KeyPathLinear | Action::KeyPathAuto | Action::KeyRoving => self.has_path_keys(),
            Action::BakeExpressions => self.can_bake(),
            Action::KeyHere => self.can_key_here(),
            Action::OpenLayer => self.can_open_layer(),
            Action::ReplaceSource => self.can_replace(),
            Action::Undo => s.is_some_and(|s| s.doc.can_undo()),
            Action::Redo => s.is_some_and(|s| s.doc.can_redo()),
            Action::Settings
            | Action::ScaleUp
            | Action::ScaleDown
            | Action::ScaleReset
            | Action::Palette
            | Action::Shortcuts
            | Action::CheckUpdates
            | Action::ClearCache
            | Action::WorkspaceStandard
            | Action::WorkspaceAnimation
            | Action::WorkspaceText
            | Action::WorkspaceReview
            | Action::WorkspaceReset
            | Action::WorkspaceSave => true,
            Action::Snapshot | Action::FullScreen => {
                self.viewer.is_some() && self.comp_info().is_some()
            }
            Action::Compare => self.viewer.as_ref().is_some_and(|v| v.snapshot().is_some()),
            Action::StartHere
            | Action::EndHere
            | Action::TrimStart
            | Action::TrimEnd
            | Action::Duplicate
            | Action::RenameLayer
            | Action::LayerUp
            | Action::LayerDown
            | Action::LayerTop
            | Action::LayerBottom => self.has_selection(false),
            Action::NextPanel | Action::PrevPanel => true,
            Action::ToggleVideo
            | Action::ToggleSound
            | Action::ToggleSolo
            | Action::ToggleLock
            | Action::ToggleShy
            | Action::ToggleCollapse
            | Action::ToggleMotionBlur
            | Action::ToggleFrameBlend
            | Action::ToggleFrameMotion
            | Action::ToggleAdjustment
            | Action::ToggleGuide => self.can_toggle(a),
            Action::WorkAreaLayers => self.has_selection(false),
            Action::Cut | Action::Copy | Action::Delete => self.has_selection(true),
            Action::Paste => self.can_paste(),
            Action::SelectAll | Action::Deselect | Action::SplitLayer => self.comp_info().is_some(),
            Action::KeyEase
            | Action::KeyEaseIn
            | Action::KeyEaseOut
            | Action::KeyEaseStrong
            | Action::KeyLinear
            | Action::KeyAuto
            | Action::KeysEarlier
            | Action::KeysLater
            | Action::KeysEarlier10
            | Action::KeysLater10
            | Action::KeysReverse
            | Action::KeysBack
            | Action::KeysEven
            | Action::StaggerMore
            | Action::StaggerLess
            | Action::KeysAll
            | Action::KeysBefore
            | Action::KeysAfter
            | Action::KeysEqual
            | Action::KeyHold => self
                .active_comp
                .and_then(|id| self.timelines.get(&id))
                .is_some_and(|t| !t.keys.is_empty()),
            Action::ZoomIn
            | Action::ZoomOut
            | Action::ZoomFit
            | Action::Zoom100
            | Action::LayerAbove
            | Action::LayerBelow
            | Action::PrevKey
            | Action::NextKey
            | Action::GraphEditor
            | Action::HideShy
            | Action::CompMotionBlur
            | Action::Grid
            | Action::SafeZones
            | Action::Rulers
            | Action::Region
            | Action::Transparency
            | Action::Mark
            | Action::MarkComp
            | Action::PrevMarker
            | Action::NextMarker
            | Action::WorkAreaStart
            | Action::WorkAreaEnd
            | Action::WorkAreaWhole
            | Action::Play
            | Action::PrevFrame
            | Action::NextFrame
            | Action::Back10
            | Action::Forward10
            | Action::FirstFrame
            | Action::LastFrame => self.comp_info().is_some(),
        }
    }

    /// The menu or tooltip text of an action, with the step it would undo or redo.
    pub(super) fn action_text(&self, a: Action) -> String {
        let doc = self.session.as_ref().map(|s| &s.doc);
        match a {
            Action::Undo => match doc.and_then(|d| d.undo_label()) {
                Some(l) => trf("action-undo-what", &[("what", command_label(l).into())]),
                None => tr(a.label_key()).to_owned(),
            },
            Action::Redo => match doc.and_then(|d| d.redo_label()) {
                Some(l) => trf("action-redo-what", &[("what", command_label(l).into())]),
                None => tr(a.label_key()).to_owned(),
            },
            Action::RoundPaths if self.paths_are_round() == Some(true) => {
                tr("action-round-paths-off").to_owned()
            }
            Action::RenameLayer if self.on_items() => tr("project-rename").to_owned(),
            Action::Settings
            | Action::Palette
            | Action::Shortcuts
            | Action::CheckUpdates
            | Action::ClearCache
            | Action::OpenProject
            | Action::SaveAs
            | Action::Versions
            | Action::Import
            | Action::ImportFolder
            | Action::ProjectSettings
            | Action::FootageSettings
            | Action::ReplaceFootage
            | Action::FindMissing
            | Action::Collect
            | Action::Export
            | Action::ExportLottie
            | Action::NewComp
            | Action::WorkspaceSave
            | Action::SavePreset
            | Action::Precompose
            | Action::StretchLayer
            | Action::CompSettings => format!("{}…", tr(a.label_key())),
            _ => tr(a.label_key()).to_owned(),
        }
    }

    pub(super) fn keyboard(&mut self, ctx: &egui::Context) {
        // Text that is edited or marked is what these keys are for.
        let marked = ctx
            .with_plugin(|s: &mut egui::text_selection::LabelSelectionState| s.has_selection())
            .unwrap_or(false);
        if !ctx.text_edit_focused() && !marked {
            ctx.input_mut(|i| self.clipboard_keys.restore(i));
        }
        if self.dialog.captures_keys() {
            return;
        }
        // Single keys belong to a text being typed, an open menu and a dialog; a control
        // that was gone to with Tab only takes Space.
        let typing =
            ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) || self.dialog.is_open();
        let writing = ctx.text_edit_focused();
        let pressing = crate::focus::on_control(ctx);
        // What is written in the viewer is part of the project, and undone like all of it.
        let undo: &[Action] = match self.drawing.is_writing(ctx) && self.drawing.keys {
            true => &[Action::Undo, Action::Redo],
            false => &[],
        };
        let fired = ctx.input_mut(|i| {
            let mut fired = self.keymap.take_only(i, undo);
            fired.extend(self.keymap.take_triggered(i, typing, writing, pressing));
            fired
        });
        for a in fired {
            if self.full.is_some() && !crate::full_view::allows(a) {
                continue;
            }
            // In a dialog only the shortcut that opened it works, and closes it again.
            if self.dialog.is_open() {
                let same = matches!(
                    (&self.dialog, a),
                    (Dialog::Palette(_), Action::Palette)
                        | (Dialog::Settings(_), Action::Settings)
                        | (Dialog::Shortcuts(_), Action::Shortcuts)
                );
                if same {
                    self.dialog = Dialog::None;
                }
                // Whatever is open, a window that is hard to read can be made readable.
                if matches!(a, Action::ScaleUp | Action::ScaleDown | Action::ScaleReset) {
                    self.change_scale(a);
                }
                continue;
            }
            if self.enabled(a) {
                self.run(a);
            }
        }
    }

    /// The interface larger, smaller, or as it was.
    fn change_scale(&mut self, a: Action) {
        let most = self.most_scale;
        let now = self.settings.scale.min(most);
        let next = match a {
            Action::ScaleReset => 1.0,
            _ => crate::scale::step(now, a == Action::ScaleUp, most),
        };
        self.settings.scale = next;
        let percent = |v: f32| crate::scale::percent(v).into();
        self.notice = Some(if a == Action::ScaleUp && next <= now {
            trf("settings-scale-room", &[("most", percent(most))])
        } else {
            trf("status-scale", &[("n", percent(next))])
        });
    }

    pub(super) fn zoom(&mut self, a: Action) {
        let Some((id, size, _)) = self.comp_info() else {
            return;
        };
        let ppp = self.ppp;
        let comp = self.session.as_ref().and_then(|s| s.doc.project().comp(id));
        let pixel = comp.map_or(1.0, |c| c.settings.pixel_ratio()) as f32;
        let v = self.views.entry(id).or_default();
        let current = v.zoom_of(size, pixel, v.panel, ppp);
        match a {
            Action::ZoomFit => v.fit(),
            Action::Zoom100 => v.zoom_at(current, 1.0, egui::Vec2::ZERO, ppp),
            _ => {
                let to = v.step(current, a == Action::ZoomIn);
                v.zoom_at(current, to, egui::Vec2::ZERO, ppp);
            }
        }
    }

    /// Cut the selected layers in two at the current frame; the parts after it are selected.
    pub(super) fn split_layers(&mut self) {
        let (Some((id, _, _)), Some(s)) = (self.comp_info(), &mut self.session) else {
            return;
        };
        let p = s.doc.project();
        let Some(c) = p.comp(id) else { return };
        let frame = self.times.get(&id).copied().unwrap_or(0);
        let t = c.settings.frame_rate.frame_to_time(frame);
        let st = self.timelines.entry(id).or_default();
        let selected: Vec<Id> = st.selected.iter().copied().collect();
        let (commands, new) = match mish_anim::ops::split_layers(p, id, &selected, t) {
            Ok(cut) if !cut.1.is_empty() => cut,
            // The keys were pressed for something: say what is missing.
            _ => {
                self.notice = Some(tr("status-nothing-to-split").to_owned());
                return;
            }
        };
        s.apply_in(
            mish_core::Command::Batch {
                label: "cmd-split-layer".into(),
                commands,
            },
            None,
        );
        self.notice = None;
        st.choose(new);
    }

    /// Set the interpolation of the selected keyframes.
    pub(super) fn interpolate(&mut self, a: Action) {
        use crate::timeline::{Interpolation, interpolation_command};
        let (Some(s), Some(id)) = (&mut self.session, self.active_comp) else {
            return;
        };
        let how = match a {
            Action::KeyEase => Interpolation::Ease,
            Action::KeyEaseIn => Interpolation::EaseIn,
            Action::KeyEaseOut => Interpolation::EaseOut,
            Action::KeyEaseStrong => Interpolation::EaseStrong,
            Action::KeyLinear => Interpolation::Linear,
            Action::KeyAuto => Interpolation::Auto,
            _ => Interpolation::Hold,
        };
        let Some(st) = self.timelines.get(&id) else {
            return;
        };
        let Some(c) = s.doc.project().comp(id) else {
            return;
        };
        if let Some(cmd) = interpolation_command(id, c, &st.keys, how) {
            s.apply_in(cmd, None);
        }
    }
}
