//! Vexora: the Fox plugins' windows, as a desktop's: they float over the song, a drag of the title bar moves one, and
//! its buttons minimise it to that bar, fill the screen with it, or close it. Their size is in U, so it follows the UI
//! scale setting.
use eframe::egui::{self, Align2, Area, Color32, FontId, Id, Order, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::metrics::Metrics;

/// Where one window is and how it shows.
#[derive(Debug, Default)]
pub struct Frame {
    /// The top left corner, as a fraction of the room the window leaves on the screen.
    at: Option<Vec2>,
    pub minimized: bool,
    maximized: bool,
}

/// One window, `width_u` U wide with a picture `aspect` (height over width) under its title bar, as far as the screen
/// has room. `body` draws the picture unless the window is minimised. True once its X is tapped.
#[allow(clippy::too_many_arguments)]
pub fn window(
    ctx: &egui::Context,
    m: &Metrics,
    id: Id,
    title: &str,
    frame: &mut Frame,
    width_u: f32,
    aspect: f32,
    cascade: usize,
    body: impl FnOnce(&mut Ui, Rect),
) -> bool {
    let screen = ctx.content_rect();
    let bar = m.u(1.4).min(screen.height() * 0.12);
    let widest = if frame.maximized {
        screen.width().min((screen.height() - bar) / aspect)
    } else {
        m.u(width_u).min(screen.width() * 0.96).min((screen.height() * 0.9 - bar) / aspect)
    };
    let width = widest.max(bar * 6.0);
    let size = vec2(width, bar + if frame.minimized { 0.0 } else { width * aspect });
    let room = (screen.size() - size).max(Vec2::splat(1.0));
    // A new window sits a step right of and below the one before it.
    let step = (cascade % 4) as f32 * 0.12;
    let at = frame.at.unwrap_or(vec2(0.3 + step, 0.25 + step));
    let min = if frame.maximized && !frame.minimized {
        screen.min + (screen.size() - size) * 0.5
    } else {
        screen.min + room * at
    };
    let rect = Rect::from_min_size(min, size);
    let mut closed = false;
    Area::new(id).order(Order::Middle).fixed_pos(min).constrain(false).fade_in(false).show(ctx, |ui| {
        // Takes the taps that would reach the screen under it.
        ui.allocate_rect(rect, Sense::click_and_drag());
        let title_bar = Rect::from_min_size(min, vec2(width, bar));
        ui.painter().rect_filled(rect.expand(2.0), 0.0, Color32::from_rgb(70, 74, 82));
        ui.painter().rect_filled(title_bar, 0.0, Color32::from_rgb(52, 56, 64));
        ui.painter().circle_filled(title_bar.left_center() + vec2(bar * 0.5, 0.0), bar * 0.14, Color32::from_rgb(250, 150, 60));
        let buttons = title_bar.right() - 3.0 * bar;
        ui.painter().with_clip_rect(Rect::from_min_max(title_bar.min, pos2(buttons, title_bar.bottom()))).text(
            title_bar.left_center() + vec2(bar * 0.9, 0.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(bar * 0.45),
            Color32::from_gray(235),
        );
        let drag = ui.interact(Rect::from_min_max(title_bar.min, pos2(buttons, title_bar.bottom())), id.with("title"), Sense::drag());
        if drag.dragged() && !(frame.maximized && !frame.minimized) {
            let moved = min + drag.drag_delta() - screen.min;
            frame.at = Some((moved / room).clamp(Vec2::ZERO, Vec2::splat(1.0)));
        }
        // Minimise, maximise, close: drawn, since the fonts have no such signs.
        let line = Stroke::new((bar * 0.06).max(1.5), Color32::WHITE);
        let d = bar * 0.18;
        for i in 0..3 {
            let r = Rect::from_min_size(pos2(buttons + i as f32 * bar, min.y), Vec2::splat(bar));
            let tapped = ui.interact(r, id.with(("button", i)), Sense::click()).clicked();
            let c = r.center();
            let p = ui.painter();
            match i {
                0 => {
                    p.line_segment([c + vec2(-d, d), c + vec2(d, d)], line);
                    frame.minimized ^= tapped;
                }
                1 => {
                    let corners = [vec2(-d, -d), vec2(d, -d), vec2(d, d), vec2(-d, d)];
                    for k in 0..4 {
                        p.line_segment([c + corners[k], c + corners[(k + 1) % 4]], line);
                    }
                    if tapped {
                        frame.maximized = !frame.maximized;
                        frame.minimized = false;
                    }
                }
                _ => {
                    p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], line);
                    p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], line);
                    closed = tapped;
                }
            }
        }
        if !frame.minimized {
            body(ui, Rect::from_min_size(min + vec2(0.0, bar), vec2(width, width * aspect)));
        }
    });
    closed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Reverb,
    Limiter,
    Eq,
}

/// An open window of a card's module, known by ids, so that it stays with its module as channels move.
#[derive(Debug)]
pub struct Open {
    pub channel_id: i32,
    pub instance_id: i32,
    pub kind: Kind,
    pub frame: Frame,
}

#[derive(Debug, Default)]
pub struct FoxWindows {
    pub list: Vec<Open>,
    /// Each channel strip's L / R peaks, by channel index, for the limiter's graph.
    pub levels: Vec<(usize, [f32; 2])>,
    /// An edit waits for the engine to be rebuilt, once the finger is up.
    pub rebuild: bool,
    /// The open sidechain menu: its channel and module ids, and its centre.
    pub key_menu: Option<(i32, i32, egui::Pos2)>,
}

impl FoxWindows {
    /// Opens the module's window; one already open shows again.
    pub fn open(&mut self, channel_id: i32, instance_id: i32, kind: Kind) {
        let same = |w: &&mut Open| w.channel_id == channel_id && w.instance_id == instance_id;
        match self.list.iter_mut().find(same) {
            Some(w) => w.frame.minimized = false,
            None => self.list.push(Open { channel_id, instance_id, kind, frame: Frame::default() }),
        }
    }
}
