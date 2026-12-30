//! Vexora: Fox Dance, a little fox of our own that dances to the song's tempo. It floats over the screen: a drag
//! moves it, a tap opens its panel on the right (on and off, size, dance). Drawn with shapes only, so it ships no
//! picture.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    Align2, Area, Color32, Context, Id, Mesh, Order, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui,
    Vec2, pos2, vec2,
};

use crate::metrics::FontSize;
use crate::ui::UiCtx;

const ORANGE: Color32 = Color32::from_rgb(255, 138, 61);
const WHITE: Color32 = Color32::from_rgb(255, 244, 232);
const DARK: Color32 = Color32::from_rgb(28, 29, 32);
const RUST: Color32 = Color32::from_rgb(150, 70, 24);

/// The dances, by name. The mix plays them all in turn, [`BEATS_PER_DANCE`] beats each.
const DANCES: [&str; 8] = [
    "Angkat", "Geser", "Lompat", "Lambai", "Tepuk", "Dab", "Putar", "Goyang",
];
const BEATS_PER_DANCE: f64 = 8.0;
/// The fox's height in U: the smallest, the first and the biggest.
const SIZES: (f32, f32, f32) = (2.0, 3.0, 7.0);

/// The fox is drawn in a box this wide and high, its feet near the bottom.
const BOX: Vec2 = vec2(100.0, 130.0);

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
                draw(ui.painter(), rect, pose(dance, beat, now), beat, now);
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

/// The fox's limbs for one instant, in box units.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    /// The hips' shift from the middle, and how far they are up from their rest.
    sway: f32,
    lift: f32,
    /// The head's extra shift.
    head: f32,
    /// Left and right hand, from their shoulder.
    hands: [Vec2; 2],
    /// Left and right foot, from their rest on the floor.
    feet: [Vec2; 2],
    /// Its width while it spins: 1 faces front, -1 is mirrored.
    turn: f32,
}

/// The pose of dance `dance` at song beat `beat`; `None` while nothing plays: it stands and breathes with `now`.
fn pose(dance: usize, beat: Option<f64>, now: f64) -> Pose {
    let still = [vec2(0.0, 0.0); 2];
    let Some(beat) = beat else {
        let breath = (now * 2.0).sin() as f32;
        return Pose {
            sway: 0.0,
            lift: breath,
            head: 0.0,
            hands: [vec2(-10.0, 22.0), vec2(10.0, 22.0)],
            feet: still,
            turn: 1.0,
        };
    };
    // One swing to each side every two beats; one bounce a beat, on the floor as the beat falls.
    let swing = ((beat % 2.0) as f32 * PI).sin();
    let bounce = ((beat.fract()) as f32 * PI).sin();
    let odd = (beat as u64) % 2 == 1;
    match dance % DANCES.len() {
        // Hands up in turn.
        0 => {
            let up = |right: bool| {
                let x = if right { 14.0 } else { -14.0 };
                if right == odd {
                    vec2(x, -22.0 - 6.0 * bounce)
                } else {
                    vec2(x * 0.8, 18.0)
                }
            };
            Pose {
                sway: 5.0 * swing,
                lift: 5.0 * bounce,
                head: 2.0 * swing,
                hands: [up(false), up(true)],
                feet: still,
                turn: 1.0,
            }
        }
        // Side step, arms rolling with it.
        1 => {
            let kick = |right: bool| {
                if right == odd {
                    vec2(if right { 9.0 } else { -9.0 }, -7.0 * bounce)
                } else {
                    Vec2::ZERO
                }
            };
            Pose {
                sway: 11.0 * swing,
                lift: 3.0 * bounce,
                head: -3.0 * swing,
                hands: [
                    vec2(-18.0 + 8.0 * swing, 2.0 - 8.0 * bounce),
                    vec2(18.0 + 8.0 * swing, 2.0 - 8.0 * bounce),
                ],
                feet: [kick(false), kick(true)],
                turn: 1.0,
            }
        }
        // Jump.
        2 => Pose {
            sway: 0.0,
            lift: 16.0 * bounce,
            head: 0.0,
            hands: [
                vec2(-20.0, 12.0 - 34.0 * bounce),
                vec2(20.0, 12.0 - 34.0 * bounce),
            ],
            feet: [
                vec2(-6.0 * bounce, -14.0 * bounce),
                vec2(6.0 * bounce, -14.0 * bounce),
            ],
            turn: 1.0,
        },
        // Wave.
        3 => {
            let wave = |phase: f32| ((beat % 2.0) as f32 * PI + phase).sin();
            Pose {
                sway: 6.0 * swing,
                lift: 4.0 * bounce,
                head: 5.0 * swing,
                hands: [
                    vec2(-22.0, -6.0 - 14.0 * wave(0.0)),
                    vec2(22.0, -6.0 - 14.0 * wave(PI)),
                ],
                feet: still,
                turn: 1.0,
            }
        }
        // Clap over the head, together on the beat.
        4 => {
            let apart = 4.0 + 16.0 * bounce;
            Pose {
                sway: 4.0 * swing,
                lift: 4.0 * bounce,
                head: 0.0,
                hands: [vec2(12.0 - apart, -30.0), vec2(apart - 12.0, -30.0)],
                feet: still,
                turn: 1.0,
            }
        }
        // Dab, to each side in turn.
        5 => Pose {
            sway: if odd { 5.0 } else { -5.0 },
            lift: 4.0 * bounce,
            head: if odd { 8.0 } else { -8.0 },
            hands: if odd {
                [vec2(-22.0, -26.0), vec2(-30.0, -8.0)]
            } else {
                [vec2(30.0, -8.0), vec2(22.0, -26.0)]
            },
            feet: still,
            turn: 1.0,
        },
        // Spin, once every two beats, arms out.
        6 => {
            let turn = ((beat % 2.0) as f32 * PI).cos();
            Pose {
                sway: 0.0,
                lift: 6.0 * bounce,
                head: 0.0,
                hands: [vec2(-24.0, -4.0), vec2(24.0, -4.0)],
                feet: still,
                // Never edge on, where it would vanish.
                turn: turn.abs().max(0.2).copysign(turn),
            }
        }
        // Hips, twice a beat, hands on them.
        _ => {
            let shake = ((beat % 1.0) as f32 * TAU).sin();
            Pose {
                sway: 9.0 * shake,
                lift: 2.0 * bounce,
                head: -5.0 * shake,
                hands: [vec2(-2.0, 18.0), vec2(2.0, 18.0)],
                feet: still,
                turn: 1.0,
            }
        }
    }
}

/// A filled shape every point of which `centre` can see.
fn fan(painter: &Painter, centre: Pos2, points: &[Pos2], color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, color);
    for &p in points {
        mesh.colored_vertex(p, color);
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
    // Smooths the mesh's edge.
    painter.add(Shape::closed_line(
        points.to_vec(),
        Stroke::new(0.8_f32, color),
    ));
}

/// The fox in `rect`, which has [`BOX`]'s proportions.
fn draw(painter: &Painter, rect: Rect, p: Pose, beat: Option<f64>, now: f64) {
    let s = rect.width() / BOX.x;
    let at = |v: Pos2| rect.min + vec2(50.0 + (v.x - 50.0) * p.turn, v.y) * s;
    let limb = |a: Pos2, b: Pos2, width: f32, color: Color32| {
        painter.line_segment([at(a), at(b)], Stroke::new(width * s, color));
        for end in [a, b] {
            painter.circle_filled(at(end), width * s / 2.0, color);
        }
    };
    let hip = pos2(50.0 + p.sway, 100.0 - p.lift);
    let chest = pos2(50.0 + p.sway * 0.6, 76.0 - p.lift);
    // The floor's shadow, smaller the higher it is.
    let shadow = (26.0 - p.lift.max(0.0) * 0.6) * s;
    painter.rect_filled(
        Rect::from_center_size(at(pos2(50.0, 125.0)), vec2(2.0 * shadow, 6.0 * s)),
        3.0 * s,
        Color32::from_black_alpha(90),
    );
    // The tail, wagging on the beat.
    let wag = match beat {
        Some(b) => ((b % 1.0) as f32 * TAU).sin(),
        None => (now * 1.5).sin() as f32 * 0.4,
    };
    for i in 0..=14 {
        let t = i as f32 / 14.0;
        let c = pos2(
            hip.x + 8.0 + 34.0 * t,
            hip.y - 2.0 - 30.0 * t * t + 7.0 * wag * t,
        );
        let r = 4.0 + 7.0 * (t * PI).sin();
        painter.circle_filled(at(c), r * s, if t > 0.78 { WHITE } else { ORANGE });
    }
    // Legs.
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let foot = pos2(50.0 + side * 13.0, 121.0) + p.feet[i];
        limb(hip + vec2(side * 6.0, 0.0), foot, 9.0, ORANGE);
        limb(foot, foot + vec2(side * 5.0, 0.0), 9.0, DARK);
    }
    // Body and belly.
    limb(chest, hip, 28.0, ORANGE);
    limb(chest + vec2(0.0, 6.0), hip + vec2(0.0, -2.0), 14.0, WHITE);
    // Arms.
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shoulder = chest + vec2(side * 12.0, -2.0);
        let hand = shoulder + p.hands[i];
        let elbow = shoulder + p.hands[i] * 0.5 + vec2(side * 7.0, 3.0);
        limb(shoulder, elbow, 8.0, ORANGE);
        limb(elbow, hand, 8.0, ORANGE);
        painter.circle_filled(at(hand), 5.0 * s, DARK);
    }
    // Head: the icon's fox, in its 1024 square.
    let middle = pos2(chest.x + p.head, chest.y - 34.0);
    let head = |x: f32, y: f32| at(middle + vec2(x - 512.0, y - 520.0) * 0.085);
    let face = [
        (235.0, 160.0),
        (420.0, 370.0),
        (512.0, 350.0),
        (604.0, 370.0),
        (789.0, 160.0),
        (790.0, 520.0),
        (880.0, 590.0),
        (650.0, 720.0),
        (512.0, 880.0),
        (374.0, 720.0),
        (144.0, 590.0),
        (234.0, 520.0),
    ]
    .map(|(x, y)| head(x, y));
    fan(painter, head(512.0, 540.0), &face, ORANGE);
    let mirror = |x: f32, side: f32| 512.0 + side * (x - 512.0);
    for side in [1.0f32, -1.0] {
        let tri = |points: [(f32, f32); 3], color| {
            let pts = points.map(|(x, y)| head(mirror(x, side), y)).to_vec();
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        };
        tri([(270.0, 250.0), (385.0, 385.0), (275.0, 450.0)], RUST);
        tri([(144.0, 590.0), (374.0, 720.0), (430.0, 660.0)], WHITE);
        tri([(374.0, 720.0), (512.0, 880.0), (430.0, 660.0)], WHITE);
        tri([(330.0, 540.0), (455.0, 590.0), (380.0, 610.0)], DARK);
    }
    painter.circle_filled(head(512.0, 835.0), 3.2 * s, DARK);
    // Headphones.
    let band: Vec<Pos2> = (0..=16)
        .map(|i| {
            let a = PI + PI * i as f32 / 16.0;
            head(512.0 + 322.0 * a.cos(), 500.0 + 300.0 * a.sin())
        })
        .collect();
    painter.add(Shape::line(band, Stroke::new(3.5 * s, WHITE)));
    for x in [160.0, 790.0] {
        let cup = Rect::from_two_pos(head(x, 430.0), head(x + 74.0, 620.0));
        painter.rect_filled(cup, 3.0 * s, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_still_until_the_song_plays() {
        for dance in 0..DANCES.len() {
            assert_eq!(pose(dance, None, 1.0), pose(0, None, 1.0));
        }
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
