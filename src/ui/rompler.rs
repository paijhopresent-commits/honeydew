//! Fox Rompler: a panel over a SoundFont Player channel. The background is a finished picture; knobs, lights,
//! lists and keys are drawn over it, in the rack card (no keyboard) and full screen.
use std::collections::BTreeMap;

use eframe::egui::{self, Align2, Color32, FontId, Id, Order, Rect, Sense, Shape, Stroke, TextureHandle, Ui, pos2, vec2};

/// A channel whose name starts with this shows the Rompler.
pub const NAME: &str = "Fox Rompler";
/// Its earlier name, which channels in saved songs still carry.
pub const OLD_NAME: &str = "Vexora Rompler";
/// The picture's size in the points everything here is placed in; `TOP` is its height without the keyboard.
const W: f32 = 2576.0;
const H: f32 = 1449.0;
const TOP: f32 = 1110.0;

/// (category, [(sample name, General MIDI program)]).
const BANKS: [(&str, &[(&str, u16)]); 8] = [
    ("Piano", &[("Fox Grand", 0), ("Fox Bright Piano", 1), ("Fox Stage Piano", 2), ("Fox E-Piano", 4)]),
    ("Lead", &[("Fox Square Lead", 80), ("Fox Saw Lead", 81), ("Fox Calliope", 82), ("Fox Chiff", 83), ("Fox Charang", 84), ("Fox Voice Lead", 85), ("Fox Fifths", 86), ("Fox Bass Lead", 87)]),
    ("Pad", &[("Fox New Age", 88), ("Fox Warm Pad", 89), ("Fox Polysynth", 90), ("Fox Choir Pad", 91)]),
    ("Bass", &[("Fox Finger Bass", 33), ("Fox Pick Bass", 34), ("Fox Synth Bass 1", 38), ("Fox Synth Bass 2", 39)]),
    ("Pluck", &[("Fox Pizzicato", 45), ("Fox Harp", 46), ("Fox Sitar", 104), ("Fox Koto", 107)]),
    ("Strings", &[("Fox Strings", 48), ("Fox Slow Strings", 49), ("Fox Synth Strings", 50), ("Fox Violin", 40)]),
    ("Brass", &[("Fox Trumpet", 56), ("Fox Trombone", 57), ("Fox Brass Section", 61), ("Fox Synth Brass", 62)]),
    ("Guitar", &[("Fox Nylon", 24), ("Fox Steel", 25), ("Fox Jazz Guitar", 26), ("Fox Clean Guitar", 27)]),
];

/// The knobs, in this order: Cutoff, Volume, Delay, Attack, Release, Reverb.
const KNOBS: [(f32, f32); 6] = [(321.0, 178.0), (321.0, 470.0), (321.0, 762.0), (2254.0, 178.0), (2254.0, 470.0), (2254.0, 762.0)];

pub enum Event {
    Pick(u16),
    On(u8, f32),
    Off(u8),
    Knob(usize, f32),
    Light(usize),
    Bend(f32),
    Wheel(f32),
}

pub struct Rompler {
    /// Full screen is open.
    pub open: bool,
    /// The channel whose empty player was last given its first sound.
    pub started: Option<usize>,
    /// The rack card shows this picture while the selected channel is a Rompler.
    pub picture: Option<TextureHandle>,
    /// What the knobs and their lights show, from the song, each frame.
    pub knobs: [f32; 6],
    pub lights: [bool; 6],
    /// The channel's output peaks, left and right (1 is 0 dBFS).
    pub levels: [f32; 2],
    pub events: Vec<Event>,
    category: usize,
    sample: usize,
    keys_hidden: bool,
    octave: i32,
    transpose: i32,
    mono: bool,
    bend_on: bool,
    velocity_on: bool,
    bend: f32,
    wheel: f32,
    /// The notes this panel holds down.
    held: Vec<u8>,
    fingers: BTreeMap<u64, egui::Pos2>,
    texture: Option<TextureHandle>,
    /// The saved panel has been put back.
    pub restored: bool,
}

impl Default for Rompler {
    fn default() -> Self {
        Self {
            open: false, started: None, picture: None, knobs: [0.5; 6], lights: [false; 6], levels: [0.0; 2], events: Vec::new(),
            category: 0, sample: usize::MAX, keys_hidden: false, octave: 0, transpose: 0, mono: false,
            bend_on: true, velocity_on: true, bend: 0.5, wheel: 0.0, held: Vec::new(), fingers: BTreeMap::new(),
            texture: None, restored: false,
        }
    }
}

impl std::fmt::Debug for Rompler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Rompler")
    }
}

impl Rompler {
    /// What the settings keep, in [`crate::settings::Settings::rompler_panel`]'s order.
    pub fn state(&self) -> [i8; 8] {
        let sample = if self.sample == usize::MAX { -1 } else { self.sample as i8 };
        [self.category as i8, sample, self.keys_hidden as i8, self.octave as i8, self.transpose as i8,
            self.mono as i8, self.bend_on as i8, self.velocity_on as i8]
    }

    /// Puts a kept panel back; values out of range are brought inside.
    pub fn restore(&mut self, s: [i8; 8]) {
        self.category = (s[0].max(0) as usize).min(BANKS.len() - 1);
        self.sample = if s[1] >= 0 && (s[1] as usize) < BANKS[self.category].1.len() { s[1] as usize } else { usize::MAX };
        self.keys_hidden = s[2] != 0;
        self.octave = i32::from(s[3]).clamp(-2, 2);
        self.transpose = i32::from(s[4]).clamp(-12, 12);
        self.mono = s[5] != 0;
        self.bend_on = s[6] != 0;
        self.velocity_on = s[7] != 0;
        self.restored = true;
    }

    /// The picture, decoded on first use.
    pub fn texture(&mut self, ctx: &egui::Context) -> Option<TextureHandle> {
        if self.texture.is_none() {
            let icon = eframe::icon_data::from_png_bytes(include_bytes!("rompler.png")).ok()?;
            let size = [icon.width as usize, icon.height as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
            self.texture = Some(ctx.load_texture("rompler", image, egui::TextureOptions::LINEAR));
        }
        self.texture.clone()
    }

    /// Full screen, and lets go of the notes once nothing holds them.
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            self.play(Vec::new(), 0.8);
            return;
        }
        let screen = ctx.content_rect();
        egui::Area::new(Id::new("rompler"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                // Takes every press, so nothing under the panel is touched.
                ui.allocate_rect(screen, Sense::click_and_drag());
                ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
                let h = if self.keys_hidden { TOP } else { H };
                let u = (screen.width() / W).min(screen.height() / h);
                self.view(ui, Rect::from_center_size(screen.center(), vec2(W, h) * u), true);
            });
    }

    /// The height of the rack card's picture for its width.
    pub fn card_height(width: f32) -> f32 {
        width * TOP / W
    }

    /// The panel in `r`: with the keyboard when `full` and not hidden.
    pub fn view(&mut self, ui: &mut Ui, r: Rect, full: bool) {
        let Some(texture) = self.picture.clone().or_else(|| self.texture.clone()) else {
            return;
        };
        let keys_shown = full && !self.keys_hidden;
        let h = if keys_shown { H } else { TOP };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, h / H));
        ui.painter().image(texture.id(), r, uv, Color32::WHITE);
        let u = r.width() / W;
        let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
        let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_center_size(at(x, y), vec2(w, h) * u);
        let orange = Color32::from_rgb(242, 163, 80);
        let dark = Color32::from_rgb(38, 38, 40);
        let base = ui.id().with(("rompler", full));
        let tap = |ui: &mut Ui, id: u32, rect: Rect| ui.interact(rect, base.with(id), Sense::click()).clicked();
        let light = |ui: &Ui, x: f32, y: f32, on: bool| {
            let color = if on { Color32::from_rgb(255, 90, 60) } else { Color32::from_rgb(60, 34, 30) };
            ui.painter().circle_filled(at(x, y), 15.0 * u, color);
        };

        // Knobs and the lights under them.
        for (i, &(x, y)) in KNOBS.iter().enumerate() {
            let knob = ui.interact(area(x, y, 170.0, 170.0), base.with(100 + i), Sense::drag());
            if knob.dragged() {
                self.knobs[i] = (self.knobs[i] - knob.drag_delta().y / 150.0).clamp(0.0, 1.0);
                self.events.push(Event::Knob(i, self.knobs[i]));
            }
            let v = self.knobs[i];
            let point = |turn: f32, radius: f32| {
                let a = (135.0 + 270.0 * turn).to_radians();
                at(x, y) + vec2(a.cos(), a.sin()) * radius * u
            };
            let arc = |to: f32| (0..=24).map(|s| point(to * s as f32 / 24.0, 68.0)).collect::<Vec<_>>();
            ui.painter().circle_filled(at(x, y), 74.0 * u, Color32::from_rgb(28, 28, 30));
            ui.painter().add(Shape::line(arc(1.0), Stroke::new(10.0 * u, Color32::from_gray(75))));
            ui.painter().add(Shape::line(arc(v), Stroke::new(10.0 * u, orange)));
            ui.painter().circle_filled(at(x, y), 52.0 * u, dark);
            ui.painter().line_segment([point(v, 14.0), point(v, 44.0)], Stroke::new(9.0 * u, Color32::WHITE));
            let led = if i < 3 { 246.0 } else { 2179.0 };
            light(ui, led, y + 114.0, self.lights[i]);
            if tap(ui, 200 + i as u32, area(led + 45.0, y + 114.0, 160.0, 80.0)) {
                self.events.push(Event::Light(i));
            }
        }

        // The lists; larger letters in the rack card.
        let letters = if full { 34.0 } else { 42.0 };
        let row = |ui: &mut Ui, id: u32, rect: Rect, text: &str, on: bool| {
            if on {
                ui.painter().rect_filled(rect, 14.0 * u, orange);
            }
            let color = if on { Color32::BLACK } else { Color32::from_gray(235) };
            let from = pos2(rect.left() + 22.0 * u, rect.center().y);
            ui.painter().text(from, Align2::LEFT_CENTER, text, FontId::proportional(letters * u), color);
            tap(ui, id, rect)
        };
        for (i, (name, _)) in BANKS.iter().enumerate() {
            let rect = Rect::from_min_max(at(618.0, 388.0 + 58.0 * i as f32), at(918.0, 443.0 + 58.0 * i as f32));
            if row(ui, 300 + i as u32, rect, name, i == self.category) {
                self.category = i;
                self.sample = usize::MAX;
            }
        }
        for (i, (name, program)) in BANKS[self.category].1.iter().enumerate() {
            let rect = Rect::from_min_max(at(985.0, 388.0 + 58.0 * i as f32), at(1957.0, 443.0 + 58.0 * i as f32));
            if row(ui, 320 + i as u32, rect, &format!("{:02}  {name}", i + 1), i == self.sample) {
                self.sample = i;
                self.events.push(Event::Pick(*program));
            }
        }

        // The L / R meter, over the picture's: 24 lamps for -48 to 0 dB, the last four red.
        ui.painter().rect_filled(Rect::from_min_max(at(1112.0, 990.0), at(1562.0, 1063.0)), 0.0, Color32::from_rgb(16, 14, 12));
        for (level, y) in self.levels.into_iter().zip([1008.0, 1044.0]) {
            let filled = ((20.0 * level.max(1e-6).log10() + 48.0) / 48.0).clamp(0.0, 1.0) * 24.0;
            for i in 0..24 {
                let color = if i >= 20 { Color32::from_rgb(255, 80, 55) } else { orange };
                let color = if (i as f32) < filled { color } else { color.gamma_multiply(0.18) };
                ui.painter().rect_filled(area(1127.0 + 18.3 * i as f32, y, 11.0, 26.0), 1.0 * u, color);
            }
        }

        // The middle row of buttons.
        let y = 1030.0;
        let dot = |ui: &Ui, x: f32, on: bool| {
            let color = if on { orange } else { Color32::from_gray(55) };
            ui.painter().rect_filled(area(x, y - 12.0, 46.0, 12.0), 4.0 * u, color);
        };
        dot(ui, 272.0, !self.keys_hidden);
        dot(ui, 735.0, false);
        dot(ui, 944.0, !self.mono);
        dot(ui, 2180.0, self.bend_on);
        light(ui, 1987.0, y, self.mono);
        light(ui, 2050.0, y, !self.mono);
        light(ui, 2316.0, y, self.velocity_on);
        if tap(ui, 400, area(272.0, y, 150.0, 120.0)) {
            self.keys_hidden = !self.keys_hidden;
        }
        if tap(ui, 401, area(944.0, y, 150.0, 120.0)) | tap(ui, 402, area(2018.0, y, 140.0, 120.0)) {
            self.mono = !self.mono;
        }
        if tap(ui, 403, area(2180.0, y, 150.0, 120.0)) {
            self.bend_on = !self.bend_on;
        }
        if tap(ui, 404, area(2316.0, y, 120.0, 120.0)) {
            self.velocity_on = !self.velocity_on;
        }
        for (id, x, step, octave) in [(410, 480.0, -1, true), (411, 576.0, 1, true), (412, 1695.0, -1, false), (413, 1792.0, 1, false)] {
            if tap(ui, id, area(x, y, 90.0, 110.0)) {
                if octave {
                    self.octave = (self.octave + step).clamp(-2, 2);
                } else {
                    self.transpose = (self.transpose + step).clamp(-12, 12);
                }
            }
        }
        for (x, value) in [(528.0, self.octave), (1744.0, self.transpose)] {
            ui.painter().rect_filled(area(x, 1080.0, 60.0, 40.0), 0.0, dark);
            ui.painter().text(at(x, 1080.0), Align2::CENTER_CENTER, value.to_string(), FontId::proportional(36.0 * u), orange);
        }

        // Close, full screen only: drawn, since the font has no cross.
        if full {
            let c = at(2520.0, 150.0);
            ui.painter().circle_filled(c, 52.0 * u, Color32::from_rgb(45, 47, 52));
            let d = 20.0 * u;
            for (a, b) in [(vec2(-d, -d), vec2(d, d)), (vec2(-d, d), vec2(d, -d))] {
                ui.painter().line_segment([c + a, c + b], Stroke::new(8.0 * u, Color32::WHITE));
            }
            if tap(ui, 420, area(2520.0, 150.0, 130.0, 130.0)) {
                self.open = false;
            }
        }
        if keys_shown {
            self.keyboard(ui, r, base);
        }
    }

    /// The wheels and the keys: every finger plays, the last one only in mono.
    fn keyboard(&mut self, ui: &mut Ui, r: Rect, base: Id) {
        let u = r.width() / W;
        let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
        let orange = Color32::from_rgb(242, 163, 80);
        // Left wheel: pitch bend, springs back. Right wheel: modulation, stays.
        for (i, x) in [187.0, 260.0].into_iter().enumerate() {
            let rect = Rect::from_min_max(at(x - 36.0, 1180.0), at(x + 36.0, 1365.0));
            let wheel = ui.interact(rect, base.with(430 + i), Sense::drag());
            let delta = -wheel.drag_delta().y / rect.height();
            if i == 0 && self.bend_on && (wheel.dragged() || wheel.drag_stopped()) {
                self.bend = if wheel.drag_stopped() { 0.5 } else { (self.bend + delta).clamp(0.0, 1.0) };
                self.events.push(Event::Bend(self.bend));
            } else if i == 1 && wheel.dragged() {
                self.wheel = (self.wheel + delta).clamp(0.0, 1.0);
                self.events.push(Event::Wheel(self.wheel));
            }
            let value = if i == 0 { self.bend } else { self.wheel };
            let y = rect.bottom() - value * rect.height();
            ui.painter().line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(8.0 * u, orange));
        }
        let keys = Rect::from_min_max(at(326.0, 1115.0), at(2430.0, 1438.0));
        let (touched, pointer) = ui.input(|i| {
            let mut touched = false;
            for event in &i.events {
                if let egui::Event::Touch { id, phase, pos, .. } = event {
                    touched = true;
                    if matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel) {
                        self.fingers.remove(&id.0);
                    } else {
                        self.fingers.insert(id.0, *pos);
                    }
                }
            }
            (touched || i.any_touches(), i.pointer.interact_pos().filter(|_| i.pointer.primary_down()))
        });
        let mut down: Vec<egui::Pos2> = self.fingers.values().copied().collect();
        if !touched {
            self.fingers.clear();
            down = pointer.into_iter().collect();
        }
        let white = keys.width() / 36.0;
        const SEMITONE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
        let mut notes = Vec::new();
        let mut velocity = 0.8;
        for p in down.into_iter().filter(|p| keys.contains(*p)) {
            let x = (p.x - keys.left()) / white;
            let index = (x as i32).min(35);
            let mut note = 36 + index / 7 * 12 + SEMITONE[(index % 7) as usize];
            let mut lit = Rect::from_min_size(pos2(keys.left() + index as f32 * white, keys.top() + 210.0 * u), vec2(white, 113.0 * u));
            // A black key sits over the line between two white keys, in the keyboard's upper part.
            let line = x.round() as i32;
            if p.y < keys.top() + 200.0 * u && (x - x.round()).abs() < 0.3 && line > 0 && line < 36
                && matches!((line - 1) % 7, 0 | 1 | 3 | 4 | 5)
            {
                note = 36 + (line - 1) / 7 * 12 + SEMITONE[((line - 1) % 7) as usize] + 1;
                lit = Rect::from_center_size(pos2(keys.left() + line as f32 * white, keys.top() + 100.0 * u), vec2(white * 0.5, 195.0 * u));
            }
            ui.painter().rect_filled(lit, 6.0 * u, orange.gamma_multiply(0.75));
            if self.velocity_on {
                // Lower on the key is louder.
                velocity = (0.35 + 0.65 * (p.y - keys.top()) / keys.height()).clamp(0.35, 1.0);
            }
            let note = (note + 12 * self.octave + self.transpose).clamp(0, 127) as u8;
            if self.mono {
                notes.clear();
            }
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        // The midi light.
        let midi = if notes.is_empty() { Color32::from_gray(60) } else { orange };
        ui.painter().circle_filled(at(1913.0, 112.0), 13.0 * u, midi);
        self.play(notes, velocity);
    }

    /// Note-ons and note-offs for what changed.
    fn play(&mut self, notes: Vec<u8>, velocity: f32) {
        for &note in self.held.iter().filter(|n| !notes.contains(n)) {
            self.events.push(Event::Off(note));
        }
        for &note in notes.iter().filter(|n| !self.held.contains(n)) {
            self.events.push(Event::On(note, velocity));
        }
        self.held = notes;
    }
}
