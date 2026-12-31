//! The UPDATES tab (#66), not on the web, which is always current. One page that scrolls, as PROJECT does:
//! - `Version <this>` with `Check now` at its right, and what the check found: the latest version or why it failed;
//! - for a newer release, `Install <version>` (Android) or `Download <version>` (desktop), its progress in the
//!   button, and `Release page`; then what the download did;
//! - `Check for updates automatically`;
//! - `Sound library:`, its own version installed (or `Not installed`) and the newest one this build reads, with
//!   `Download sound library` without one or `Update sound library to <version>` while a newer one is out, and on
//!   Android `Download sounds over mobile data`;
//! - the latest release's notes.
//!
//! The work runs in [`crate::update`], on workers: the tab only shows [`update::status`] and starts it.

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::{MainMenuAction, light_button, scroll};
use crate::content::install::{self, SHIPPED_RELEASE};
use crate::metrics::FontSize;
use crate::settings::Settings;
use crate::ui::UiCtx;
use crate::ui::scroller::Scroller;
use crate::ui::widgets::{Control, ParamMenu, Pill, pill_toggle, text_label as label};
use crate::update::{self, Job, Status};

// Sizes in U.
const LINE_H: f32 = 1.0;
const HEADER_H: f32 = 1.25;
const BUTTON_H: f32 = 1.25;
const BUTTON_W: f32 = 6.0;
const TOGGLE_H: f32 = 1.5;
const GAP: f32 = 0.25;
/// The dividers' alpha (`text`), as PROJECT's.
const DIVIDER_ALPHA: f32 = 0.18;

/// The tab's state: how far it is scrolled.
#[derive(Default)]
pub(super) struct UpdatesTab {
    scroll: f32,
    /// The page's touch and fling ([`scroll`]).
    kinetic: Scroller,
    /// The page's height in the last frame, for the scroll range.
    content_h: f32,
    /// Vexora: whether "Traktir Kopi" is open.
    kopi: bool,
    /// Vexora: how far the QR code is unrolled, 0 to 1 ([`UpdatesTab::unroll`]).
    open: f32,
    /// The scroll positions at both ends of the unrolling, closed then open.
    glide: Option<(f32, f32)>,
    /// Vexora: seconds since the fox peeked into the version card.
    peek: f32,
    /// When the tab was last drawn, to tell that it has just been opened.
    seen: f64,
}

/// The update's button label: `Install` on Android, which installs it, `Download` elsewhere.
#[allow(dead_code)]
const INSTALL: &str = if cfg!(target_os = "android") {
    "Install"
} else {
    "Download"
};

/// What the check found, in a line.
#[allow(dead_code)]
fn found(status: &Status) -> String {
    match (&status.latest, &status.check_failed) {
        _ if status.checking => "Checking for updates...".into(),
        (_, Some(why)) => format!("Could not check for updates. {why}"),
        (Some(latest), _) if latest.newer() => {
            format!("Version {} is available.", latest.version())
        }
        (Some(_), _) => "This is the latest version.".into(),
        (None, _) => "Not checked yet.".into(),
    }
}

/// The sound library's state, in a line, and the label of the button that fetches it, where one shows: `Download
/// sound library` without one (or with one cut short), `Update sound library to <version>` while a newer one this
/// build reads is out ([`update::sounds_wanted`]); none while the installed one is the newest, or one is downloading.
fn sounds(status: &Status) -> (String, Option<String>) {
    let bundle = crate::content::factory().bundle.as_deref();
    let installed = bundle.map(|b| b.index.release.as_str());
    let newest = (status.sounds_latest.clone()).unwrap_or_else(|| SHIPPED_RELEASE.trim().into());
    let download = "Download sound library".to_owned();
    let button = match installed {
        None => Some(download),
        Some(v) if install::older(v, &newest) => Some(format!("Update sound library to {newest}")),
        Some(_) if install::needed(bundle) => Some(download),
        Some(_) => None,
    };
    let mb = |bytes: u64| bytes.div_ceil(1_000_000);
    let line = match &status.sounds {
        Job::Running(..) if status.waiting_for_wifi => "Waiting for Wi-Fi to download it.".into(),
        Job::Running(done, total) if status.copying_sounds => {
            format!(
                "Copying the app's own sounds {}.",
                Job::percent(*done, *total)
            )
        }
        Job::Running(done, total) => {
            let percent = Job::percent(*done, *total);
            format!(
                "Downloading {percent} ({} of {} MB).",
                mb(*done),
                mb(*total)
            )
        }
        Job::Done(done) => done.clone(),
        Job::Failed(why) => format!("Could not download it. {why}"),
        Job::Idle => match installed {
            None => format!("Not installed. Version {newest} is available."),
            Some(v) if install::older(v, &newest) => {
                format!("Version {v} is installed. Version {newest} is available.")
            }
            Some(v) if button.is_some() => format!("Version {v} is incomplete."),
            Some(v) if status.sounds_latest.is_some() => format!("Version {v}, the newest."),
            Some(v) => format!("Version {v}."),
        },
    };
    let idle = matches!(status.sounds, Job::Idle | Job::Failed(_));
    (line, button.filter(|_| idle && install::dir().is_some()))
}

/// Release notes as text: Markdown's heading marks and carriage returns gone.
#[allow(dead_code)]
fn notes(body: &str) -> String {
    let lines = body
        .lines()
        .map(|line| line.trim_start_matches('#').trim_start());
    lines.collect::<Vec<_>>().join("\n").trim().to_owned()
}

/// Vexora: how long the QR code takes to unroll.
const UNROLL_SECS: f32 = 0.4;

/// Slow at both ends, quick in the middle.
fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Vexora: a steaming cup of coffee filling the square `at`, drawn since the fonts have no such sign.
fn coffee(ui: &Ui, at: Rect, color: Color32) {
    let p = |x: f32, y: f32| at.min + vec2(x * at.width(), y * at.height());
    let line = Stroke::new(at.width() * 0.09, color);
    let painter = ui.painter();
    let body = Rect::from_min_max(p(0.08, 0.42), p(0.72, 0.86));
    let round = CornerRadius {
        nw: 0,
        ne: 0,
        sw: (at.width() * 0.22) as u8,
        se: (at.width() * 0.22) as u8,
    };
    painter.rect_filled(body, round, color);
    // The handle, then the saucer.
    painter.add(Shape::line(
        vec![p(0.70, 0.49), p(0.90, 0.52), p(0.90, 0.66), p(0.68, 0.73)],
        line,
    ));
    painter.line_segment([p(0.02, 0.96), p(0.80, 0.96)], line);
    for x in [0.24, 0.44, 0.60] {
        let steam = vec![
            p(x, 0.30),
            p(x + 0.07, 0.20),
            p(x - 0.01, 0.10),
            p(x + 0.05, 0.0),
        ];
        painter.add(Shape::line(steam, line));
    }
}

impl UpdatesTab {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        cx: &UiCtx,
        area: Rect,
        settings: &mut Settings,
    ) -> Option<MainMenuAction> {
        let m = cx.m;
        let text = cx.theme.colors.text.to_color32();
        let id = Id::new("main_menu_updates");
        let status = update::status();
        if status.checking || status.update.running() || status.sounds.running() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        // Vexora: the QR code unrolls and rolls up over a third of a second, the page moving with it.
        let side = m.u(10.0).min(area.width());
        let full = m.u(LINE_H) + side;
        let goal = if self.kopi { 1.0 } else { 0.0 };
        if self.open != goal {
            // A slow frame moves the animation no further than a normal one, so it never jumps.
            let (down, dt) = ui.input(|i| (i.pointer.any_down(), i.stable_dt.min(1.0 / 30.0)));
            let before = ease(self.open);
            let step = dt / UNROLL_SECS;
            self.open = if self.kopi {
                (self.open + step).min(1.0)
            } else {
                (self.open - step).max(0.0)
            };
            let now = ease(self.open);
            self.content_h += full * (now - before);
            // A finger on the page takes the scrolling over.
            if down {
                self.glide = None;
            } else if let Some((closed, opened)) = self.glide {
                self.scroll = closed + (opened - closed) * now;
            }
            ui.ctx().request_repaint();
        }
        // Decoded ahead of the tap, on a thread of its own, so the first opening does not stall.
        crate::ui::fox_dance::prefetch(ui.ctx(), "qris", include_bytes!("qris.png"));
        let offset = scroll(
            ui,
            id.with("scroll"),
            m.u(1.0),
            &mut self.kinetic,
            area,
            self.content_h,
            &mut self.scroll,
        );
        let outer_clip = ui.clip_rect();
        ui.set_clip_rect(outer_clip.intersect(area));
        let top = area.top() - offset;
        let mut y = top;
        let mut band = |h: f32| {
            let r = Rect::from_x_y_ranges(area.x_range(), y..=y + h);
            y += h;
            r
        };
        let line = |ui: &Ui, rect: Rect, s: &str, font| {
            label(ui, cx, rect, s, font, Align2::LEFT_CENTER, text);
        };
        let divider = |ui: &Ui, rect: Rect| {
            let y = m.floor_px(rect.center().y);
            let rule = Rect::from_x_y_ranges(rect.x_range(), y..=y + 1.0 / m.ppp());
            (ui.painter()).rect_filled(rule, 0.0, text.gamma_multiply(DIVIDER_ALPHA));
        };
        // A toggle of `on`, its label right of its pill.
        let toggle = |ui: &mut Ui, rect: Rect, name: &str, on: &mut bool| {
            let c = Control {
                menu: ParamMenu::Unbound,
                label_font: FontSize::Pt10,
                ..Control::new(id.with(name), rect, name, text, 0.0)
            };
            let pill = Pill {
                label_right: true,
                ..Pill::default()
            };
            let mut v = if *on { 1.0 } else { 0.0 };
            let changed = pill_toggle(ui, cx, &c, pill, &mut v, |_| String::new()).changed();
            if changed {
                *on = v >= 0.5;
            }
        };
        let button_w = m.u(BUTTON_W).min((area.width() - m.u(GAP)) / 2.0);

        // Vexora: what this build holds, in place of the app's update check.
        let accent = Color32::from_rgb(255, 138, 61);
        let faint = text.gamma_multiply(0.65);
        let fill = text.gamma_multiply(0.07);
        let pad = m.u(GAP);
        let put = |ui: &Ui, rect: Rect, s: &str, font, color| {
            label(ui, cx, rect, s, font, Align2::LEFT_CENTER, color);
        };

        let soft = m.u(GAP);
        let top_left = |ui: &Ui, rect: Rect, s: &str, font, color| {
            label(ui, cx, rect, s, font, Align2::LEFT_CENTER, color);
        };

        band(pad);
        let hero = band(m.u(3.25)).shrink2(vec2(pad, 0.0));
        ui.painter()
            .rect_filled(hero, soft, Color32::from_rgb(88, 54, 36));
        let inner = hero.shrink2(vec2(pad * 2.0, pad));
        let line_at = |from: f32, h: f32| {
            Rect::from_x_y_ranges(inner.x_range(), inner.top() + from..=inner.top() + from + h)
        };
        let cream = Color32::from_rgb(244, 240, 236);
        let version = format!("Versi {}", super::version());
        top_left(ui, line_at(0.0, m.u(1.25)), &version, FontSize::Pt18, cream);
        let release = "New Build Release \u{b7} Vexora Studio";
        top_left(
            ui,
            line_at(m.u(1.25), m.u(0.75)),
            release,
            FontSize::Pt10,
            accent,
        );
        let motto = "Buat lagu, lalu joget bareng si rubah.";
        let motto_color = cream.gamma_multiply(0.75);
        top_left(
            ui,
            line_at(m.u(2.0), m.u(0.75)),
            motto,
            FontSize::Pt8,
            motto_color,
        );
        if let Some(fox) = crate::ui::fox_dance::hero_picture(ui.ctx()) {
            // It slides in from the right each time the tab is opened, then stays, bobbing.
            let now = ui.input(|i| i.time);
            if now - self.seen > 0.3 {
                self.peek = 0.0;
            }
            self.seen = now;
            self.peek += ui.input(|i| i.stable_dt.min(1.0 / 30.0));
            let slide = ease((self.peek / 0.6).min(1.0));
            let beat = (self.peek * std::f32::consts::TAU).sin();
            let h = hero.height() * 1.45;
            let size = vec2(h * 296.0 / 310.0, h);
            let at = Rect::from_min_size(
                pos2(
                    hero.right() - size.x * 0.9 + size.x * (1.0 - slide),
                    hero.top() + pad * 0.8 + beat * h * 0.02,
                ),
                size,
            );
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let mut mesh = egui::Mesh::with_texture(fox.id());
            mesh.add_rect_with_uv(at, uv, Color32::WHITE);
            let turn = egui::emath::Rot2::from_angle(-0.3 + beat * 0.05);
            mesh.rotate(turn, at.center());
            ui.painter().with_clip_rect(hero).add(Shape::mesh(mesh));
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }

        // Two counts of the sound library and one of the dances.
        let (programs, packs) = match crate::content::factory().bundle.as_deref() {
            Some(bundle) => {
                let all = bundle.index.entries.len();
                let programs = (bundle.index.entries.iter())
                    .filter(|e| e.kind == crate::content::bundle::Kind::Program)
                    .count();
                (programs.to_string(), (all - programs).to_string())
            }
            None => ("-".to_owned(), "-".to_owned()),
        };
        band(soft);
        let row = band(m.u(1.75)).shrink2(vec2(pad, 0.0));
        let third = (row.width() - soft * 2.0) / 3.0;
        let dances = crate::ui::fox_dance::dance_count().to_string();
        let counts = [
            (programs, "Instrumen"),
            (packs, "Paket sampel"),
            (dances, "Gaya joget"),
        ];
        for (i, (number, name)) in counts.into_iter().enumerate() {
            let at = Rect::from_min_size(
                row.min + vec2(i as f32 * (third + soft), 0.0),
                vec2(third, row.height()),
            );
            ui.painter().rect_filled(at, soft, fill);
            let inner = at.shrink2(vec2(pad, soft / 2.0));
            let (upper, lower) = inner.split_top_bottom_at_fraction(0.6);
            label(
                ui,
                cx,
                upper,
                &number,
                FontSize::Pt18,
                Align2::CENTER_CENTER,
                accent,
            );
            label(
                ui,
                cx,
                lower,
                name,
                FontSize::Pt8,
                Align2::CENTER_CENTER,
                faint,
            );
        }

        band(soft);
        top_left(
            ui,
            band(m.u(HEADER_H)).shrink2(vec2(pad, 0.0)),
            "FITUR UTAMA",
            FontSize::Pt10,
            accent,
        );
        let features = [
            ("Piano Roll", "Edit nada, rekam MIDI", false),
            ("Drums & Audio", "Audio Clip, rekam audio", false),
            ("Fox Rompler", "8 preset, siap pakai", false),
            ("Efek", "Reverb, Delay, EQ", false),
            ("Ekspor", "WAV, MP3, FLAC, OGG, MIDI", false),
            ("Fox Dance", "Rubah joget ikut BPM", true),
        ];
        for pair in features.chunks(2) {
            let row = band(m.u(1.75)).shrink2(vec2(pad, 0.0));
            let half = (row.width() - soft) / 2.0;
            for (i, &(name, about, new)) in pair.iter().enumerate() {
                let at = Rect::from_min_size(
                    row.min + vec2(i as f32 * (half + soft), 0.0),
                    vec2(half, row.height()),
                );
                ui.painter().rect_filled(at, soft, fill);
                let bar = Rect::from_min_size(
                    at.min + vec2(soft, soft),
                    vec2(soft / 2.0, at.height() - soft * 2.0),
                );
                ui.painter().rect_filled(bar, soft / 4.0, accent);
                // Long names and lines are cut at the card's edge.
                let clip = ui.clip_rect();
                ui.set_clip_rect(clip.intersect(at));
                let inner = at.shrink2(vec2(soft, soft / 2.0));
                let inner = Rect::from_min_max(pos2(bar.right() + soft, inner.top()), inner.max);
                let (upper, lower) = inner.split_top_bottom_at_fraction(0.52);
                top_left(ui, upper, name, FontSize::Pt10, text);
                top_left(ui, lower, about, FontSize::Pt8, faint);
                if new {
                    let badge = Rect::from_min_size(
                        pos2(at.right() - m.u(1.5) - soft, at.top() + soft),
                        vec2(m.u(1.5), m.u(0.6)),
                    );
                    ui.painter()
                        .rect_filled(badge, badge.height() / 2.0, accent);
                    let dark = Color32::from_rgb(43, 22, 6);
                    label(
                        ui,
                        cx,
                        badge,
                        "BARU",
                        FontSize::Pt8,
                        Align2::CENTER_CENTER,
                        dark,
                    );
                }
                ui.set_clip_rect(clip);
            }
            band(soft);
        }

        // The sound library.
        divider(ui, band(m.u(GAP * 2.0)));
        line(ui, band(m.u(HEADER_H)), "Sound library:", FontSize::Pt12);
        let (state, button) = sounds(&status);
        line(ui, band(m.u(LINE_H)), &state, FontSize::Pt10);
        if let Some(label) = button {
            band(m.u(GAP));
            let row = band(m.u(BUTTON_H));
            let at = Rect::from_x_y_ranges(row.left()..=row.left() + button_w, row.y_range());
            if light_button(ui, cx, id.with("sounds"), at, &label, true) {
                update::download_sounds();
            }
        }
        if cfg!(target_os = "android") {
            band(m.u(GAP));
            let row = band(m.u(TOGGLE_H));
            let name = "Download sounds over mobile data";
            toggle(ui, row, name, &mut settings.sounds_mobile_data);
        }

        divider(ui, band(m.u(GAP * 2.0)));
        for (s, font, color) in [
            ("DEVELOPED & DESIGNED BY", FontSize::Pt10, faint),
            ("PAIJHO STUDIO", FontSize::Pt12, text),
            ("INDEPENDENT SOFTWARE DEVELOPMENT", FontSize::Pt10, faint),
        ] {
            put(ui, band(m.u(HEADER_H)), s, font, color);
        }

        band(pad);
        let at = band(m.u(BUTTON_H));
        ui.painter().rect_filled(at, pad / 2.0, accent);
        let dark = Color32::from_rgb(43, 22, 6);
        // Vexora: a cup of coffee left of the words, the two centred together.
        let width = ui
            .painter()
            .layout_no_wrap("Traktir Kopi".to_owned(), m.font_id(FontSize::Pt10), dark)
            .size()
            .x;
        let icon = m.u(0.6);
        let left = at.center().x - (icon + soft + width) / 2.0;
        let cup = Rect::from_center_size(pos2(left + icon / 2.0, at.center().y), vec2(icon, icon));
        coffee(ui, cup, dark);
        let words = Rect::from_x_y_ranges(left + icon + soft..=at.right(), at.y_range());
        label(
            ui,
            cx,
            words,
            "Traktir Kopi",
            FontSize::Pt10,
            Align2::LEFT_CENTER,
            dark,
        );
        if ui.interact(at, id.with("kopi"), Sense::click()).clicked() {
            self.kopi = !self.kopi;
            // The page's height with the code rolled up: the button's end and the gap below it.
            let closed = at.bottom() - top + m.u(GAP);
            let end = |open: f32| (closed + full * open - area.height()).max(0.0);
            let shown = ease(self.open);
            self.glide = Some(if self.kopi {
                // From here to the end of the page, the line through where the page is now.
                let opened = end(1.0);
                let from = (self.scroll - opened * shown) / (1.0 - shown).max(0.001);
                (from.min(opened), opened)
            } else {
                let to = self.scroll.min(end(0.0));
                let from = to + (self.scroll - to) / shown.max(0.001);
                (to, from)
            });
            ui.ctx().request_repaint();
        }
        if self.open > 0.0 {
            // The part unrolled so far, drawn at full size and cut off at its lower edge.
            let part = band(full * ease(self.open));
            let clip = ui.clip_rect();
            ui.set_clip_rect(clip.intersect(part));
            let words = Rect::from_min_size(part.min, vec2(part.width(), m.u(LINE_H)));
            let thanks = "Scan QRIS \u{b7} PAIJHO PRESENT. Terima kasih!";
            label(
                ui,
                cx,
                words,
                thanks,
                FontSize::Pt10,
                Align2::LEFT_CENTER,
                faint,
            );
            let at = Rect::from_min_size(
                pos2(part.center().x - side / 2.0, words.bottom()),
                vec2(side, side),
            );
            let png = include_bytes!("qris.png");
            if let Some(qr) = crate::ui::fox_dance::picture(ui.ctx(), "qris", png) {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter().image(qr.id(), at, uv, Color32::WHITE);
            }
            ui.set_clip_rect(clip);
        }
        band(m.u(GAP));
        self.content_h = y - top;
        ui.set_clip_rect(outer_clip);
        None
    }
}
