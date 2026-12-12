//! Main screen: the click interval, the two selectors, the repeat row with its
//! ink tube, the cursor position and the Start/Stop pair.

use std::time::{Duration, Instant};

use eframe::egui::{Align2, Context, Id, Key as UiKey, Ui};

use crate::dialogs::Dialog;
use crate::i18n::{self, Key};
use crate::theme::{font, IconKind};
use crate::widgets::{self, BtnStyle, KeyState};

use super::{format_span, pos2, read_number, rect, App, CONTENT, MARGIN, WINDOW_WIDTH};

/// Height of the input rows.
const ROW: f32 = 34.0;

impl App {
    pub(super) fn draw_main(&mut self, ctx: &Context, ui: &mut Ui, enabled: bool) {
        let p = self.palette;
        let painter = ui.painter().clone();

        // ---- click interval ----
        widgets::label(&painter, pos2(MARGIN, 96.0), self.tr(Key::ClickInterval), &p);
        let units = [
            self.tr(Key::UnitHours),
            self.tr(Key::UnitMins),
            self.tr(Key::UnitSecs),
            self.tr(Key::UnitMillis),
        ];
        const NAMES: [&str; 4] = ["hours", "mins", "secs", "millis"];
        let insert = (CONTENT - 3.0 * 8.0) / 4.0;
        for (index, text) in [
            &mut self.hours,
            &mut self.mins,
            &mut self.secs,
            &mut self.millis,
        ]
        .into_iter()
        .enumerate()
        {
            step_field(ctx, NAMES[index], text, 0, 999_999_999);
            widgets::number_field(
                ui,
                rect(MARGIN + index as f32 * (insert + 8.0), 111.0, insert, 44.0),
                NAMES[index],
                text,
                enabled,
                &p,
                19.0,
                Some(units[index]),
            );
        }

        // ---- selectors ----
        let column_gap = 14.0;
        let button_w = ((CONTENT - column_gap) * (1.12 / 2.12)).round();
        let type_x = MARGIN + button_w + column_gap;
        widgets::label(&painter, pos2(MARGIN, 181.0), self.tr(Key::MouseButton), &p);
        widgets::label(&painter, pos2(type_x, 181.0), self.tr(Key::ClickType), &p);
        let seg_y = 196.0;
        let mouse_buttons = [
            self.tr(Key::Left),
            self.tr(Key::Right),
            self.tr(Key::Middle),
        ];
        let click_types = [self.tr(Key::Single), self.tr(Key::Double)];
        if let Some(index) = widgets::segmented(
            ui,
            rect(MARGIN, seg_y, button_w, ROW),
            "mouse-button",
            &mouse_buttons,
            self.button_idx,
            enabled,
            &p,
        ) {
            self.button_idx = index;
        }
        if let Some(index) = widgets::segmented(
            ui,
            rect(type_x, seg_y, CONTENT - button_w - column_gap, ROW),
            "click-type",
            &click_types,
            self.type_idx,
            enabled,
            &p,
        ) {
            self.type_idx = index;
        }

        // ---- repeat ----
        widgets::label(&painter, pos2(MARGIN, 256.0), self.tr(Key::ClickRepeat), &p);
        let row_y = 271.0;
        let fixed = !self.repeat_until_stopped;
        let until = self.tr(Key::UntilStoppedShort);
        let times = self.tr(Key::TimesShort);
        // A radio is as wide as its ring and its label.
        let radio_w = |text: &str| 25.0 + widgets::text_width(&painter, text, font(13.5));

        let until_w = radio_w(until);
        if widgets::radio(
            ui,
            rect(MARGIN, row_y, until_w, ROW),
            "repeat-until-stopped",
            until,
            !fixed,
            enabled,
            &p,
        )
        .clicked()
        {
            self.repeat_until_stopped = true;
            self.tube_left = 1.0;
        }
        let times_x = MARGIN + until_w + 18.0;
        let times_w = radio_w(times);
        if widgets::radio(
            ui,
            rect(times_x, row_y, times_w, ROW),
            "repeat-times",
            times,
            fixed,
            enabled,
            &p,
        )
        .clicked()
        {
            self.repeat_until_stopped = false;
            self.tube_left = 1.0;
        }

        let count_rect = rect(times_x + times_w + 10.0, row_y, 68.0, ROW);
        if enabled && fixed && step_field(ctx, "repeat-count", &mut self.repeat_text, 1, 1_000_000)
        {
            self.tube_left = 1.0;
        }
        widgets::number_field(
            ui,
            count_rect,
            "repeat-count",
            &mut self.repeat_text,
            enabled && fixed,
            &p,
            17.0,
            None,
        );

        // The tube shows how much of a fixed run is still ahead. Without a
        // click count it keeps its place, empty and dimmed.
        let tube_x = count_rect.right() + 14.0;
        let tube_rect = rect(tube_x, row_y + (ROW - 8.0) * 0.5, WINDOW_WIDTH - MARGIN - tube_x, 8.0);
        let total = read_number(&self.repeat_text).max(1);
        let (left, tip) = if fixed {
            let left = self.tube_left();
            let remaining = (left * total as f32).round().max(0.0) as u32;
            let counted = if self.running() { remaining } else { total };
            let label = if self.running() {
                i18n::tube_left(self.lang, remaining)
            } else {
                i18n::tube_total(self.lang, total)
            };
            let span = format_span(self.lang, counted as u64 * self.interval_ms());
            (left, format!("{label} · {span}"))
        } else {
            (0.0, self.tr(Key::TubeOff).to_owned())
        };
        let shown = 0.6 + 0.4 * widgets::anim(ctx, Id::unique("tube-visible"), fixed, 0.16);
        widgets::ink_tube(ui, tube_rect, "repeat", left, tip, shown, &p);

        // ---- cursor position ----
        widgets::label(&painter, pos2(MARGIN, 331.0), self.tr(Key::CursorPosition), &p);
        let row_y = 346.0;
        let current = self.tr(Key::CurrentShort);
        let point = self.tr(Key::PointShort);
        let current_w = radio_w(current);
        if widgets::radio(
            ui,
            rect(MARGIN, row_y, current_w, ROW),
            "cursor-current",
            current,
            !self.cursor_picked,
            enabled,
            &p,
        )
        .clicked()
        {
            self.cursor_picked = false;
        }
        let point_x = MARGIN + current_w + 18.0;
        let point_w = radio_w(point);
        if widgets::radio(
            ui,
            rect(point_x, row_y, point_w, ROW),
            "cursor-point",
            point,
            self.cursor_picked,
            enabled,
            &p,
        )
        .clicked()
        {
            self.cursor_picked = true;
        }

        // The two coordinates and the pick button are laid out from the right.
        let pick_rect = rect(WINDOW_WIDTH - MARGIN - ROW, row_y, ROW, ROW);
        let field_w = 76.0;
        let y_rect = rect(pick_rect.left() - 12.0 - field_w, row_y, field_w, ROW);
        let x_rect = rect(y_rect.left() - 32.0 - field_w, row_y, field_w, ROW);
        let coordinates_enabled = enabled && self.cursor_picked;
        let axis_color = if coordinates_enabled { p.ink_soft } else { p.ink_faint };
        for (field, axis) in [(x_rect, "X"), (y_rect, "Y")] {
            painter.text(
                pos2(field.left() - 8.0, row_y + ROW * 0.5),
                Align2::RIGHT_CENTER,
                axis,
                font(12.5),
                axis_color,
            );
        }
        widgets::coord_field(ui, x_rect, "x", &mut self.x, coordinates_enabled, &p);
        widgets::coord_field(ui, y_rect, "y", &mut self.y, coordinates_enabled, &p);
        if widgets::button(ui, pick_rect, "pick", Some(IconKind::Pick), "", BtnStyle::Quiet, enabled, &p)
            .on_hover_text(self.tr(Key::TipPick))
            .clicked()
        {
            self.open_dialog(
                ctx,
                Dialog::Pick {
                    deadline: Instant::now() + Duration::from_secs(3),
                    result: None,
                },
            );
        }

        // ---- start and stop ----
        let running = self.running();
        let (hotkey, key_state) = self.hotkey_display(self.settings.hotkey);
        let action_y = 406.0;
        let action_w = (CONTENT - 12.0) * 0.5;
        let stop_style = if running { BtnStyle::Live } else { BtnStyle::Quiet };
        if widgets::button_with_key(
            ui,
            rect(MARGIN, action_y, action_w, 52.0),
            "start",
            Some(IconKind::Play),
            self.tr(Key::Start),
            &hotkey,
            key_state,
            BtnStyle::Primary,
            enabled && !running,
            &p,
        )
        .clicked()
        {
            self.start_clicking();
        }
        if widgets::button_with_key(
            ui,
            rect(MARGIN + action_w + 12.0, action_y, action_w, 52.0),
            "stop",
            Some(IconKind::Stop),
            self.tr(Key::Stop),
            &hotkey,
            key_state,
            stop_style,
            enabled && running,
            &p,
        )
        .clicked()
        {
            self.stop_clicking();
        }

        // ---- links ----
        let link_y = 470.0;
        if widgets::link_button(
            ui,
            rect(MARGIN, link_y, action_w, 36.0),
            "open-record",
            self.tr(Key::RecordPlayback),
            true,
            enabled,
            &p,
        )
        .clicked()
        {
            self.set_screen(ctx, super::Screen::Advanced);
        }
        if widgets::link_button(
            ui,
            rect(MARGIN + action_w + 12.0, link_y, action_w, 36.0),
            "open-hotkey",
            self.tr(Key::HotkeySetting),
            false,
            enabled,
            &p,
        )
        .clicked()
        {
            self.open_dialog(ctx, Dialog::Hotkey { value: self.settings.hotkey });
        }

        // ---- hint ----
        // The key cap says whether the hotkey works; the line under it says why.
        let line = if self.settings.hotkey == 0 {
            self.tr(Key::NoHotkey).to_owned()
        } else if key_state == KeyState::Failed {
            i18n::hotkey_busy(self.lang, &hotkey)
        } else {
            i18n::start_hint(self.lang, &hotkey)
        };
        let hint_y = 524.0;
        let height = widgets::paragraph(&painter, pos2(MARGIN, hint_y), &line, CONTENT, p.ink_soft);
        widgets::paragraph(
            &painter,
            pos2(MARGIN, hint_y + height + 1.0),
            self.tr(Key::RecordingInMemory),
            CONTENT,
            p.ink_soft,
        );
    }
}

/// Arrow keys step a focused numeric field; Enter leaves it. Called before the
/// field is drawn, because a focused field consumes the keys it handles.
/// Returns true when the value changed.
fn step_field(ctx: &Context, key: &str, text: &mut String, min: i64, max: i64) -> bool {
    let id = Id::unique(("edit", key));
    if !ctx.memory(|m| m.has_focus(id)) {
        return false;
    }

    let direction = ctx.input(|i| {
        if i.key_pressed(UiKey::ArrowUp) {
            Some(1)
        } else if i.key_pressed(UiKey::ArrowDown) {
            Some(-1)
        } else {
            None
        }
    });
    if let Some(direction) = direction {
        let current = read_number(text) as i64;
        *text = (current + direction).clamp(min, max).to_string();
        return true;
    }
    if ctx.input(|i| i.key_pressed(UiKey::Enter)) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    false
}
