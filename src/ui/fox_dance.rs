//! Vexora: Fox Dance, a little fox of our own that dances to the song's tempo. It floats over the screen: a drag
//! moves it, a tap picks the next dance, the cross closes it. Drawn with shapes only, so it ships no picture.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    Area, Color32, Context, Id, Mesh, Order, Painter, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2,
    vec2,
};

use crate::ui::UiCtx;

const ORANGE: Color32 = Color32::from_rgb(255, 138, 61);
const WHITE: Color32 = Color32::from_rgb(255, 244, 232);
const DARK: Color32 = Color32::from_rgb(28, 29, 32);
const RUST: Color32 = Color32::from_rgb(150, 70, 24);

/// How many dances there are, and how many beats one lasts before the next.
pub const DANCES: u32 = 4;
const BEATS_PER_DANCE: f64 = 8.0;

/// The fox is drawn in a box this wide and high, its feet near the bottom.
const BOX: Vec2 = vec2(100.0, 130.0);

/// What the fox keeps between frames.
#[derive(Clone, Copy, Default)]
struct State {
    /// Where it was dragged, as a share of the room the window leaves it.
    at: Option<Vec2>,
    /// Taps so far: each skips to the next dance.
    taps: u32,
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
}

/// The pose of dance `dance` at song beat `beat`; `None` while nothing plays: it stands and breathes with `now`.
fn pose(dance: u32, beat: Option<f64>, now: f64) -> Pose {
    let still = [vec2(0.0, 0.0); 2];
    let Some(beat) = beat else {
        let breath = (now * 2.0).sin() as f32;
        return Pose {
            sway: 0.0,
            lift: breath,
            head: 0.0,
            hands: [vec2(-10.0, 22.0), vec2(10.0, 22.0)],
            feet: still,
        };
    };
    // One swing to each side every two beats; one bounce a beat, on the floor as the beat falls.
    let swing = ((beat % 2.0) as f32 * PI).sin();
    let bounce = ((beat.fract()) as f32 * PI).sin();
    let odd = (beat as u64) % 2 == 1;
    match dance % DANCES {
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
        },
        // Wave.
        _ => {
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
    let at = |v: Pos2| rect.min + v.to_vec2() * s;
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
        let cup = Rect::from_min_max(head(x, 430.0), head(x + 74.0, 620.0));
        painter.rect_filled(cup, 3.0 * s, WHITE);
    }
}

/// The floating fox. `beat` is the song's playhead in beats while it plays, else `None`. False once closed.
pub fn overlay(ctx: &Context, cx: &UiCtx, beat: Option<f64>, now: f64) -> bool {
    let id = Id::new("fox dance");
    let mut state = ctx.data_mut(|d| *d.get_temp_mut_or_default::<State>(id));
    let screen = ctx.content_rect().shrink(cx.m.u(0.25));
    let height = cx.m.u(6.0).min(screen.height() * 0.55);
    let size = vec2(height * BOX.x / BOX.y, height);
    let room = (screen.size() - size).max(Vec2::splat(1.0));
    let pos = screen.min + room * state.at.unwrap_or(vec2(1.0, 0.5));
    let dance = state.taps + beat.map_or(0, |b| (b / BEATS_PER_DANCE) as u32);
    let mut open = true;
    Area::new(id)
        .order(Order::Middle)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let rect = Rect::from_min_size(pos, size);
            let body = ui.allocate_rect(rect, Sense::click_and_drag());
            if body.dragged() {
                let moved = pos + body.drag_delta() - screen.min;
                state.at = Some((moved / room).clamp(Vec2::ZERO, Vec2::splat(1.0)));
            }
            if body.clicked() {
                state.taps = state.taps.wrapping_add(1);
            }
            let side = (size.x * 0.22).max(cx.m.u(0.75));
            let close = Rect::from_min_size(rect.right_top() - vec2(side, 0.0), Vec2::splat(side));
            if ui
                .interact(close, id.with("close"), Sense::click())
                .clicked()
            {
                open = false;
            }
            let painter = ui.painter();
            draw(painter, rect, pose(dance, beat, now), beat, now);
            painter.circle_filled(close.center(), side * 0.36, DARK);
            let arm = side * 0.14;
            for dir in [vec2(arm, arm), vec2(arm, -arm)] {
                painter.line_segment(
                    [close.center() - dir, close.center() + dir],
                    Stroke::new(1.5_f32, WHITE),
                );
            }
        });
    ctx.data_mut(|d| d.insert_temp(id, state));
    // It moves with no input too.
    ctx.request_repaint_after_secs(1.0 / 30.0);
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_still_until_the_song_plays_and_is_on_the_floor_on_the_beat() {
        for dance in 0..DANCES {
            assert_eq!(pose(dance, None, 1.0), pose(0, None, 1.0));
            assert!(pose(dance, Some(4.0), 0.0).lift.abs() < 1e-3);
            assert!(pose(dance, Some(4.5), 0.0).lift > 2.0);
        }
    }
}
