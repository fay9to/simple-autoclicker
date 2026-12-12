# Product

<!-- impeccable:product-schema 1 -->

## Platform

windows-desktop. A native Win32 window built with Rust and egui/eframe 0.37. None of the schema's four values (`web`, `ios`, `android`, `adaptive`) describes it.

## Stack

Answered by the codebase: Rust (edition 2021), `eframe` 0.37 with the `windows` crate 0.62, `winres` for the icon and version resource. All UI is painted by hand in egui; there are no platform widgets and no layout files.

## Users

No single primary user (confirmed by the owner, 2026-12-12). The tool is made "for everyone a little": people who need the same mouse click repeated, for mixed reasons. Inferred from the feature list, not confirmed: gamers grinding, developers and QA repeating a sequence, and office or site work that needs one button pressed many times.

## Product Purpose

Click a mouse button on an interval so a person does not have to, and replay a recorded sequence of clicks and movement with its original timing. Success is a clicker that starts in seconds and then stays out of the way.

## Positioning

One small executable, no installer, no background service, no administrator rights, with record and playback built in. The README states this; no benchmark or comparison backs "fast" and "lightweight".

## Operating Context

Runs on Windows 10 and 11 (64-bit) next to whatever the person is clicking in: a game, a browser, a tool under test. It is driven mostly by global hotkeys while another window has focus, so it is often used peripherally, half-watched or minimized. Elevated windows ignore its synthetic clicks.

## Capabilities and Constraints

Confirmed by the owner and the code:

- Click interval in hours, minutes, seconds and milliseconds.
- Left, right or middle button; single or double click.
- A fixed number of clicks or repeat until stopped; at the current cursor position or a pinned screen point.
- Global hotkeys for start/stop (F6 by default), playback and recording, each reassignable.
- Record and playback of clicks and mouse movement; a recording lives in memory only.
- System, light and dark themes. English, Russian, Spanish and German.
- Settings in `%LOCALAPPDATA%\SimpleAutoClicker\settings.ini`. MIT license.
- The window is a compact fixed panel, 480×640, and stays that size.

Not decided: keyboard and wheel recording, saving recordings to a file, a start delay.

## Brand Commitments

- The name "Simple Auto Clicker" and the executable name `SimpleAutoClicker.exe`.
- Translucency and lightness are part of the product's character (confirmed by the owner): the window lets the desktop through and feels weightless.
- The purple-blue accent of the current build is not binding. Everything else in the current look may be replaced.
- Copy speaks plainly to the person using it, in their language.

## Evidence on Hand

- `docs/main-dark.png`, `docs/main-light.png`, `docs/language-menu.png`, `docs/advanced.png`, `docs/hotkey-dialog.png`: the current build in Russian.
- `src/app/shots.rs`: a feature-gated mode that renders those images deterministically.
- No user counts, reviews, benchmarks or testimonials exist. None may be invented.

## Product Principles

1. Start in seconds: the interval and the Start button are visible without navigating.
2. Stay out of the way: global hotkeys, a calm surface, motion only when it reports state.
3. One small window: everything fits 480×640 in all four languages.
4. Look light: the window lets the desktop through.

## Accessibility & Inclusion

Inferred from the feature list, not from a stated requirement: the interface follows the Windows light or dark preference, and should respect the Windows "show animations" setting. Body text must keep a 4.5:1 contrast over whatever shows through the window.
