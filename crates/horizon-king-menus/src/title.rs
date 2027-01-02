//! The start menu: the zip's home screen in a 1100x700 design space, scaled to the HUD.
//! Left click maps to [`Action`]; the client calls [`draw`] each frame and [`hit`] on click.

use crate::draw::{Rect, argb, cta, fill, logo, shadow};
use horizon_hooks::screens::Canvas;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Singleplayer,
    Multiplayer,
    ModsAndCosmetics,
    Options,
    Quit,
}

const W: f32 = 1100.0;
const H: f32 = 700.0;

struct Space {
    s: f32,
    ox: f32,
    oy: f32,
}

impl Space {
    fn new(w: f32, h: f32) -> Self {
        let s = (w / W).min(h / H);
        Self {
            s,
            ox: (w - W * s) / 2.0,
            oy: (h - H * s) / 2.0,
        }
    }
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(
            self.ox + x * self.s,
            self.oy + y * self.s,
            w * self.s,
            h * self.s,
        )
    }
    fn design(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.ox) / self.s, (p.1 - self.oy) / self.s)
    }
}

fn opened() -> &'static Instant {
    static ONCE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    ONCE.get_or_init(Instant::now)
}

fn fade() -> f32 {
    (opened().elapsed().as_secs_f32() / 0.25).min(1.0)
}

pub fn buttons(w: f32, h: f32) -> [(Action, Rect, &'static str); 5] {
    let sp = Space::new(w, h);
    [
        (
            Action::Singleplayer,
            sp.r(88.0, 304.0, 320.0, 52.0),
            "▶ SINGLEPLAYER",
        ),
        (
            Action::Multiplayer,
            sp.r(88.0, 370.0, 320.0, 49.0),
            "MULTIPLAYER",
        ),
        (
            Action::ModsAndCosmetics,
            sp.r(88.0, 433.0, 320.0, 49.0),
            "MODS AND COSMETICS",
        ),
        (Action::Options, sp.r(88.0, 496.0, 153.0, 49.0), "OPTIONS"),
        (Action::Quit, sp.r(255.0, 496.0, 153.0, 49.0), "QUIT"),
    ]
}

pub fn hit(size: (f32, f32), cursor: (f32, f32)) -> Option<Action> {
    let sp = Space::new(size.0, size.1);
    let (x, y) = sp.design(cursor);
    buttons(size.0, size.1)
        .into_iter()
        .find(|(_, r, _)| r.has((x, y)))
        .map(|(a, ..)| a)
}

pub fn draw(canvas: &mut dyn Canvas, player: &str) {
    let (w, h) = canvas.size();
    let cursor = canvas.cursor();
    let sp = Space::new(w, h);
    let f = fade();
    let float = ((opened().elapsed().as_secs_f32()).sin() * 10.0) * sp.s;

    // background
    fill(canvas, sp.r(0.0, 0.0, W, H), argb(8, 8, 11, 255));
    // gold diagonal band (the 112deg wash) and a warm radial glow
    fill(canvas, sp.r(0.0, 0.0, W * 0.55, H), argb(250, 194, 43, 12));
    fill(
        canvas,
        sp.r(W * 0.52, 0.0, W * 0.48, H),
        argb(250, 194, 43, 18),
    );
    // right-side warm glow behind the crest
    fill(
        canvas,
        sp.r(W * 0.60, 0.0, W * 0.40, H),
        argb(90, 67, 14, 90),
    );

    // crest, floating gently
    let crest_size = (H * 0.56).min(W * 0.40);
    logo(canvas, W * 0.74, H / 2.0 + float, crest_size);

    // account card, top right
    let card = sp.r(947.0, 24.0, 125.0, 54.0);
    shadow(canvas, card, 12.0, 80);
    fill(canvas, card, argb(255, 255, 255, 12));
    fill(
        canvas,
        Rect::new(card.x, card.y, card.w, 1.0),
        argb(255, 255, 255, 24),
    );
    fill(
        canvas,
        Rect::new(card.x, card.y + card.h - 1.0, card.w, 1.0),
        argb(255, 255, 255, 18),
    );
    canvas.text(
        (card.x + 19.0).floor(),
        (card.y + 11.0).floor(),
        player,
        argb(242, 242, 244, (255.0 * f) as u8),
        false,
    );
    canvas.text(
        (card.x + 19.0).floor(),
        (card.y + 28.0).floor(),
        "Offline account",
        argb(141, 141, 153, (255.0 * f) as u8),
        false,
    );

    // nav column
    let x = 88.0;
    canvas.text(
        sp.r(x, 155.0, 320.0, 86.0).x.floor(),
        sp.r(x, 155.0, 320.0, 86.0).y.floor(),
        "KING",
        argb(242, 242, 244, (255.0 * f) as u8),
        false,
    );
    canvas.text(
        sp.r(x, 212.0, 320.0, 29.0).x.floor(),
        sp.r(x, 212.0, 320.0, 29.0).y.floor(),
        "CLIENT",
        argb(250, 194, 43, (255.0 * f) as u8),
        false,
    );
    // "Play like a king" with a gold left bar
    fill(canvas, sp.r(x, 262.0, 3.0, 17.0), argb(250, 194, 43, 255));
    canvas.text(
        sp.r(x + 13.0, 255.0, 320.0, 17.0).x.floor(),
        sp.r(x + 13.0, 255.0, 320.0, 17.0).y.floor(),
        "Play like a king",
        argb(141, 141, 153, (255.0 * f) as u8),
        false,
    );

    for (action, r, label) in buttons(w, h) {
        let main = action == Action::Singleplayer;
        let hover = r.has(sp.design(cursor));
        let rr = cta(canvas, r, label, main, hover, argb(250, 194, 43, 255));
        let _ = rr;
    }
    canvas.foreground();
}
