//! Vexora Rompler: a panel over a SoundFont Player channel on GeneralUser GS. The background is a finished picture;
//! the category and sample lists and the keyboard's presses are drawn over it.
use eframe::egui::{self, Align2, Color32, FontId, Id, Order, Rect, Sense, TextureHandle, Ui, pos2, vec2};

/// A channel whose name starts with this shows the Rompler card.
pub const NAME: &str = "Vexora Rompler";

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

pub enum Event {
    Pick(u16),
    On(u8),
    Off(u8),
}

#[derive(Default)]
pub struct Rompler {
    /// Full screen is open.
    pub open: bool,
    /// The channel whose empty player was last given its first sound, so that a failure is not retried each frame.
    pub started: Option<usize>,
    category: usize,
    sample: usize,
    held: Option<u8>,
    texture: Option<TextureHandle>,
}

impl Rompler {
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

    pub fn show(&mut self, ctx: &egui::Context) -> Vec<Event> {
        let mut events = Vec::new();
        let mut key = None;
        if self.open && let Some(texture) = self.texture(ctx) {
            let screen = ctx.content_rect();
            egui::Area::new(Id::new("rompler"))
                .order(Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    // Takes every press, so nothing under the panel is touched.
                    ui.allocate_rect(screen, Sense::click_and_drag());
                    ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
                    let s = (screen.width() / 16.0).min(screen.height() / 9.0);
                    let r = Rect::from_center_size(screen.center(), vec2(16.0 * s, 9.0 * s));
                    paint(ui, texture.id(), r);
                    key = self.controls(ui, r, &mut events);
                });
        }
        if key != self.held {
            events.extend(self.held.map(Event::Off));
            events.extend(key.map(Event::On));
            self.held = key;
        }
        events
    }

    /// The lists, the close button and the keys, placed in the picture's 2576 x 1449 points; the key pressed now.
    fn controls(&mut self, ui: &mut Ui, r: Rect, events: &mut Vec<Event>) -> Option<u8> {
        let u = r.width() / 2576.0;
        let at = |x0: f32, y0: f32, x1: f32, y1: f32| {
            Rect::from_min_max(r.min + vec2(x0, y0) * u, r.min + vec2(x1, y1) * u)
        };
        let orange = Color32::from_rgb(242, 163, 80);
        let row = |ui: &mut Ui, id: (u8, usize), rect: Rect, text: &str, on: bool| {
            if on {
                ui.painter().rect_filled(rect, 14.0 * u, orange);
            }
            let color = if on { Color32::BLACK } else { Color32::from_gray(225) };
            let from = pos2(rect.left() + 22.0 * u, rect.center().y);
            ui.painter().text(from, Align2::LEFT_CENTER, text, FontId::proportional(34.0 * u), color);
            ui.interact(rect, ui.id().with(id), Sense::click()).clicked()
        };
        for (i, (name, _)) in BANKS.iter().enumerate() {
            let y = 388.0 + 58.0 * i as f32;
            if row(ui, (0, i), at(618.0, y, 918.0, y + 55.0), name, i == self.category) {
                self.category = i;
                self.sample = usize::MAX;
            }
        }
        for (i, (name, program)) in BANKS[self.category].1.iter().enumerate() {
            let y = 388.0 + 58.0 * i as f32;
            let text = format!("{:02}  {name}", i + 1);
            if row(ui, (1, i), at(985.0, y, 1957.0, y + 55.0), &text, i == self.sample) {
                self.sample = i;
                events.push(Event::Pick(*program));
            }
        }
        let close = at(2452.0, 120.0, 2572.0, 230.0);
        ui.painter().text(close.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(70.0 * u), Color32::WHITE);
        if ui.interact(close, ui.id().with("close"), Sense::click()).clicked() {
            self.open = false;
            return None;
        }
        let pointer = ui.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.primary_down()))?;
        let keys = at(326.0, 1115.0, 2430.0, 1438.0);
        if !keys.contains(pointer) {
            return None;
        }
        let white = keys.width() / 36.0;
        let x = (pointer.x - keys.left()) / white;
        let index = (x as usize).min(35);
        const SEMITONE: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
        let mut note = 36 + index / 7 * 12 + SEMITONE[index % 7];
        let mut lit = Rect::from_min_size(pos2(keys.left() + index as f32 * white, keys.top() + 210.0 * u), vec2(white, 113.0 * u));
        // A black key sits over the line between two white keys, in the keyboard's upper part.
        let line = x.round() as usize;
        if pointer.y < keys.top() + 200.0 * u && (x - x.round()).abs() < 0.3 && line > 0 && line < 36
            && matches!((line - 1) % 7, 0 | 1 | 3 | 4 | 5)
        {
            note = 36 + (line - 1) / 7 * 12 + SEMITONE[(line - 1) % 7] + 1;
            lit = Rect::from_center_size(pos2(keys.left() + line as f32 * white, keys.top() + 100.0 * u), vec2(white * 0.5, 195.0 * u));
        }
        ui.painter().rect_filled(lit, 6.0 * u, orange.gamma_multiply(0.75));
        Some(note as u8)
    }
}

/// The whole picture in `rect`.
pub fn paint(ui: &Ui, texture: egui::TextureId, rect: Rect) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture, rect, uv, Color32::WHITE);
}
