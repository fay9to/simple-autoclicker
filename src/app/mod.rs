//! Application state, the title bar with the ink ruler, the status line and
//! the update loop.

mod advanced_screen;
mod main_screen;
mod menus;
#[cfg(feature = "docs-shots")]
mod shots;

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, Context, CornerRadius, Id, LayerId, Pos2, Rect, Stroke, StrokeKind, Ui,
    Vec2, ViewportCommand,
};
use windows::Win32::Foundation::HWND;

use crate::dialogs::{Dialog, DialogEvent};
use crate::engine::{ClickConfig, Engine};
use crate::hotkeys::{Hotkeys, ID_PLAYBACK, ID_RECORD, ID_START_STOP};
use crate::i18n::{self, Key, Lang};
use crate::keys::key_name;
use crate::native::{self, MouseButtonKind};
use crate::record::Recorder;
use crate::ruler::Ruler;
use crate::settings::{AppTheme, Settings};
use crate::theme::{self, fade, font, font_semibold, IconKind, Palette, RADIUS_SHELL};
use crate::widgets::{self, KeyState, Tick};

pub const BASE_TITLE: &str = "Simple Auto Clicker";
pub const WINDOW_WIDTH: f32 = 480.0;
pub const WINDOW_HEIGHT: f32 = 640.0;
/// Height of the title bar.
pub const HEADER_HEIGHT: f32 = 56.0;
/// Side margin shared by every screen.
pub const MARGIN: f32 = 24.0;
/// Width available between the margins.
pub const CONTENT: f32 = WINDOW_WIDTH - 2.0 * MARGIN;
/// Top of the status line at the bottom of the window.
pub const FOOTER_TOP: f32 = WINDOW_HEIGHT - 44.0;
/// How much recent time the ink ruler shows while something is live.
const RULER_WINDOW: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Main,
    Advanced,
}

#[derive(Clone, Copy)]
pub enum Menu {
    Theme(Rect),
    Language(Rect),
    More(Rect),
}

pub struct HotkeySync {
    pub registered: bool,
    pub attempts: u32,
    pub next_try: Option<Instant>,
}

pub struct App {
    pub settings: Settings,
    pub dark: bool,
    /// True once DWM agreed to blur the desktop behind the window.
    pub frosted: bool,
    pub palette: Palette,
    pub lang: Lang,
    pub screen: Screen,

    pub hwnd: Option<HWND>,
    pub started: bool,
    /// Set by the first Start, and never cleared: the status line then reads
    /// "stopped" instead of "ready".
    pub ever_started: bool,
    was_running: bool,
    /// Total of the fixed run in progress, when there is one.
    pub run_total: Option<u32>,
    /// Share of a fixed run that was still ahead when the last run ended.
    pub tube_left: f32,

    // Main screen inputs.
    pub hours: String,
    pub mins: String,
    pub secs: String,
    pub millis: String,
    pub button_idx: usize,
    pub type_idx: usize,
    pub repeat_until_stopped: bool,
    pub repeat_text: String,
    pub cursor_picked: bool,
    pub x: String,
    pub y: String,

    pub engine: Engine,
    pub hotkeys: Hotkeys,
    pub hotkey_sync: HotkeySync,

    pub dialog: Option<Dialog>,
    pub menu: Option<Menu>,

    pub rec: Recorder,
    pub adv_keys_registered: bool,

    /// Ticks of the last few seconds, in the ink that was live.
    pub ruler: Ruler,
    /// Events of the current recording already put on the ruler.
    ruler_events: usize,
    start_attempts: u32,

    #[cfg(feature = "docs-shots")]
    pub shots: Option<shots::Shots>,
    /// Pretends the engine is clicking, for the screenshot mode only.
    #[cfg(feature = "docs-shots")]
    pub preview_running: bool,
    #[cfg(feature = "docs-shots")]
    pub preview_clicks: u32,
    #[cfg(feature = "docs-shots")]
    pub preview_recording: bool,
    #[cfg(feature = "docs-shots")]
    pub preview_playing: bool,
    #[cfg(feature = "docs-shots")]
    pub preview_play_ms: i64,
}

/// True when the app was started as a screenshot run or a live preview
/// (`SAC_SHOT_DIR` / `SAC_PREVIEW`). Such a run touches nothing real.
fn preview_requested() -> bool {
    cfg!(feature = "docs-shots")
        && (std::env::var_os("SAC_SHOT_DIR").is_some() || std::env::var_os("SAC_PREVIEW").is_some())
}

pub fn pos2(x: f32, y: f32) -> Pos2 {
    Pos2::new(x, y)
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), Vec2::new(w, h))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        theme::install_fonts(&cc.egui_ctx);

        let dark = theme::resolve(settings.theme);
        let palette = Palette::new(dark, false);
        theme::apply_style(&cc.egui_ctx, &palette, dark);

        let lang = settings.language.unwrap_or_else(Lang::detect);
        let preview = preview_requested();

        let hotkeys = Hotkeys::new();
        let mut hotkey_sync = HotkeySync {
            registered: false,
            attempts: 0,
            next_try: None,
        };
        if preview {
            hotkey_sync.registered = settings.hotkey != 0;
        } else if settings.hotkey != 0 && hotkeys.set(ID_START_STOP, settings.hotkey) {
            hotkey_sync.registered = true;
        } else {
            hotkey_sync.next_try = Some(Instant::now() + Duration::from_millis(250));
        }

        Self {
            settings,
            dark,
            frosted: false,
            palette,
            lang,
            screen: Screen::Main,
            hwnd: None,
            started: false,
            ever_started: false,
            was_running: false,
            run_total: None,
            tube_left: 1.0,
            hours: "0".to_string(),
            mins: "0".to_string(),
            secs: "0".to_string(),
            millis: "100".to_string(),
            button_idx: 0,
            type_idx: 0,
            repeat_until_stopped: true,
            repeat_text: "1".to_string(),
            cursor_picked: false,
            x: "0".to_string(),
            y: "0".to_string(),
            engine: Engine::new(),
            hotkeys,
            hotkey_sync,
            dialog: None,
            menu: None,
            rec: Recorder::new(),
            adv_keys_registered: false,
            ruler: Ruler::default(),
            ruler_events: 0,
            start_attempts: 0,
            #[cfg(feature = "docs-shots")]
            shots: if preview {
                Some(shots::Shots::new())
            } else {
                None
            },
            #[cfg(feature = "docs-shots")]
            preview_running: false,
            #[cfg(feature = "docs-shots")]
            preview_clicks: 0,
            #[cfg(feature = "docs-shots")]
            preview_recording: false,
            #[cfg(feature = "docs-shots")]
            preview_playing: false,
            #[cfg(feature = "docs-shots")]
            preview_play_ms: 0,
        }
    }

    pub fn tr(&self, key: Key) -> &'static str {
        i18n::t(self.lang, key)
    }

    /// True in a screenshot run or preview: no hotkey is registered, nothing
    /// is saved and nothing is clicked for real.
    pub fn frozen(&self) -> bool {
        #[cfg(feature = "docs-shots")]
        if self.shots.is_some() {
            return true;
        }
        false
    }

    // --------------------------------------------------------------- live state

    pub fn running(&self) -> bool {
        #[cfg(feature = "docs-shots")]
        if self.preview_running {
            return true;
        }
        self.engine.is_running()
    }

    /// Clicks of the current run, or of the last one once it has ended.
    pub fn clicks(&self) -> u32 {
        // A screenshot scene states its count itself: nothing really clicks.
        #[cfg(feature = "docs-shots")]
        if self.frozen() {
            return self.preview_clicks;
        }
        self.engine.clicks()
    }

    pub fn is_recording(&self) -> bool {
        #[cfg(feature = "docs-shots")]
        if self.preview_recording {
            return true;
        }
        self.rec.recording
    }

    pub fn is_playing(&self) -> bool {
        #[cfg(feature = "docs-shots")]
        if self.preview_playing {
            return true;
        }
        self.rec.playing
    }

    /// How far playback is into the take, in milliseconds.
    fn playhead_ms(&self) -> Option<i64> {
        #[cfg(feature = "docs-shots")]
        if self.preview_playing {
            return Some(self.preview_play_ms);
        }
        self.rec.play_elapsed_ms()
    }

    // ------------------------------------------------------------ state polling

    fn poll_state(&mut self) {
        // The previous instance may still hold the key for a moment after a
        // restart, so retry a few times before giving up silently.
        if !self.hotkey_sync.registered && self.settings.hotkey != 0 {
            let due = self
                .hotkey_sync
                .next_try
                .map(|at| Instant::now() >= at)
                .unwrap_or(false);
            if due && self.hotkey_sync.attempts < 12 {
                self.hotkey_sync.attempts += 1;
                if self.hotkeys.set(ID_START_STOP, self.settings.hotkey) {
                    self.hotkey_sync.registered = true;
                    self.hotkey_sync.attempts = 0;
                    self.hotkey_sync.next_try = None;
                } else {
                    self.hotkey_sync.next_try = Some(Instant::now() + Duration::from_millis(250));
                }
            }
        }
    }

    /// Applies hotkey presses. Returns true when one of them changed something.
    fn handle_hotkeys(&mut self, ctx: &Context) -> bool {
        let mut handled = false;
        for id in self.hotkeys.poll() {
            match id {
                ID_START_STOP => self.toggle_clicking(),
                ID_PLAYBACK if self.screen == Screen::Advanced => self.toggle_playback(ctx),
                ID_RECORD if self.screen == Screen::Advanced => self.toggle_recording(ctx),
                _ => continue,
            }
            handled = true;
        }
        handled
    }

    // ---------------------------------------------------------------- clicking

    fn build_config(&self) -> ClickConfig {
        let total = read_number(&self.hours) as u64 * 3_600_000
            + read_number(&self.mins) as u64 * 60_000
            + read_number(&self.secs) as u64 * 1_000
            + read_number(&self.millis) as u64;
        let interval_ms = if total == 0 { 1 } else { total.min(u32::MAX as u64) };

        ClickConfig {
            interval_ms,
            button: match self.button_idx {
                1 => MouseButtonKind::Right,
                2 => MouseButtonKind::Middle,
                _ => MouseButtonKind::Left,
            },
            double_click: self.type_idx == 1,
            repeat_forever: self.repeat_until_stopped,
            repeat_count: read_number(&self.repeat_text).max(1),
            fixed_position: self.cursor_picked,
            x: read_coord(&self.x),
            y: read_coord(&self.y),
        }
    }

    /// Interval of the clicks on screen, in milliseconds.
    pub fn interval_ms(&self) -> u64 {
        self.build_config().interval_ms.max(1)
    }

    /// Clicks per second for that interval.
    pub fn clicks_per_second(&self) -> f64 {
        1000.0 / self.interval_ms() as f64
    }

    /// Share of a fixed run that has not been clicked yet.
    pub fn tube_left(&self) -> f32 {
        match self.run_total {
            Some(total) if self.running() => {
                1.0 - (self.clicks() as f32 / total.max(1) as f32).min(1.0)
            }
            _ => self.tube_left,
        }
    }

    /// What the status line says on the right: the count once a run exists,
    /// the speed of the clicks before that.
    fn metric_text(&self) -> String {
        if self.screen == Screen::Advanced {
            if self.rec.events.is_empty() {
                return String::new();
            }
            return format!(
                "{} · {}",
                i18n::clicks(self.lang, self.rec.click_count()),
                format_span(self.lang, self.rec.duration_ms().max(0) as u64)
            );
        }
        if self.running() || self.ever_started {
            return group(self.clicks() as u64);
        }
        format_rate(self.lang, self.clicks_per_second())
    }

    /// The hotkey as a key cap shows it: its name, and whether it works.
    fn hotkey_display(&self, vk: u32) -> (String, KeyState) {
        if vk == 0 {
            return ("—".to_string(), KeyState::Unassigned);
        }
        let state = if vk == self.settings.hotkey && !self.hotkey_sync.registered {
            KeyState::Failed
        } else {
            KeyState::Normal
        };
        (key_name(vk), state)
    }

    fn start_clicking(&mut self) {
        if self.engine.is_running() || self.frozen() {
            return;
        }
        self.ever_started = true;
        self.ruler.clear();
        self.ruler.reset_clicks();
        let config = self.build_config();
        self.run_total = (!config.repeat_forever).then_some(config.repeat_count);
        self.engine.start(config);
    }

    fn stop_clicking(&mut self) {
        self.engine.stop();
    }

    fn toggle_clicking(&mut self) {
        if self.engine.is_running() {
            self.stop_clicking();
        } else {
            self.start_clicking();
        }
    }

    // --------------------------------------------------------------- recording

    fn own_window(&self) -> Option<(i32, i32, i32, i32)> {
        let hwnd = self.hwnd?;
        if native::is_minimized(hwnd) {
            return None;
        }
        native::window_rect(hwnd)
    }

    pub fn toggle_recording(&mut self, ctx: &Context) {
        if self.rec.recording {
            self.stop_recording(ctx);
        } else {
            self.start_recording(ctx);
        }
    }

    fn start_recording(&mut self, ctx: &Context) {
        if self.rec.playing || self.frozen() {
            return;
        }

        if !self.rec.start_recording() {
            self.open_dialog(
                ctx,
                Dialog::Info {
                    text: self.tr(Key::HookFailed).to_string(),
                    warning: true,
                },
            );
            return;
        }

        self.ruler_events = 0;
        if self.settings.minimize_when_recording {
            self.rec.restore_after = true;
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    fn stop_recording(&mut self, ctx: &Context) {
        self.rec.stop_recording();
        self.restore_if_needed(ctx);
    }

    pub fn toggle_playback(&mut self, ctx: &Context) {
        if self.rec.playing {
            self.stop_playback(ctx);
        } else {
            self.start_playback(ctx);
        }
    }

    fn start_playback(&mut self, ctx: &Context) {
        if self.rec.recording || self.frozen() {
            return;
        }
        if self.rec.events.is_empty() {
            self.open_dialog(
                ctx,
                Dialog::Info {
                    text: self.tr(Key::NothingRecordedMessage).to_string(),
                    warning: false,
                },
            );
            return;
        }

        if !self.rec.start_playback() {
            return;
        }

        if self.settings.minimize_when_playing {
            self.rec.restore_after = true;
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    fn stop_playback(&mut self, ctx: &Context) {
        self.rec.stop_playback();
        self.restore_if_needed(ctx);
    }

    fn restore_if_needed(&mut self, ctx: &Context) {
        if !self.rec.restore_after {
            return;
        }
        self.rec.restore_after = false;
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    // ------------------------------------------------------------------ screens

    pub fn set_screen(&mut self, ctx: &Context, screen: Screen) {
        if self.screen == screen {
            return;
        }

        match screen {
            Screen::Main => {
                self.stop_recording(ctx);
                self.stop_playback(ctx);
                self.unregister_advanced_hotkeys();
            }
            Screen::Advanced => self.register_advanced_hotkeys(),
        }

        self.screen = screen;
        self.menu = None;
    }

    fn register_advanced_hotkeys(&mut self) {
        if self.frozen() {
            self.adv_keys_registered = true;
            return;
        }
        let play = self.settings.playback_hotkey;
        let record = self.settings.record_hotkey;
        if play != 0 {
            self.hotkeys.set(ID_PLAYBACK, play);
        }
        if record != 0 {
            self.hotkeys.set(ID_RECORD, record);
        }
        self.adv_keys_registered = true;
    }

    fn unregister_advanced_hotkeys(&mut self) {
        if !self.adv_keys_registered {
            return;
        }
        if !self.frozen() {
            self.hotkeys.set(ID_PLAYBACK, 0);
            self.hotkeys.set(ID_RECORD, 0);
        }
        self.adv_keys_registered = false;
    }

    // ------------------------------------------------------------------- theme

    fn refresh_palette(&mut self, ctx: &Context) {
        self.palette = Palette::new(self.dark, self.frosted);
        theme::apply_style(ctx, &self.palette, self.dark);
        if let Some(hwnd) = self.hwnd {
            native::set_dark_title_bar(hwnd, self.dark);
        }
    }

    fn set_theme(&mut self, ctx: &Context, mode: AppTheme) {
        if self.settings.theme == mode && self.dark == theme::resolve(mode) {
            return;
        }

        self.settings.theme = mode;
        if !self.frozen() {
            self.settings.save();
        }
        self.dark = theme::resolve(mode);
        self.refresh_palette(ctx);
    }

    fn set_language(&mut self, lang: Lang) {
        if self.lang == lang {
            return;
        }
        self.lang = lang;
        self.settings.language = Some(lang);
        if !self.frozen() {
            self.settings.save();
        }
    }

    // ------------------------------------------------------------------ dialogs

    fn open_dialog(&mut self, ctx: &Context, dialog: Dialog) {
        self.menu = None;
        self.dialog = Some(dialog);
        // Steals focus from any text field so typing goes to the dialog only.
        ctx.memory_mut(|m| m.request_focus(Id::unique("dialog-input")));
    }

    /// Draws the open dialog, if any, and returns its decision for this frame.
    fn draw_dialog(&mut self, ctx: &Context) -> Option<DialogEvent> {
        self.dialog
            .as_mut()?
            .show(ctx, &self.palette, self.lang)
    }

    fn apply_dialog_event(&mut self, ctx: &Context, event: DialogEvent) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };

        match (dialog, event) {
            (Dialog::Info { .. }, _) => {}
            (Dialog::Hotkey { value }, DialogEvent::Ok) => self.apply_start_hotkey(ctx, value),
            (
                Dialog::AdvSettings {
                    minimize_play,
                    minimize_record,
                },
                DialogEvent::Ok,
            ) => {
                self.settings.minimize_when_playing = minimize_play;
                self.settings.minimize_when_recording = minimize_record;
                if !self.frozen() {
                    self.settings.save();
                }
            }
            (Dialog::AdvHotkeys { play, record, .. }, DialogEvent::Ok) => {
                self.apply_advanced_hotkeys(ctx, play, record);
            }
            (Dialog::Pick { result: Some((x, y)), .. }, DialogEvent::Ok) => {
                self.x = x.to_string();
                self.y = y.to_string();
                self.cursor_picked = true;
            }
            _ => {}
        }
    }

    fn apply_start_hotkey(&mut self, ctx: &Context, value: u32) {
        if self.frozen() {
            self.settings.hotkey = value;
            self.hotkey_sync.registered = value != 0;
            return;
        }

        let previous = self.settings.hotkey;
        if self.hotkeys.set(ID_START_STOP, value) {
            self.settings.hotkey = value;
            self.settings.save();
            self.hotkey_sync.registered = true;
            self.hotkey_sync.attempts = 0;
            self.hotkey_sync.next_try = None;
        } else {
            let _ = self.hotkeys.set(ID_START_STOP, previous);
            self.open_dialog(
                ctx,
                Dialog::Info {
                    text: i18n::hotkey_busy(self.lang, &key_name(value)),
                    warning: true,
                },
            );
        }
    }

    fn apply_advanced_hotkeys(&mut self, ctx: &Context, play: u32, record: u32) {
        if self.frozen() {
            self.settings.playback_hotkey = play;
            self.settings.record_hotkey = record;
            return;
        }

        let old_play = self.settings.playback_hotkey;
        let old_record = self.settings.record_hotkey;

        let play_ok = self.hotkeys.set(ID_PLAYBACK, play);
        let record_ok = if play_ok {
            self.hotkeys.set(ID_RECORD, record)
        } else {
            false
        };
        if play_ok && record_ok {
            self.settings.playback_hotkey = play;
            self.settings.record_hotkey = record;
            self.settings.save();
        } else {
            let _ = self.hotkeys.set(ID_PLAYBACK, old_play);
            let _ = self.hotkeys.set(ID_RECORD, old_record);
            self.open_dialog(
                ctx,
                Dialog::Info {
                    text: self.tr(Key::HotkeysBusy).to_string(),
                    warning: true,
                },
            );
        }
    }

    // ------------------------------------------------------------------ chrome

    fn startup(&mut self, ctx: &Context) {
        let Some(hwnd) = native::find_app_window() else {
            // The native window can take a frame or two to appear.
            self.start_attempts += 1;
            self.started = self.start_attempts > 120;
            return;
        };

        self.hwnd = Some(hwnd);
        native::lock_size(hwnd);
        native::round_corners(hwnd);
        native::set_dark_title_bar(hwnd, self.dark);

        // The blur needs the native window, so the barrel's final translucency
        // is only known here. An offscreen screenshot run has no desktop
        // behind it and takes the translucency from its scene instead.
        #[cfg(feature = "docs-shots")]
        let offscreen = self.frozen() && !shots::is_preview();
        #[cfg(not(feature = "docs-shots"))]
        let offscreen = false;
        if !offscreen && native::enable_backdrop(hwnd) {
            self.frosted = true;
            self.refresh_palette(ctx);
        }

        self.center_window(ctx, Vec2::new(WINDOW_WIDTH, WINDOW_HEIGHT));
        self.started = true;
    }

    /// Keeps the window exactly at its design size, even if something asks the
    /// system to maximize it (the window has no maximize box to begin with).
    fn enforce_size(&self, ctx: &Context) {
        if self.hwnd.map(native::is_minimized).unwrap_or(false) {
            return;
        }
        let size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
        if let Some(size) = size {
            if (size.x - WINDOW_WIDTH).abs() > 1.0 || (size.y - WINDOW_HEIGHT).abs() > 1.0 {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                    WINDOW_WIDTH,
                    WINDOW_HEIGHT,
                )));
            }
        }
    }

    fn center_window(&self, ctx: &Context, size: Vec2) {
        if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
            if monitor.x > 0.0 && monitor.y > 0.0 {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
                    ((monitor.x - size.x) * 0.5).max(0.0),
                    ((monitor.y - size.y) * 0.5).max(0.0),
                )));
            }
        }
    }

    /// The barrel: one translucent fill over the desktop and its rim.
    fn paint_background(&self, ctx: &Context) {
        let rect = ctx.viewport_rect();
        let p = self.palette;
        let painter = ctx.layer_painter(LayerId::background());
        painter.rect_filled(rect, CornerRadius::same(RADIUS_SHELL), p.shell);
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(RADIUS_SHELL),
            Stroke::new(1.0, p.edge),
            StrokeKind::Inside,
        );
    }

    fn status(&self) -> (&'static str, Option<Color32>) {
        let p = self.palette;
        if self.screen == Screen::Advanced {
            if self.is_recording() {
                (self.tr(Key::Recording), Some(p.red))
            } else if self.is_playing() {
                (self.tr(Key::Playing), Some(p.green))
            } else {
                (self.tr(Key::Ready), None)
            }
        } else if self.running() {
            (self.tr(Key::Running), Some(p.green))
        } else if self.ever_started {
            (self.tr(Key::Stopped), None)
        } else {
            (self.tr(Key::Ready), None)
        }
    }

    fn draw_header(&mut self, ctx: &Context, ui: &mut Ui) {
        let p = self.palette;

        // Dragging the bar moves the window. This is deliberately not a widget:
        // a widget that senses dragging is also a tab stop, and that stop would
        // be invisible. Presses that begin on a button stay clicks.
        let bar = rect(0.0, 0.0, WINDOW_WIDTH, HEADER_HEIGHT);
        let size = 30.0;
        let y = 13.0;
        let close = rect(WINDOW_WIDTH - MARGIN - size, y, size, size);
        let minimize = close.translate(Vec2::new(-36.0, 0.0));
        let language = minimize.translate(Vec2::new(-36.0, 0.0));
        let appearance = language.translate(Vec2::new(-36.0, 0.0));
        let back = rect(MARGIN - 6.0, 12.0, 32.0, 32.0);
        let on_back = self.screen == Screen::Advanced;
        let dragging = ctx.input(|i| {
            let pointer = &i.pointer;
            pointer.primary_down()
                && pointer.is_decidedly_dragging()
                && pointer.press_origin().is_some_and(|from| {
                    bar.contains(from)
                        && !(on_back && back.contains(from))
                        && ![close, minimize, language, appearance]
                            .iter()
                            .any(|button| button.contains(from))
                })
        });
        if dragging {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        // The record screen gets a back arrow in place of the mark.
        let text_left = if on_back {
            if widgets::icon_button(ui, back, "nav-back", IconKind::ChevronLeft, 17.0, true, &p)
                .on_hover_text(self.tr(Key::Back))
                .clicked()
            {
                self.set_screen(ctx, Screen::Main);
            }
            back.right() + 10.0
        } else {
            let mark = rect(MARGIN - 2.0, 15.0, 26.0, 26.0);
            let painter = ui.painter();
            painter.rect_filled(mark, CornerRadius::same(8), p.blue);
            theme::draw_icon(
                painter,
                Rect::from_center_size(mark.center(), Vec2::splat(15.0)),
                IconKind::Cursor,
                p.on_blue,
                p.blue,
            );
            mark.right() + 10.0
        };

        let title = if self.screen == Screen::Advanced {
            self.tr(Key::RecordPlayback)
        } else {
            BASE_TITLE
        };
        ui.painter().text(
            pos2(text_left, HEADER_HEIGHT * 0.5),
            Align2::LEFT_CENTER,
            title,
            font_semibold(14.0),
            p.ink,
        );

        // Window buttons, laid out above, from the right edge inwards.
        let theme_icon = if self.dark { IconKind::Sun } else { IconKind::Moon };
        if widgets::icon_button(ui, appearance, "win-theme", theme_icon, 15.0, true, &p)
            .on_hover_text(self.tr(Key::TipTheme))
            .clicked()
        {
            self.toggle_menu(Menu::Theme(appearance));
        }

        if widgets::icon_button(ui, language, "win-language", IconKind::Globe, 15.0, true, &p)
            .on_hover_text(self.tr(Key::TipLanguage))
            .clicked()
        {
            self.toggle_menu(Menu::Language(language));
        }

        if widgets::icon_button(ui, minimize, "win-min", IconKind::Minus, 15.0, true, &p)
            .on_hover_text(self.tr(Key::TipMinimize))
            .clicked()
        {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }

        if widgets::icon_button(ui, close, "win-close", IconKind::Close, 14.0, true, &p)
            .on_hover_text(self.tr(Key::TipClose))
            .clicked()
        {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// Live: the last few seconds of ticks. With a recording on the record
    /// screen, the whole take stretched across the ruler instead.
    fn draw_ruler(&mut self, ui: &mut Ui) {
        let rect = rect(MARGIN, HEADER_HEIGHT + 2.0, CONTENT, 12.0);
        let take = self.screen == Screen::Advanced
            && !self.is_recording()
            && !self.rec.events.is_empty();
        let (ticks, playhead) = if take {
            self.take_ticks()
        } else {
            let p = self.palette;
            let ticks = self
                .ruler
                .recent(Instant::now(), RULER_WINDOW)
                .into_iter()
                .map(|(at, mark)| Tick {
                    at,
                    color: fade(mark.ink.color(&p), if mark.tall { 1.0 } else { 0.4 }),
                    tall: mark.tall,
                })
                .collect();
            (ticks, None)
        };
        widgets::ink_ruler(ui.painter(), rect, &self.palette, &ticks, playhead);
    }

    /// The recording drawn once across the ruler, newest event at the right.
    fn take_ticks(&self) -> (Vec<Tick>, Option<f32>) {
        // One tick per press: the release of the same click lands on it.
        let presses: Vec<i64> = self
            .rec
            .events
            .iter()
            .filter(|event| !event.is_move && event.down)
            .map(|event| event.time_ms.max(0))
            .collect();
        // At most one tick every second point: a long take is thinned evenly.
        let step = (presses.len() / 200).max(1);
        let length = self.rec.duration_ms().max(1) as f32;
        let ticks = presses
            .iter()
            .step_by(step)
            .map(|time| Tick {
                at: *time as f32 / length,
                color: self.palette.red,
                tall: true,
            })
            .collect();

        let playhead = self
            .playhead_ms()
            .map(|elapsed| (elapsed.max(0) as f32 / length).min(1.0));
        (ticks, playhead)
    }

    fn draw_footer(&self, ui: &mut Ui) {
        let p = self.palette;
        let painter = ui.painter();
        painter.line_segment(
            [pos2(MARGIN, FOOTER_TOP), pos2(WINDOW_WIDTH - MARGIN, FOOTER_TOP)],
            Stroke::new(1.0, p.line),
        );

        let (state, color) = self.status();
        let cy = FOOTER_TOP + 22.0;
        widgets::led(painter, pos2(MARGIN + 4.0, cy), color, &p);

        let text = if self.screen == Screen::Main && self.running() {
            format!("{} · {}", state, format_rate(self.lang, self.clicks_per_second()))
        } else {
            state.to_owned()
        };
        painter.text(
            pos2(MARGIN + 18.0, cy),
            Align2::LEFT_CENTER,
            text,
            font(12.5),
            if color.is_some() { p.ink } else { p.ink_soft },
        );

        let metric = self.metric_text();
        if !metric.is_empty() {
            painter.text(
                pos2(WINDOW_WIDTH - MARGIN, cy),
                Align2::RIGHT_CENTER,
                metric,
                font_semibold(15.0),
                p.ink,
            );
        }
    }

    #[cfg(feature = "docs-shots")]
    fn shots_active(&self) -> bool {
        self.shots.is_some()
    }
}

/// `1 284`: groups of three separated by a space that cannot break.
pub fn group(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('\u{a0}');
        }
        out.push(digit);
    }
    out
}

fn decimal(lang: Lang) -> &'static str {
    match lang {
        Lang::En => ".",
        _ => ",",
    }
}

/// "10,0 кликов в секунду". Always one decimal: it also keeps the Russian
/// noun in one grammatical form.
fn format_rate(lang: Lang, clicks_per_second: f64) -> String {
    let value = format!("{clicks_per_second:.1}").replace('.', decimal(lang));
    i18n::rate(lang, &value)
}

/// `2,5 с` under a second, then `0:05` and `1:02:03`.
pub fn format_span(lang: Lang, ms: u64) -> String {
    if ms < 1000 {
        let seconds = format!("{:.1}", ms as f64 / 1000.0).replace('.', decimal(lang));
        return format!("{seconds} {}", i18n::unit_second(lang));
    }
    let seconds = (ms + 500) / 1000;
    let (hours, minutes, secs) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

pub fn read_number(text: &str) -> u32 {
    text.trim()
        .parse::<u64>()
        .unwrap_or(0)
        .min(u32::MAX as u64) as u32
}

/// Screen coordinate; negative on monitors left of or above the primary one.
pub fn read_coord(text: &str) -> i32 {
    text.trim().parse::<i32>().unwrap_or(0)
}

impl eframe::App for App {
    /// eframe runs no UI pass while the window is minimized and calls this
    /// instead, so all state that must keep working in the background
    /// (hotkeys, recording pump, playback completion) lives here.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(80));

        // A hidden (e.g. occluded) window is normally not painted; the
        // screenshot mode needs every frame to run.
        #[cfg(feature = "docs-shots")]
        if self.shots_active() {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        }

        self.poll_state();
        let handled = self.handle_hotkeys(ctx);

        let running = self.engine.is_running();
        if running {
            let period = Duration::from_millis(self.interval_ms());
            self.ruler
                .feed_clicks(Instant::now(), self.engine.clicks(), period);
        }
        if self.was_running && !running {
            // The run just ended: the repeat tube keeps showing what was left.
            if let Some(total) = self.run_total {
                self.tube_left =
                    (1.0 - self.engine.clicks() as f32 / total.max(1) as f32).max(0.0);
            }
            ctx.request_repaint();
        }
        self.was_running = running;

        let own_window = self.own_window();
        let minimized = self.hwnd.map(native::is_minimized).unwrap_or(false);
        self.rec.pump(own_window, minimized);
        if self.rec.recording {
            // Recorded events carry their own timestamps, so the ruler shows
            // the take exactly as it happened.
            let total = self.rec.events.len();
            while self.ruler_events < total {
                if let Some(mark) = self.rec.mark(self.ruler_events) {
                    self.ruler.push(mark);
                }
                self.ruler_events += 1;
            }
        }

        let was_playing = self.rec.playing;
        self.rec.poll_playback();
        if was_playing && !self.rec.playing {
            self.restore_if_needed(ctx);
            ctx.request_repaint();
        }

        // A hotkey changes state without an input event reaching the window,
        // so the screen has to be told to redraw.
        if handled {
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if !self.started {
            self.startup(&ctx);
        }
        self.enforce_size(&ctx);

        self.paint_background(&ctx);

        ui.spacing_mut().item_spacing = Vec2::ZERO;
        self.draw_header(&ctx, ui);
        self.draw_ruler(ui);

        let enabled = self.dialog.is_none();
        match self.screen {
            Screen::Main => self.draw_main(&ctx, ui, enabled),
            Screen::Advanced => self.draw_advanced(&ctx, ui, enabled),
        }
        self.draw_footer(ui);

        self.draw_menu(&ctx);
        if let Some(event) = self.draw_dialog(&ctx) {
            self.apply_dialog_event(&ctx, event);
        }

        #[cfg(feature = "docs-shots")]
        self.run_shots(&ctx);

        // The ruler and the count only move while something is live; an idle
        // window is not redrawn at full rate.
        let busy = self.running() || self.is_recording() || self.is_playing();
        let pace = if self.is_playing() {
            16
        } else if busy || self.dialog.is_some() {
            33
        } else {
            80
        };
        ctx.request_repaint_after(Duration::from_millis(pace));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}
