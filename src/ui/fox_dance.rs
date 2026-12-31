//! Vexora: Fox Dance, a little fox of our own that dances to the song's tempo. It floats over the screen: a drag
//! moves it, a tap opens its panel on the right (on and off, size, dance). It plays pictures of our own 3D fox,
//! one sheet of [`FRAMES`] frames a dance, each a loop two beats long.

use eframe::egui::{
    Align2, Area, Color32, ColorImage, Context, Id, Order, Painter, Pos2, Rect, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::metrics::FontSize;
use crate::ui::UiCtx;

const ORANGE: Color32 = Color32::from_rgb(255, 138, 61);
const DARK: Color32 = Color32::from_rgb(28, 29, 32);

/// The sheets, in [`DANCES`]' order: [`ACROSS`] frames a row.
const SHEETS: [&[u8]; 8] = [
    include_bytes!("fox3d_0.png"),
    include_bytes!("fox3d_1.png"),
    include_bytes!("fox3d_2.png"),
    include_bytes!("fox3d_3.png"),
    include_bytes!("fox3d_4.png"),
    include_bytes!("fox3d_5.png"),
    include_bytes!("fox3d_6.png"),
    include_bytes!("fox3d_7.png"),
];
/// The fox at rest, one frame.
const IDLE: &[u8] = include_bytes!("fox3d_diam.png");
const FRAMES: usize = 32;
const ACROSS: usize = 4;
const DOWN: usize = FRAMES / ACROSS;

/// The dances, by name. The mix plays them all in turn, [`BEATS_PER_DANCE`] beats each.
const DANCES: [&str; 8] = [
    "Angkat", "Geser", "Lompat", "Lambai", "Tepuk", "Dab", "Putar", "Goyang",
];
const BEATS_PER_DANCE: f64 = 8.0;
/// The fox's height in U: the smallest, the first and the biggest.
const SIZES: (f32, f32, f32) = (2.0, 3.0, 7.0);

/// A frame's width and height in its sheet, in pixels.
const FRAME_W: f32 = 296.0;
const FRAME_H: f32 = 310.0;

/// A frame's proportions.
const BOX: Vec2 = vec2(FRAME_W, FRAME_H);

/// The fox and its panel, kept while the app runs.
#[derive(Clone, Copy, Debug)]
pub struct FoxDance {
    /// The fox is on screen.
    on: bool,
    /// Its panel is open.
    panel: bool,
    /// Its height in U.
    size: f32,
    /// The chosen dance; `None` is the mix.
    dance: Option<usize>,
    /// Where it was dragged, as a share of the room the window leaves it.
    at: Option<Vec2>,
}

impl Default for FoxDance {
    fn default() -> Self {
        Self {
            on: false,
            panel: false,
            size: SIZES.1,
            dance: None,
            at: None,
        }
    }
}

impl FoxDance {
    /// The add menu's `Fox Dance`: the fox comes on with its panel.
    pub fn open(&mut self) {
        self.on = true;
        self.panel = true;
    }

    /// The dance at `beat`: the chosen one, else the mix's.
    fn dance_at(&self, beat: Option<f64>) -> usize {
        self.dance
            .unwrap_or_else(|| beat.map_or(0, |b| (b / BEATS_PER_DANCE) as usize % DANCES.len()))
    }

    /// The fox and its panel. `beat` is the song's playhead in beats while it plays, else `None`.
    pub fn show(&mut self, ctx: &Context, cx: &UiCtx, beat: Option<f64>, now: f64) {
        if self.on {
            self.fox(ctx, cx, beat, now);
            // It moves with no input too.
            ctx.request_repaint_after_secs(1.0 / 30.0);
        }
        if self.panel {
            self.side_panel(ctx, cx);
        }
    }

    fn fox(&mut self, ctx: &Context, cx: &UiCtx, beat: Option<f64>, now: f64) {
        let id = Id::new("fox dance");
        let screen = ctx.content_rect().shrink(cx.m.u(0.25));
        let height = cx.m.u(self.size).min(screen.height() * 0.7);
        let size = vec2(height * BOX.x / BOX.y, height);
        let room = (screen.size() - size).max(Vec2::splat(1.0));
        let pos = screen.min + room * self.at.unwrap_or(vec2(0.6, 0.5));
        let dance = self.dance_at(beat);
        Area::new(id)
            .order(Order::Middle)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(pos, size);
                let body = ui.allocate_rect(rect, Sense::click_and_drag());
                if body.dragged() {
                    let moved = pos + body.drag_delta() - screen.min;
                    self.at = Some((moved / room).clamp(Vec2::ZERO, Vec2::splat(1.0)));
                }
                if body.clicked() {
                    self.panel = true;
                }
                draw(ui.painter(), rect, dance, beat, now);
            });
    }

    /// The panel on the right, in the rack's colours.
    fn side_panel(&mut self, ctx: &Context, cx: &UiCtx) {
        let screen = ctx.content_rect();
        // Short screens get a smaller unit, so that all of it fits.
        let u = cx.m.u(1.0).min(screen.height() / 12.5);
        let size = vec2(8.0 * u, 11.25 * u);
        let pos = pos2(screen.right() - size.x, screen.top());
        Area::new(Id::new("fox dance panel"))
            .order(Order::Middle)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(pos, size);
                // Takes the taps that would reach the screen under it.
                ui.allocate_rect(rect, Sense::click_and_drag());
                self.controls(ui, cx, rect, u);
            });
    }

    fn controls(&mut self, ui: &mut Ui, cx: &UiCtx, rect: Rect, u: f32) {
        let c = &cx.theme.colors;
        let (back, fill, text, on_orange) = (
            c.background.to_color32(),
            c.module_fill.to_color32(),
            c.text.to_color32(),
            DARK,
        );
        let font = cx.m.font_id(FontSize::Pt10);
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, back);
        painter.line_segment(
            [rect.left_top(), rect.left_bottom()],
            Stroke::new(2.0_f32, ORANGE),
        );
        let inner = rect.shrink(0.25 * u);
        let row = |top: f32, height: f32| {
            Rect::from_min_size(
                pos2(inner.left(), inner.top() + top * u),
                vec2(inner.width(), height * u),
            )
        };
        let button = |ui: &mut Ui, r: Rect, name: &str, fill: Color32, text: Color32| {
            ui.painter().rect_filled(r, 0.2 * u, fill);
            ui.painter()
                .text(r.center(), Align2::CENTER_CENTER, name, font.clone(), text);
            ui.interact(r, Id::new(("fox dance button", name)), Sense::click())
                .clicked()
        };

        // Title, with `>` to close the panel.
        let title = row(0.0, 1.25);
        painter.rect_filled(title, 0.25 * u, ORANGE);
        painter.text(
            title.center(),
            Align2::CENTER_CENTER,
            "Fox Dance",
            font.clone(),
            on_orange,
        );
        let close = Rect::from_min_size(title.min, vec2(1.5 * u, title.height()));
        if button(ui, close, ">", ORANGE, on_orange) {
            self.panel = false;
        }

        let active = row(1.5, 1.25);
        let (label, colour, ink) = if self.on {
            ("Aktif: NYALA", ORANGE, on_orange)
        } else {
            ("Aktif: MATI", fill, text)
        };
        if button(ui, active, label, colour, ink) {
            self.on = !self.on;
        }

        // Size: a slider.
        let head = row(3.0, 0.75);
        painter.text(
            head.left_center(),
            Align2::LEFT_CENTER,
            "Ukuran",
            font.clone(),
            text,
        );
        let slider = row(3.75, 1.0);
        let track = slider.shrink2(vec2(0.4 * u, 0.0));
        let drag = ui.interact(slider, Id::new("fox dance size"), Sense::click_and_drag());
        let (small, _, big) = SIZES;
        if let Some(p) = drag
            .interact_pointer_pos()
            .filter(|_| drag.dragged() || drag.clicked())
        {
            let share = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            self.size = small + share * (big - small);
        }
        let knob = pos2(
            track.left() + track.width() * (self.size - small) / (big - small),
            track.center().y,
        );
        painter.line_segment(
            [track.left_center(), track.right_center()],
            Stroke::new(0.2 * u, fill),
        );
        painter.line_segment([track.left_center(), knob], Stroke::new(0.2 * u, ORANGE));
        painter.circle_filled(knob, 0.3 * u, ORANGE);

        // The dances, two a row, then the mix.
        let head = row(4.9, 0.75);
        painter.text(
            head.left_center(),
            Align2::LEFT_CENTER,
            "Gaya joget",
            font.clone(),
            text,
        );
        let gap = 0.15 * u;
        for (i, name) in DANCES.iter().enumerate() {
            let line = row(5.75 + (i / 2) as f32 * 1.05, 0.9);
            let half = (line.width() - gap) / 2.0;
            let left = line.left() + (i % 2) as f32 * (half + gap);
            let r = Rect::from_min_size(pos2(left, line.top()), vec2(half, line.height()));
            let chosen = self.dance == Some(i);
            let (colour, ink) = if chosen {
                (ORANGE, on_orange)
            } else {
                (fill, text)
            };
            if button(ui, r, name, colour, ink) {
                self.dance = Some(i);
            }
        }
        let (colour, ink) = if self.dance.is_none() {
            (ORANGE, on_orange)
        } else {
            (fill, text)
        };
        if button(ui, row(9.95, 0.9), "Mix (semua gaya)", colour, ink) {
            self.dance = None;
        }
    }
}

/// The frame of the two beat loop at `beat`.
fn frame_at(beat: f64) -> usize {
    (beat.rem_euclid(2.0) * FRAMES as f64 / 2.0) as usize % FRAMES
}

/// A sheet as a texture, decoded the first time it shows and kept in egui's memory.
fn sheet(ctx: &Context, index: usize) -> Option<TextureHandle> {
    let id = Id::new(("fox dance sheet", index));
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(texture);
    }
    let image = decode(SHEETS.get(index).copied().unwrap_or(IDLE))?;
    let texture = ctx.load_texture(format!("fox {index}"), image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // The sheets are palette pictures with alpha.
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    let size = [info.width as usize, info.height as usize];
    (info.color_type == png::ColorType::Rgba)
        .then(|| ColorImage::from_rgba_unmultiplied(size, &pixels[..info.buffer_size()]))
}

/// The fox in `rect`, which has [`BOX`]'s proportions: the dance's frame at `beat`, or at rest and breathing.
fn draw(painter: &Painter, rect: Rect, dance: usize, beat: Option<f64>, now: f64) {
    let (index, uv, rect) = match beat {
        Some(beat) => {
            let frame = frame_at(beat);
            let cell = vec2(1.0 / ACROSS as f32, 1.0 / DOWN as f32);
            let corner = pos2(
                (frame % ACROSS) as f32 * cell.x,
                (frame / ACROSS) as f32 * cell.y,
            );
            (dance, Rect::from_min_size(corner, cell), rect)
        }
        None => {
            let breath = (now * 2.0).sin() as f32 * 0.008 * rect.height();
            let mut tall = rect;
            tall.min.y -= breath;
            let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            (SHEETS.len(), whole, tall)
        }
    };
    if let Some(texture) = sheet(painter.ctx(), index) {
        painter.image(texture.id(), rect, uv, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sheet_decodes_to_its_frames() {
        for bytes in SHEETS {
            let image = decode(bytes).unwrap();
            assert_eq!(
                image.size,
                [FRAME_W as usize * ACROSS, FRAME_H as usize * DOWN]
            );
        }
        let idle = decode(IDLE).unwrap();
        assert_eq!(idle.size, [FRAME_W as usize, FRAME_H as usize]);
    }

    #[test]
    fn a_loop_is_two_beats() {
        assert_eq!(frame_at(0.0), 0);
        assert_eq!(frame_at(1.0), FRAMES / 2);
        assert_eq!(frame_at(1.999), FRAMES - 1);
        assert_eq!(frame_at(2.0), 0);
    }

    #[test]
    fn the_mix_plays_every_dance_and_a_chosen_one_stays() {
        let mut fox = FoxDance::default();
        for i in 0..DANCES.len() {
            assert_eq!(fox.dance_at(Some(i as f64 * BEATS_PER_DANCE)), i);
        }
        fox.dance = Some(5);
        assert_eq!(fox.dance_at(Some(100.0)), 5);
    }
}
