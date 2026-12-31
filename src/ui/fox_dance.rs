//! Vexora: Fox Dance, a little fox of our own that dances to the song's tempo. It floats over the screen: a drag
//! moves it, a tap opens its panel, a small window that moves too (on and off, size, dance). It plays pictures of our own 3D fox,
//! one sheet of [`FRAMES`] frames a dance, each a loop two beats long.

use eframe::egui::{
    Align2, Area, Color32, ColorImage, Context, FontId, Id, Order, Painter, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use serde::{Deserialize, Serialize};

use crate::metrics::FontSize;
use crate::ui::UiCtx;

const ORANGE: Color32 = Color32::from_rgb(255, 138, 61);
const BACK: Color32 = Color32::from_rgb(30, 31, 35);
const CARD: Color32 = Color32::from_rgb(44, 46, 52);
const CHOSEN: Color32 = Color32::from_rgb(86, 54, 36);
const RAIL: Color32 = Color32::from_rgb(70, 72, 80);
const GREY: Color32 = Color32::from_rgb(146, 148, 156);
const WHITE: Color32 = Color32::from_rgb(236, 236, 240);
/// The panel's size in its own units.
const PANEL: Vec2 = vec2(480.0, 690.0);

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
/// A small picture of each dance, four across and two down.
const THUMBS: &[u8] = include_bytes!("fox3d_ikon.png");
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

/// The storage key of what is kept of [`FoxDance`].
const KEY: &str = "vexora_fox_dance";
/// How long, in beats, the fox ducks on each side of a change of dance in the mix.
const DUCK: f64 = 0.3;

/// What the next start of the app gets back.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    on: bool,
    size: f32,
    dance: Option<usize>,
    at: Option<[f32; 2]>,
    panel_at: Option<[f32; 2]>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            on: false,
            size: SIZES.1,
            dance: None,
            at: None,
            panel_at: None,
        }
    }
}

/// The fox and its panel.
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
    /// Where its panel was dragged, likewise.
    panel_at: Option<Vec2>,
    /// What the storage holds.
    kept: Saved,
}

impl Default for FoxDance {
    fn default() -> Self {
        Self {
            on: false,
            panel: false,
            size: SIZES.1,
            dance: None,
            at: None,
            panel_at: None,
            kept: Saved::default(),
        }
    }
}

impl FoxDance {
    /// The fox as `storage` kept it, its panel closed. Anything out of range is brought back into it.
    pub fn load(storage: &dyn eframe::Storage) -> Self {
        let kept: Saved = storage
            .get_string(KEY)
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        let share = |v: [f32; 2]| Vec2::from(v).clamp(Vec2::ZERO, Vec2::splat(1.0));
        Self {
            on: kept.on,
            panel: false,
            size: kept.size.clamp(SIZES.0, SIZES.2),
            dance: kept.dance.filter(|&i| i < DANCES.len()),
            at: kept.at.map(share),
            panel_at: kept.panel_at.map(share),
            kept,
        }
    }

    /// Writes what changed into `storage`; false when nothing had.
    pub fn keep(&mut self, storage: &mut dyn eframe::Storage) -> bool {
        let now = Saved {
            on: self.on,
            size: self.size,
            dance: self.dance,
            at: self.at.map(Into::into),
            panel_at: self.panel_at.map(Into::into),
        };
        if now == self.kept {
            return false;
        }
        let Ok(json) = serde_json::to_string(&now) else {
            return false;
        };
        storage.set_string(KEY, json);
        self.kept = now;
        true
    }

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
            // It moves with no input too: every screen frame while the song plays, so that none of its own is
            // skipped.
            if beat.is_some() {
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after_secs(1.0 / 30.0);
            }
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
        let mut pos = screen.min + room * self.at.unwrap_or(vec2(0.6, 0.5));
        if self.panel {
            pos = aside(Rect::from_min_size(pos, size), self.panel_rect(ctx), screen);
        }
        let dance = self.dance_at(beat);
        // The mix's next sheet is ready before its turn.
        if self.dance.is_none() {
            let next = (dance + 1) % DANCES.len();
            prefetch(ctx, DANCES[next], SHEETS[next]);
        }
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
                let shown = match beat {
                    Some(beat) if self.dance.is_none() => ducked(rect, duck(beat)),
                    _ => rect,
                };
                draw(ui.painter(), shown, dance, beat, now);
            });
    }

    /// Where the panel is: its own unit, `k`, is a 1080th of the screen's height.
    fn panel_rect(&self, ctx: &Context) -> Rect {
        let screen = ctx.content_rect();
        let size = PANEL * (screen.height() / 1080.0);
        let room = (screen.size() - size).max(Vec2::splat(1.0));
        Rect::from_min_size(
            screen.min + room * self.panel_at.unwrap_or(vec2(0.985, 0.33)),
            size,
        )
    }

    fn side_panel(&mut self, ctx: &Context, cx: &UiCtx) {
        let rect = self.panel_rect(ctx);
        Area::new(Id::new("fox dance panel"))
            .order(Order::Middle)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                // Takes the taps that would reach the screen under it.
                ui.allocate_rect(rect, Sense::click_and_drag());
                self.controls(ui, cx, rect);
            });
    }

    /// Everything in the panel, laid out in [`PANEL`]'s units.
    fn controls(&mut self, ui: &mut Ui, cx: &UiCtx, rect: Rect) {
        let screen = ui.ctx().content_rect();
        let k = rect.width() / PANEL.x;
        let at = |x: f32, y: f32, w: f32, h: f32| {
            Rect::from_min_size(rect.min + vec2(x, y) * k, vec2(w, h) * k)
        };
        let family = cx.m.font_id(FontSize::Pt10).family;
        let painter = ui.painter().clone();
        let text = |r: Rect, align: Align2, words: &str, size: f32, color: Color32| {
            painter.text(
                align.pos_in_rect(&r),
                align,
                words,
                FontId::new(size * k, family.clone()),
                color,
            );
        };

        painter.rect(
            rect,
            28.0 * k,
            BACK,
            Stroke::new(3.0 * k, ORANGE),
            StrokeKind::Inside,
        );

        // The head moves the panel; the cross closes it.
        let head = ui.interact(
            at(0.0, 0.0, PANEL.x, 88.0),
            Id::new("fox dance head"),
            Sense::drag(),
        );
        if head.dragged() {
            let room = (screen.size() - rect.size()).max(Vec2::splat(1.0));
            let moved = rect.min + head.drag_delta() - screen.min;
            self.panel_at = Some((moved / room).clamp(Vec2::ZERO, Vec2::splat(1.0)));
        }
        painter.rect_filled(at(210.0, 9.0, 60.0, 6.0), 3.0 * k, GREY);
        painter.rect_filled(at(14.0, 22.0, 56.0, 56.0), 16.0 * k, CHOSEN);
        if let Some(idle) = picture(ui.ctx(), "diam", IDLE) {
            // The head of the resting fox.
            let uv = Rect::from_min_max(pos2(0.1, 0.0), pos2(0.9, 0.64));
            painter.image(idle.id(), at(18.0, 28.0, 48.0, 40.0), uv, Color32::WHITE);
        }
        text(
            at(84.0, 22.0, 300.0, 56.0),
            Align2::LEFT_CENTER,
            "Fox Dance",
            30.0,
            WHITE,
        );
        let close = at(412.0, 24.0, 52.0, 52.0);
        painter.circle_filled(close.center(), 26.0 * k, CARD);
        for arm in [vec2(9.0, 9.0), vec2(9.0, -9.0)] {
            painter.line_segment(
                [close.center() - arm * k, close.center() + arm * k],
                Stroke::new(4.0 * k, WHITE),
            );
        }
        if ui
            .interact(close, Id::new("fox dance close"), Sense::click())
            .clicked()
        {
            self.panel = false;
        }

        // On and off, and the size.
        painter.rect_filled(at(14.0, 90.0, 452.0, 116.0), 18.0 * k, CARD);
        text(
            at(32.0, 100.0, 200.0, 40.0),
            Align2::LEFT_CENTER,
            "Tampilkan",
            23.0,
            WHITE,
        );
        let switch = ui.interact(
            at(32.0, 92.0, 420.0, 56.0),
            Id::new("fox dance on"),
            Sense::click(),
        );
        if switch.clicked() {
            self.on = !self.on;
        }
        let track = at(376.0, 100.0, 72.0, 40.0);
        painter.rect_filled(track, 20.0 * k, if self.on { ORANGE } else { RAIL });
        let knob = if self.on { 428.0 } else { 396.0 };
        painter.circle_filled(rect.min + vec2(knob, 120.0) * k, 16.0 * k, Color32::WHITE);

        text(
            at(32.0, 154.0, 100.0, 40.0),
            Align2::LEFT_CENTER,
            "Ukuran",
            23.0,
            WHITE,
        );
        let rail = at(140.0, 170.0, 232.0, 8.0);
        let drag = ui.interact(
            at(128.0, 150.0, 256.0, 50.0),
            Id::new("fox dance size"),
            Sense::click_and_drag(),
        );
        let (small, _, big) = SIZES;
        if let Some(p) = drag
            .interact_pointer_pos()
            .filter(|_| drag.dragged() || drag.clicked())
        {
            let share = ((p.x - rail.left()) / rail.width()).clamp(0.0, 1.0);
            self.size = small + share * (big - small);
        }
        let share = (self.size - small) / (big - small);
        let knob = pos2(rail.left() + rail.width() * share, rail.center().y);
        painter.rect_filled(rail, 4.0 * k, RAIL);
        painter.rect_filled(
            Rect::from_min_max(rail.min, pos2(knob.x, rail.max.y)),
            4.0 * k,
            ORANGE,
        );
        painter.circle(knob, 12.0 * k, Color32::WHITE, Stroke::new(5.0 * k, ORANGE));
        let percent = format!("{:.0}%", share * 100.0);
        text(
            at(348.0, 154.0, 100.0, 40.0),
            Align2::RIGHT_CENTER,
            &percent,
            22.0,
            ORANGE,
        );

        // The dances and the mix, three a row, each with its picture.
        let thumbs = picture(ui.ctx(), "ikon", THUMBS);
        let thumb = |index: usize, centre: (f32, f32), height: f32| {
            if let Some(thumbs) = &thumbs {
                let corner = pos2((index % 4) as f32 / 4.0, (index / 4) as f32 / 2.0);
                let width = height * 148.0 / 155.0;
                painter.image(
                    thumbs.id(),
                    at(
                        centre.0 - width / 2.0,
                        centre.1 - height / 2.0,
                        width,
                        height,
                    ),
                    Rect::from_min_size(corner, vec2(0.25, 0.5)),
                    Color32::WHITE,
                );
            }
        };
        for i in 0..=DANCES.len() {
            let (x, y) = (
                14.0 + (i % 3) as f32 * 153.0,
                218.0 + (i / 3) as f32 * 155.0,
            );
            // The one past the dances is the mix.
            let dance = (i < DANCES.len()).then_some(i);
            let chosen = self.dance == dance;
            let tile = at(x, y, 146.0, 148.0);
            let (fill, edge, ink) = if chosen {
                (CHOSEN, Stroke::new(3.0 * k, ORANGE), ORANGE)
            } else {
                (CARD, Stroke::NONE, WHITE)
            };
            painter.rect(tile, 18.0 * k, fill, edge, StrokeKind::Inside);
            match dance {
                Some(i) => thumb(i, (x + 73.0, y + 60.0), 108.0),
                None => {
                    thumb(3, (x + 43.0, y + 64.0), 76.0);
                    thumb(2, (x + 103.0, y + 64.0), 76.0);
                    thumb(0, (x + 73.0, y + 64.0), 96.0);
                }
            }
            let name = dance.map_or("Mix", |i| DANCES[i]);
            text(
                at(x, y + 112.0, 146.0, 32.0),
                Align2::CENTER_CENTER,
                name,
                21.0,
                ink,
            );
            if ui
                .interact(tile, Id::new(("fox dance tile", i)), Sense::click())
                .clicked()
            {
                self.dance = dance;
            }
        }
    }
}

/// How tall the fox is at `beat` of the mix: it ducks as one dance gives way to the next, and springs back.
fn duck(beat: f64) -> f32 {
    let into = beat.rem_euclid(BEATS_PER_DANCE);
    // The song's start changes from no dance.
    let apart = if beat < BEATS_PER_DANCE / 2.0 {
        DUCK
    } else {
        into.min(BEATS_PER_DANCE - into)
    };
    let near = (1.0 - apart / DUCK).max(0.0) as f32;
    1.0 - 0.3 * near * near
}

/// `rect` squashed to `tall` of its height, wider for it, its feet where they were.
fn ducked(rect: Rect, tall: f32) -> Rect {
    let size = vec2(rect.width() / tall.sqrt(), rect.height() * tall);
    Rect::from_min_size(
        pos2(rect.center().x - size.x / 2.0, rect.bottom() - size.y),
        size,
    )
}

/// Where the fox shows while the panel is open: beside it rather than under it.
fn aside(fox: Rect, panel: Rect, screen: Rect) -> Pos2 {
    if !fox.intersects(panel) {
        return fox.min;
    }
    let left = panel.left() - fox.width();
    let x = if left >= screen.left() {
        left
    } else {
        panel.right().min(screen.right() - fox.width())
    };
    pos2(x, fox.top())
}

/// The frame of the two beat loop at `beat`.
fn frame_at(beat: f64) -> usize {
    (beat.rem_euclid(2.0) * FRAMES as f64 / 2.0) as usize % FRAMES
}

/// A picture as a texture, decoded the first time it shows and kept in egui's memory.
fn picture(ctx: &Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let id = Id::new(("fox dance picture", name));
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(texture);
    }
    let texture = ctx.load_texture(
        format!("fox {name}"),
        decode(bytes)?,
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

/// [`picture`] on a thread of its own, once: decoding a sheet on the screen's thread would stall a frame.
fn prefetch(ctx: &Context, name: &'static str, bytes: &'static [u8]) {
    let asked = Id::new(("fox dance asked", name));
    if ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(asked), true)) {
        return;
    }
    let ctx = ctx.clone();
    // Without a thread it is decoded when it first shows.
    let _ = std::thread::Builder::new().spawn(move || {
        picture(&ctx, name, bytes);
    });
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
    let (name, bytes) = match SHEETS.get(index) {
        Some(&bytes) => (DANCES[index], bytes),
        None => ("diam", IDLE),
    };
    if let Some(texture) = picture(painter.ctx(), name, bytes) {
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
    fn the_fox_steps_aside_of_the_panel() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 400.0));
        let panel = Rect::from_min_size(pos2(600.0, 50.0), vec2(180.0, 260.0));
        let under = Rect::from_min_size(pos2(650.0, 100.0), vec2(90.0, 100.0));
        assert_eq!(aside(under, panel, screen), pos2(510.0, 100.0));
        let clear = Rect::from_min_size(pos2(100.0, 100.0), vec2(90.0, 100.0));
        assert_eq!(aside(clear, panel, screen), clear.min);
    }

    #[test]
    fn the_mix_ducks_only_around_a_change() {
        assert_eq!(duck(0.0), 1.0);
        assert_eq!(duck(4.0), 1.0);
        assert!(duck(BEATS_PER_DANCE) < 0.75);
        assert!(duck(BEATS_PER_DANCE - 0.1) < 1.0);
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 100.0));
        assert_eq!(ducked(rect, 0.7).bottom(), rect.bottom());
    }

    #[test]
    fn what_was_chosen_comes_back_and_no_change_writes_nothing() {
        #[derive(Default)]
        struct Store(std::collections::HashMap<String, String>);
        impl eframe::Storage for Store {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.to_owned(), value);
            }
            fn flush(&mut self) {}
        }
        let mut store = Store::default();
        let mut fox = FoxDance::load(&store);
        assert!(!fox.keep(&mut store));
        fox.open();
        fox.size = 5.0;
        fox.dance = Some(3);
        fox.at = Some(vec2(0.2, 0.8));
        assert!(fox.keep(&mut store));
        let back = FoxDance::load(&store);
        assert_eq!(
            (back.on, back.panel, back.size, back.dance, back.at),
            (true, false, 5.0, Some(3), Some(vec2(0.2, 0.8)))
        );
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
