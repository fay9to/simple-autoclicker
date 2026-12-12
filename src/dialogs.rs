//! Modal dialogs drawn inside the window: messages, hotkey capture, the
//! record screen's settings and the pick-location countdown.

use std::time::Instant;

use eframe::egui::{
    Align2, Area, Color32, Context, CornerRadius, Event, Id, Key, LayerId, Order, Pos2, Rect,
    Shape, Stroke, StrokeKind, Ui, Vec2,
};

use crate::i18n::{self, Key as Text, Lang};
use crate::keys::{key_name, key_to_vk};
use crate::native;
use crate::theme::{fade, font, font_semibold, soft_shadow, Palette, RADIUS_SHELL};
use crate::widgets::{self, BtnStyle};

pub enum Dialog {
    Info {
        text: String,
        warning: bool,
    },
    Hotkey {
        value: u32,
    },
    AdvSettings {
        minimize_play: bool,
        minimize_record: bool,
    },
    AdvHotkeys {
        play: u32,
        record: u32,
        active: usize,
    },
    Pick {
        deadline: Instant,
        result: Option<(i32, i32)>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DialogEvent {
    Ok,
    Cancel,
}

const WIDTH: f32 = 400.0;

fn panel(painter: &eframe::egui::Painter, rect: Rect, p: &Palette) {
    soft_shadow(painter, rect, RADIUS_SHELL, p.shadow);
    painter.rect_filled(rect, CornerRadius::same(RADIUS_SHELL), p.plate);
    painter.rect_stroke(
        rect,
        CornerRadius::same(RADIUS_SHELL),
        Stroke::new(1.0, p.line),
        StrokeKind::Inside,
    );
}

fn title(painter: &eframe::egui::Painter, pos: Pos2, text: &str, p: &Palette) {
    painter.text(pos, Align2::LEFT_TOP, text, font_semibold(15.0), p.ink);
}

fn note(painter: &eframe::egui::Painter, pos: Pos2, text: &str, p: &Palette) {
    painter.text(pos, Align2::LEFT_TOP, text, font(12.5), p.ink_soft);
}

fn centered(screen: Rect, size: Vec2) -> Rect {
    Rect::from_center_size(screen.center(), size)
}

/// OK, then Cancel to its right: the order Windows dialogs use.
fn buttons(ui: &mut Ui, rect: Rect, p: &Palette, lang: Lang, with_cancel: bool) -> Option<DialogEvent> {
    let mut event = None;
    let top = rect.bottom() - 68.0;
    let ok = Rect::from_min_size(Pos2::new(rect.left() + 28.0, top), Vec2::new(160.0, 44.0));
    if widgets::button(ui, ok, "dlg-ok", None, i18n::t(lang, Text::Ok), BtnStyle::Primary, true, p)
        .clicked()
    {
        event = Some(DialogEvent::Ok);
    }

    if with_cancel {
        let cancel = Rect::from_min_size(Pos2::new(ok.right() + 16.0, top), Vec2::new(160.0, 44.0));
        if widgets::button(
            ui,
            cancel,
            "dlg-cancel",
            None,
            i18n::t(lang, Text::Cancel),
            BtnStyle::Quiet,
            true,
            p,
        )
        .clicked()
        {
            event = Some(DialogEvent::Cancel);
        }
    }

    event
}

impl Dialog {
    /// Draws the dimmed backdrop and the dialog itself. Returns the user's
    /// decision for this frame, if any.
    pub fn show(&mut self, ctx: &Context, p: &Palette, lang: Lang) -> Option<DialogEvent> {
        let screen = ctx.viewport_rect();
        let dim = ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("dialog-dim")));
        dim.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(64));

        match self {
            Dialog::Info { text, warning } => {
                let text = text.clone();
                let width = WIDTH;
                let galley = ctx.fonts_mut(|f| f.layout(text.clone(), font(13.5), p.ink, width - 56.0));
                let text_height = galley.size().y.max(20.0);
                let height = 28.0 + text_height + 26.0 + 44.0 + 26.0;
                let rect = centered(screen, Vec2::new(width, height));

                let mut event = None;
                if ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
                    event = Some(DialogEvent::Ok);
                }

                Area::new(Id::unique("dialog"))
                    .order(Order::Foreground)
                    .fixed_pos(rect.min)
                    .show(ctx, |ui| {
                        // Nothing is allocated inside the area, so it is given its rect by hand.
                        ui.expand_to_include_rect(rect);
                        let painter = ui.painter().clone();
                        panel(&painter, rect, p);

                        // A warning is set in red ink, the same ink that marks recording.
                        let color = if *warning { p.red } else { p.ink };
                        let galley = ctx.fonts_mut(|f| f.layout(text, font(13.5), color, width - 56.0));
                        painter.galley(Pos2::new(rect.left() + 28.0, rect.top() + 24.0), galley, color);

                        let ok = Rect::from_min_size(
                            Pos2::new(rect.right() - 28.0 - 140.0, rect.bottom() - 70.0),
                            Vec2::new(140.0, 44.0),
                        );
                        if widgets::button(ui, ok, "dlg-ok", None, i18n::t(lang, Text::Ok), BtnStyle::Primary, true, p)
                            .clicked()
                        {
                            event = Some(DialogEvent::Ok);
                        }
                    });

                event
            }

            Dialog::Hotkey { value } => {
                if let Some(event) = capture_single_key(ctx, value) {
                    return Some(event);
                }

                let rect = centered(screen, Vec2::new(WIDTH, 232.0));
                let mut event = None;
                Area::new(Id::unique("dialog"))
                    .order(Order::Foreground)
                    .fixed_pos(rect.min)
                    .show(ctx, |ui| {
                        // Nothing is allocated inside the area, so it is given its rect by hand.
                        ui.expand_to_include_rect(rect);
                        let painter = ui.painter().clone();
                        panel(&painter, rect, p);
                        title(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 22.0),
                            i18n::t(lang, Text::DialogHotkey),
                            p,
                        );
                        note(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 54.0),
                            i18n::t(lang, Text::StartStop),
                            p,
                        );

                        let field = Rect::from_min_size(
                            Pos2::new(rect.left() + 28.0, rect.top() + 74.0),
                            Vec2::new(WIDTH - 56.0, 40.0),
                        );
                        widgets::key_field(ui, field, "start-stop-key", &key_name(*value), true, p);

                        note(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 124.0),
                            i18n::t(lang, Text::PressToAssign),
                            p,
                        );

                        if let Some(result) = buttons(ui, rect, p, lang, true) {
                            event = Some(result);
                        }
                    });
                event
            }

            Dialog::AdvSettings {
                minimize_play,
                minimize_record,
            } => {
                let rect = centered(screen, Vec2::new(WIDTH, 236.0));
                let mut event = None;
                Area::new(Id::unique("dialog"))
                    .order(Order::Foreground)
                    .fixed_pos(rect.min)
                    .show(ctx, |ui| {
                        // Nothing is allocated inside the area, so it is given its rect by hand.
                        ui.expand_to_include_rect(rect);
                        let painter = ui.painter().clone();
                        panel(&painter, rect, p);
                        title(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 22.0),
                            i18n::t(lang, Text::DialogSettings),
                            p,
                        );

                        let play_rect = Rect::from_min_size(
                            Pos2::new(rect.left() + 28.0, rect.top() + 64.0),
                            Vec2::new(WIDTH - 56.0, 26.0),
                        );
                        if widgets::checkbox(
                            ui,
                            play_rect,
                            "min-play",
                            i18n::t(lang, Text::MinimizePlaying),
                            *minimize_play,
                            true,
                            p,
                        )
                        .clicked()
                        {
                            *minimize_play = !*minimize_play;
                        }

                        let record_rect = Rect::from_min_size(
                            Pos2::new(rect.left() + 28.0, rect.top() + 100.0),
                            Vec2::new(WIDTH - 56.0, 26.0),
                        );
                        if widgets::checkbox(
                            ui,
                            record_rect,
                            "min-record",
                            i18n::t(lang, Text::MinimizeRecording),
                            *minimize_record,
                            true,
                            p,
                        )
                        .clicked()
                        {
                            *minimize_record = !*minimize_record;
                        }

                        if let Some(result) = buttons(ui, rect, p, lang, true) {
                            event = Some(result);
                        }
                    });
                event
            }

            Dialog::AdvHotkeys { play, record, active } => {
                if let Some(event) = capture_double_key(ctx, play, record, active) {
                    return Some(event);
                }

                let rect = centered(screen, Vec2::new(WIDTH, 300.0));
                let mut event = None;
                Area::new(Id::unique("dialog"))
                    .order(Order::Foreground)
                    .fixed_pos(rect.min)
                    .show(ctx, |ui| {
                        // Nothing is allocated inside the area, so it is given its rect by hand.
                        ui.expand_to_include_rect(rect);
                        let painter = ui.painter().clone();
                        panel(&painter, rect, p);
                        title(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 22.0),
                            i18n::t(lang, Text::DialogHotkeys),
                            p,
                        );

                        note(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 56.0),
                            i18n::t(lang, Text::PlaybackStop),
                            p,
                        );
                        let play_rect = Rect::from_min_size(
                            Pos2::new(rect.left() + 28.0, rect.top() + 74.0),
                            Vec2::new(WIDTH - 56.0, 40.0),
                        );
                        let play_field = widgets::key_field(
                            ui,
                            play_rect,
                            "play-key",
                            &key_display(*play),
                            *active == 0,
                            p,
                        );

                        note(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 130.0),
                            i18n::t(lang, Text::RecordStop),
                            p,
                        );
                        let record_rect = Rect::from_min_size(
                            Pos2::new(rect.left() + 28.0, rect.top() + 148.0),
                            Vec2::new(WIDTH - 56.0, 40.0),
                        );
                        let record_field = widgets::key_field(
                            ui,
                            record_rect,
                            "record-key",
                            &key_display(*record),
                            *active == 1,
                            p,
                        );

                        if play_field.clicked() {
                            *active = 0;
                        }
                        if record_field.clicked() {
                            *active = 1;
                        }

                        note(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 198.0),
                            i18n::t(lang, Text::PressToAssign),
                            p,
                        );

                        if let Some(result) = buttons(ui, rect, p, lang, true) {
                            event = Some(result);
                        }
                    });
                event
            }

            Dialog::Pick { deadline, result } => {
                if result.is_none() && Instant::now() >= *deadline {
                    let (x, y) = native::cursor_pos();
                    *result = Some((x, y));
                    return Some(DialogEvent::Ok);
                }

                let rect = centered(screen, Vec2::new(380.0, 196.0));
                // Three seconds of countdown; a scene may hand in a longer
                // deadline to hold the dialog open.
                let remaining = deadline.saturating_duration_since(Instant::now()).as_secs_f32().min(3.0);
                let fraction = (remaining / 3.0).clamp(0.0, 1.0);
                let seconds = remaining.ceil().max(1.0) as i32;

                Area::new(Id::unique("dialog"))
                    .order(Order::Foreground)
                    .fixed_pos(rect.min)
                    .show(ctx, |ui| {
                        // Nothing is allocated inside the area, so it is given its rect by hand.
                        ui.expand_to_include_rect(rect);
                        ui.expand_to_include_rect(rect);
                        let painter = ui.painter().clone();
                        panel(&painter, rect, p);
                        title(
                            &painter,
                            Pos2::new(rect.left() + 28.0, rect.top() + 20.0),
                            i18n::t(lang, Text::DialogPick),
                            p,
                        );

                        let galley = painter.layout(
                            i18n::t(lang, Text::PickHint).to_owned(),
                            font(13.0),
                            p.ink_soft,
                            WIDTH - 72.0,
                        );
                        painter.galley(
                            Pos2::new(rect.left() + 28.0, rect.top() + 50.0),
                            galley,
                            p.ink_soft,
                        );

                        // The ring empties like a refill: blue ink left, then none.
                        let center = Pos2::new(rect.center().x, rect.top() + 128.0);
                        painter.circle_stroke(center, 22.0, Stroke::new(3.0, fade(p.ink, 0.12)));
                        if fraction > 0.0 {
                            let points = (0..=48)
                                .map(|step| {
                                    let angle = -std::f32::consts::FRAC_PI_2
                                        + step as f32 * std::f32::consts::TAU * fraction / 48.0;
                                    center + Vec2::new(angle.cos(), angle.sin()) * 22.0
                                })
                                .collect();
                            painter.add(Shape::line(points, Stroke::new(3.0, p.blue)));
                        }
                        painter.text(center, Align2::CENTER_CENTER, seconds.to_string(), font_semibold(20.0), p.ink);
                    });

                None
            }
        }
    }
}

/// An unassigned hotkey is shown as a dash, not as a key that does nothing.
fn key_display(vk: u32) -> String {
    if vk == 0 {
        "—".to_owned()
    } else {
        key_name(vk)
    }
}

fn pressed_key(ctx: &Context) -> Option<Key> {
    ctx.input(|i| {
        i.events.iter().find_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                ..
            } => Some(*key),
            _ => None,
        })
    })
}

fn capture_single_key(ctx: &Context, value: &mut u32) -> Option<DialogEvent> {
    let key = pressed_key(ctx)?;
    match key {
        Key::Escape => Some(DialogEvent::Cancel),
        Key::Enter => Some(DialogEvent::Ok),
        _ => {
            if let Some(vk) = key_to_vk(key) {
                *value = vk;
            }
            None
        }
    }
}

fn capture_double_key(
    ctx: &Context,
    play: &mut u32,
    record: &mut u32,
    active: &mut usize,
) -> Option<DialogEvent> {
    let key = pressed_key(ctx)?;
    match key {
        Key::Escape => Some(DialogEvent::Cancel),
        Key::Enter => Some(DialogEvent::Ok),
        _ => {
            if let Some(vk) = key_to_vk(key) {
                if *active == 0 {
                    *play = vk;
                } else {
                    *record = vk;
                }
            }
            None
        }
    }
}
