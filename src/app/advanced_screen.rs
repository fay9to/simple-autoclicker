//! Record & playback screen: the two selector tiles, the numbers of the
//! current take and the menu behind "More".

use eframe::egui::{Align2, Context, CornerRadius, Pos2, Stroke, StrokeKind, Ui};

use crate::i18n::{self, Key};
use crate::keys::key_name;
use crate::theme::{fade, font, font_semibold, IconKind};
use crate::widgets::{self, BtnStyle};

use super::{format_span, group, pos2, rect, App, Menu, CONTENT, MARGIN};

impl App {
    pub(super) fn draw_advanced(&mut self, ctx: &Context, ui: &mut Ui, enabled: bool) {
        let p = self.palette;
        let painter = ui.painter().clone();
        let playing = self.is_playing();
        let recording = self.is_recording();
        let tile_w = (CONTENT - 12.0) * 0.5;

        // ---- the two actions ----
        let top = 90.0;
        let play = widgets::tile(
            ui,
            rect(MARGIN, top, tile_w, 150.0),
            "play-tile",
            if playing { IconKind::Stop } else { IconKind::Play },
            if playing {
                self.tr(Key::StopPlayback)
            } else {
                self.tr(Key::Playback)
            },
            self.tr(Key::PlaybackHint),
            p.green,
            playing,
            enabled && !recording,
            &p,
        );
        if play.clicked() {
            self.toggle_playback(ctx);
        }

        let record = widgets::tile(
            ui,
            rect(MARGIN + tile_w + 12.0, top, tile_w, 150.0),
            "record-tile",
            if recording { IconKind::Stop } else { IconKind::Record },
            if recording {
                self.tr(Key::StopRecording)
            } else {
                self.tr(Key::Record)
            },
            self.tr(Key::RecordHintTile),
            p.red,
            recording,
            enabled && !playing,
            &p,
        );
        if record.clicked() {
            self.toggle_recording(ctx);
        }

        // ---- numbers of the take ----
        widgets::label(&painter, pos2(MARGIN, 272.0), self.tr(Key::Details), &p);
        let block = rect(MARGIN, 285.0, CONTENT, 96.0);
        if self.rec.events.is_empty() {
            // Dashed, like a key cap without a hotkey: nothing in the take yet.
            widgets::dashed_box(&painter, block.shrink(0.5), fade(p.ring, 0.8));
            painter.text(
                block.center(),
                Align2::CENTER_CENTER,
                self.tr(Key::NothingRecorded),
                font(13.0),
                p.ink_faint,
            );
        } else {
            painter.rect_filled(block, CornerRadius::same(10), p.insert);
            painter.rect_stroke(
                block,
                CornerRadius::same(10),
                Stroke::new(1.0, p.line),
                StrokeKind::Inside,
            );
            let stats = [
                (self.rec.click_count().to_string(), self.tr(Key::Clicks)),
                (group(self.rec.move_count() as u64), self.tr(Key::Moves)),
                (
                    format_span(self.lang, self.rec.duration_ms().max(0) as u64),
                    self.tr(Key::Duration),
                ),
            ];
            for (index, (value, label)) in stats.iter().enumerate() {
                let x = MARGIN + CONTENT * (index as f32 + 0.5) / 3.0;
                painter.text(
                    Pos2::new(x, block.top() + 38.0),
                    Align2::CENTER_CENTER,
                    value,
                    font_semibold(22.0),
                    p.ink,
                );
                painter.text(
                    Pos2::new(x, block.top() + 68.0),
                    Align2::CENTER_CENTER,
                    *label,
                    font(11.5),
                    p.ink_soft,
                );
            }
        }

        // ---- menu and clear ----
        // The row sits high enough for the menu to open downwards under it.
        let more_rect = rect(MARGIN, 395.0, tile_w, 40.0);
        if widgets::button(
            ui,
            more_rect,
            "more",
            Some(IconKind::More),
            self.tr(Key::More),
            BtnStyle::Quiet,
            enabled,
            &p,
        )
        .clicked()
        {
            self.toggle_menu(Menu::More(more_rect));
        }
        let can_clear = enabled && !recording && !playing && !self.rec.events.is_empty();
        if widgets::button(
            ui,
            rect(MARGIN + tile_w + 12.0, 395.0, tile_w, 40.0),
            "clear",
            None,
            self.tr(Key::ClearRecording),
            BtnStyle::Quiet,
            can_clear,
            &p,
        )
        .clicked()
        {
            self.rec.events.clear();
        }

        // ---- back ----
        // A quiet link at the left; the title bar has the same arrow.
        let back_text = self.tr(Key::Back);
        let back_w = widgets::text_width(&painter, back_text, font_semibold(13.5)) + 47.0;
        if widgets::button(
            ui,
            rect(MARGIN - 12.0, 451.0, back_w, 36.0),
            "back",
            Some(IconKind::ChevronLeft),
            back_text,
            BtnStyle::Ghost,
            enabled,
            &p,
        )
        .clicked()
        {
            self.set_screen(ctx, super::Screen::Main);
        }

        // ---- hint ----
        let hint_y = 505.0;
        let height = widgets::paragraph(
            &painter,
            pos2(MARGIN, hint_y),
            self.tr(Key::RecordingDetailsHint),
            CONTENT,
            p.ink_soft,
        );
        let play_key = self.settings.playback_hotkey;
        let record_key = self.settings.record_hotkey;
        let second = match i18n::hotkey_hint(
            self.lang,
            (play_key != 0).then(|| key_name(play_key)),
            (record_key != 0).then(|| key_name(record_key)),
        ) {
            Some(text) => text,
            None => self.tr(Key::AdvHotkeysHint).to_owned(),
        };
        widgets::paragraph(
            &painter,
            pos2(MARGIN, hint_y + height + 1.0),
            &second,
            CONTENT,
            p.ink_soft,
        );
    }
}
