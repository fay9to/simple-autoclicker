//! Popup menus, their items and the actions behind them.

use eframe::egui::{pos2, Context, Id, Rect};

use crate::dialogs::Dialog;
use crate::i18n::{self, Key, Lang};
use crate::settings::AppTheme;
use crate::widgets::{self, MenuItem};

use super::{App, Menu};

impl App {
    pub(super) fn toggle_menu(&mut self, menu: Menu) {
        let same = matches!(
            (&self.menu, &menu),
            (Some(Menu::Theme(_)), Menu::Theme(_))
                | (Some(Menu::Language(_)), Menu::Language(_))
                | (Some(Menu::More(_)), Menu::More(_))
        );
        self.menu = if same { None } else { Some(menu) };
    }

    pub(super) fn draw_menu(&mut self, ctx: &Context) {
        let Some(menu) = self.menu else {
            return;
        };
        let palette = self.palette;

        let (anchor, items, width, id): (_, Vec<MenuItem>, _, &str) = match menu {
            Menu::Theme(anchor) => (
                anchor,
                vec![
                    MenuItem::check(self.tr(Key::ThemeSystem), self.settings.theme == AppTheme::System),
                    MenuItem::check(self.tr(Key::ThemeLight), self.settings.theme == AppTheme::Light),
                    MenuItem::check(self.tr(Key::ThemeDark), self.settings.theme == AppTheme::Dark),
                ],
                176.0,
                "menu-theme",
            ),
            Menu::Language(anchor) => (
                anchor,
                Lang::ALL
                    .iter()
                    .map(|lang| MenuItem::check(lang.native(), self.lang == *lang))
                    .collect(),
                184.0,
                "menu-language",
            ),
            Menu::More(anchor) => (
                anchor,
                vec![
                    MenuItem::action(self.tr(Key::ClearRecording)),
                    MenuItem::separator(),
                    MenuItem::action(self.tr(Key::Settings)),
                    MenuItem::action(self.tr(Key::Hotkeys)),
                    MenuItem::separator(),
                    MenuItem::action(self.tr(Key::HowToRecord)),
                    MenuItem::action(self.tr(Key::About)),
                ],
                268.0,
                "menu-more",
            ),
        };

        // The menu stays inside the side margins, but may use the full height.
        let bounds = Rect::from_min_max(
            pos2(super::MARGIN, 0.0),
            pos2(super::WINDOW_WIDTH - super::MARGIN, super::WINDOW_HEIGHT),
        );
        let popup = widgets::menu_rect(anchor, &items, width, bounds);
        let clicked = widgets::popup_menu(ctx, Id::unique(id), popup, &items, &palette);

        // A press anywhere else closes the menu; the press that opened it
        // ended before this frame.
        let outside = ctx.input(|i| {
            i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|at| !popup.contains(at) && !anchor.contains(at))
        });
        if outside || ctx.input(|i| i.key_pressed(eframe::egui::Key::Escape)) {
            self.menu = None;
            return;
        }

        let Some(index) = clicked else {
            return;
        };

        match menu {
            Menu::Theme(_) => {
                let mode = match index {
                    1 => AppTheme::Light,
                    2 => AppTheme::Dark,
                    _ => AppTheme::System,
                };
                self.set_theme(ctx, mode);
            }
            Menu::Language(_) => {
                if let Some(lang) = Lang::ALL.get(index) {
                    self.set_language(*lang);
                }
            }
            Menu::More(_) => match index {
                0 => {
                    if !self.rec.recording && !self.rec.playing {
                        self.rec.events.clear();
                    }
                }
                2 => self.open_dialog(
                    ctx,
                    Dialog::AdvSettings {
                        minimize_play: self.settings.minimize_when_playing,
                        minimize_record: self.settings.minimize_when_recording,
                    },
                ),
                3 => self.open_advanced_hotkeys(ctx),
                5 => self.open_dialog(
                    ctx,
                    Dialog::Info {
                        text: self.tr(Key::HowToText).to_string(),
                        warning: false,
                    },
                ),
                6 => self.open_dialog(
                    ctx,
                    Dialog::Info {
                        text: i18n::about_text(self.lang),
                        warning: false,
                    },
                ),
                _ => {}
            },
        }

        self.menu = None;
    }

    fn open_advanced_hotkeys(&mut self, ctx: &Context) {
        self.open_dialog(
            ctx,
            Dialog::AdvHotkeys {
                play: self.settings.playback_hotkey,
                record: self.settings.record_hotkey,
                active: 0,
            },
        );
    }
}
