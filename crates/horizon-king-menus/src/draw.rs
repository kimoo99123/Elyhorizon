//! The theme and the shapes. Colours are `0xAARRGGBB`.

use horizon_hooks::screens::Canvas;

pub const GOLD: u32 = 0xFFF9_C22B;
pub const DEEP_GOLD: u32 = 0xFFDA_9A12;
pub const WHITE: u32 = 0xFFF4_F2EC;
pub const GREY: u32 = 0xFFB9_B7B0;
pub const INK: u32 = 0xFF0B_0B0C;
pub const CARD: u32 = 0xFF16_1619;
pub const LINE: u32 = 0xFF2E_2E33;
pub const OFF: u32 = 0xFF24_2428;
const SHADE: u32 = 0xFF2B_2B2D;

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn has(&self, (px, py): (f32, f32)) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            self.w - 2.0 * by,
            self.h - 2.0 * by,
        )
    }
}

pub fn fill(canvas: &mut dyn Canvas, r: Rect, colour: u32) {
    let (x1, y1) = (r.x + r.w, r.y + r.h);
    canvas.quad([[r.x, r.y], [r.x, y1], [x1, y1], [x1, r.y]], colour);
}

pub fn panel(canvas: &mut dyn Canvas, r: Rect) {
    fill(canvas, r, LINE);
    fill(canvas, r.inset(1.0), 0xF20E_0E10);
}

pub fn centred(canvas: &mut dyn Canvas, cx: f32, y: f32, text: &str, colour: u32) {
    let w = canvas.text_width(text);
    canvas.text((cx - w / 2.0).floor(), y.floor(), text, colour, true);
}

/// `main` buttons are gold.
pub fn button(canvas: &mut dyn Canvas, r: Rect, label: &str, main: bool, hover: bool) {
    let (edge, face, ink) = match (main, hover) {
        (true, false) => (GOLD, GOLD, INK),
        (true, true) => (WHITE, GOLD, INK),
        (false, false) => (LINE, CARD, WHITE),
        (false, true) => (GOLD, CARD, GOLD),
    };
    fill(canvas, r, edge);
    fill(canvas, r.inset(1.0), face);
    let w = canvas.text_width(label);
    let (x, y) = (r.x + (r.w - w) / 2.0, r.y + (r.h - 8.0) / 2.0);
    canvas.text(x.floor(), y.floor(), label, ink, !main);
}

/// The crest, traced from the client's logo (1254 units square), drawn `size` wide.
pub fn logo(canvas: &mut dyn Canvas, cx: f32, cy: f32, size: f32) {
    type Quad = [[f32; 2]; 4];
    #[rustfmt::skip]
    const SHAPES: &[(u32, Quad)] = &[
        // Grey backing.
        (SHADE, [[310.0, 452.0], [494.0, 268.0], [494.0, 388.0], [430.0, 452.0]]),
        (SHADE, [[944.0, 452.0], [760.0, 268.0], [760.0, 388.0], [824.0, 452.0]]),
        (SHADE, [[166.0, 550.0], [236.0, 710.0], [428.0, 898.0], [390.0, 768.0]]),
        (SHADE, [[390.0, 768.0], [552.0, 768.0], [552.0, 1008.0], [428.0, 898.0]]),
        (SHADE, [[1088.0, 550.0], [1018.0, 710.0], [826.0, 898.0], [864.0, 764.0]]),
        (SHADE, [[864.0, 764.0], [706.0, 870.0], [705.0, 1008.0], [826.0, 898.0]]),
        // Top spike.
        (GOLD, [[627.0, 118.0], [528.0, 252.0], [528.0, 442.0], [627.0, 328.0]]),
        (DEEP_GOLD, [[627.0, 118.0], [627.0, 328.0], [728.0, 442.0], [728.0, 252.0]]),
        // Wings.
        (GOLD, [[131.0, 470.0], [421.0, 470.0], [355.0, 570.0], [235.0, 570.0]]),
        (GOLD, [[235.0, 570.0], [355.0, 570.0], [517.0, 742.0], [402.0, 742.0]]),
        (GOLD, [[1124.0, 470.0], [834.0, 470.0], [902.0, 570.0], [1010.0, 570.0]]),
        (GOLD, [[902.0, 570.0], [1010.0, 570.0], [890.0, 702.0], [820.0, 732.0]]),
        // Outer diamond.
        (GOLD, [[528.0, 442.0], [578.0, 442.0], [465.0, 570.0], [405.0, 570.0]]),
        (GOLD, [[405.0, 570.0], [465.0, 570.0], [600.0, 712.0], [578.0, 768.0]]),
        (DEEP_GOLD, [[678.0, 450.0], [728.0, 442.0], [850.0, 570.0], [790.0, 570.0]]),
        (DEEP_GOLD, [[790.0, 570.0], [850.0, 570.0], [655.0, 760.0], [655.0, 712.0]]),
        // Stem.
        (GOLD, [[540.0, 738.0], [600.0, 712.0], [604.0, 862.0], [580.0, 1032.0]]),
        (GOLD, [[604.0, 862.0], [820.0, 660.0], [890.0, 702.0], [682.0, 866.0]]),
        (GOLD, [[580.0, 860.0], [682.0, 860.0], [627.0, 935.0], [580.0, 1032.0]]),
        (DEEP_GOLD, [[627.0, 890.0], [682.0, 860.0], [682.0, 1020.0], [627.0, 1105.0]]),
        (GOLD, [[580.0, 1032.0], [627.0, 935.0], [627.0, 1105.0], [627.0, 1105.0]]),
        // Inner chevron.
        (GOLD, [[627.0, 436.0], [515.0, 570.0], [557.0, 621.0], [627.0, 552.0]]),
        (DEEP_GOLD, [[627.0, 436.0], [627.0, 552.0], [698.0, 621.0], [742.0, 570.0]]),
    ];
    let k = size / 1000.0;
    for (colour, points) in SHAPES {
        canvas.quad(
            points.map(|[x, y]| [cx + (x - 627.0) * k, cy + (y - 612.0) * k]),
            *colour,
        );
    }
}

// ---- richer styling: gradients, shadows, switches, cards --------------------------------

pub const fn argb(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_be_bytes([a, r, g, b])
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ar = (a >> 16) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = (a & 0xFF) as f32;
    let br = (b >> 16) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = (b & 0xFF) as f32;
    let r = (ar + (br - ar) * t).round() as u32;
    let g = (ag + (bg - ag) * t).round() as u32;
    let bl = (ab + (bb - ab) * t).round() as u32;
    (r << 16) | (g << 8) | bl
}

/// A vertical gradient in `steps` bands (one quad each, so it stays cheap).
pub fn vgrad(canvas: &mut dyn Canvas, r: Rect, top: u32, bottom: u32, steps: u32) {
    let steps = steps.max(1);
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let y = r.y + r.h * t0;
        let h = r.h * (t1 - t0) + 1.0;
        fill(canvas, Rect::new(r.x, y, r.w, h), mix(top, bottom, t0));
    }
}

/// A horizontal gradient, same idea.
pub fn hgrad(canvas: &mut dyn Canvas, r: Rect, left: u32, right: u32, steps: u32) {
    let steps = steps.max(1);
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let x = r.x + r.w * t0;
        let w = r.w * (t1 - t0) + 1.0;
        fill(canvas, Rect::new(x, r.y, w, r.h), mix(left, right, t0));
    }
}

/// A soft shadow: a few translucent dark bands offset down-right.
pub fn shadow(canvas: &mut dyn Canvas, r: Rect, blur: f32, alpha: u8) {
    for i in 0..6 {
        let t = i as f32 / 6.0;
        let off = blur * t;
        let a = (alpha as f32 * (1.0 - t) / 6.0).round() as u8;
        fill(
            canvas,
            Rect::new(r.x + off, r.y + off, r.w, r.h),
            argb(0, 0, 0, a),
        );
    }
}

/// A panel: gradient face, gold hairline, shadow, and an optional accent line on top.
pub fn panel2(canvas: &mut dyn Canvas, r: Rect, accent: u32) {
    shadow(canvas, r, 18.0, 110);
    vgrad(canvas, r, 0xFF1C_1A20, 0xFF0E_0E13, 24);
    fill(canvas, Rect::new(r.x, r.y, r.w, 1.0), accent);
    fill(
        canvas,
        Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0),
        0xFF2C_2C36,
    );
    fill(canvas, Rect::new(r.x, r.y, 1.0, r.h), 0xFF2C_2C36);
    fill(
        canvas,
        Rect::new(r.x + r.w - 1.0, r.y, 1.0, r.h),
        0xFF2C_2C36,
    );
}

/// A primary (gold) or secondary button with a hover lift. Returns the rect actually drawn.
#[allow(clippy::too_many_arguments)]
pub fn cta(
    canvas: &mut dyn Canvas,
    r: Rect,
    label: &str,
    main: bool,
    hover: bool,
    accent: u32,
) -> Rect {
    let lifted = if hover { 1.0 } else { 0.0 };
    let rr = Rect::new(r.x, r.y - lifted, r.w, r.h);
    if hover {
        shadow(canvas, rr, 10.0, 90);
    }
    if main {
        if hover {
            hgrad(canvas, rr, 0xFFFF_D766, 0xFFFF_A812, 16);
        } else {
            hgrad(canvas, rr, 0xFFE9_A812, 0xFFD9_9612, 16);
        }
        fill(canvas, Rect::new(rr.x, rr.y, rr.w, 1.0), 0xFFFF_E08A);
        draw_centred(canvas, rr, label, 0xFF17_1100);
    } else {
        let face = if hover { 0xFF2A_2932 } else { 0xFF1B_1A21 };
        vgrad(canvas, rr, face, mix(face, 0xFF0B_0B0C, 0.4), 8);
        fill(canvas, Rect::new(rr.x, rr.y, rr.w, 1.0), 0xFF3A_3945);
        fill(
            canvas,
            Rect::new(rr.x, rr.y + rr.h - 1.0, rr.w, 1.0),
            0xFF14_1418,
        );
        if hover {
            fill(canvas, Rect::new(rr.x, rr.y, 3.0, rr.h), accent);
        }
        draw_centred(
            canvas,
            rr,
            label,
            if hover { 0xFFF2_F2F4 } else { 0xFFC9_C7CF },
        );
    }
    rr
}

fn draw_centred(canvas: &mut dyn Canvas, r: Rect, label: &str, ink: u32) {
    let w = canvas.text_width(label);
    let x = (r.x + (r.w - w) / 2.0).floor();
    let y = (r.y + (r.h - 8.0) / 2.0).floor();
    canvas.text(x, y, label, ink, true);
}

/// A toggle switch: track, knob, and a gold glow when on.
pub fn toggle(canvas: &mut dyn Canvas, r: Rect, on: bool, hover: bool, accent: u32) {
    if hover && !on {
        fill(
            canvas,
            Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0),
            0xFF2C_2C36,
        );
    }
    if on {
        vgrad(canvas, r, 0xFFC4_8A12, 0xFFFA_C22B, 8);
        fill(canvas, Rect::new(r.x, r.y, r.w, 1.0), 0xFFFF_E08A);
        if hover {
            fill(canvas, r, argb(255, 255, 255, 26));
        }
    } else {
        fill(canvas, r, 0xFF34_333D);
    }
    let knob_x = if on { r.x + r.w - 19.0 } else { r.x + 3.0 };
    fill(
        canvas,
        Rect::new(knob_x, r.y + 3.0, 16.0, 16.0),
        if on { 0xFFFFFFFF } else { 0xFFB9_B7B0 },
    );
    let _ = accent;
}

/// A mod card: its own accent, icon chip, name, description and a switch slot.
/// `hit` is where a click opens the settings; the switch is drawn over the right edge.
#[allow(clippy::too_many_arguments)]
pub fn mod_card(
    canvas: &mut dyn Canvas,
    r: Rect,
    modname: &str,
    desc: &str,
    icon: &str,
    accent: u32,
    on: bool,
    hover: bool,
    selected: bool,
    switch: Rect,
    is_on: bool,
    switch_hover: bool,
) -> Rect {
    if hover || selected {
        shadow(canvas, r, 12.0, 100);
    }
    if selected {
        vgrad(canvas, r, 0xFF3A_2F12, 0xFF19_171B, 12);
    } else if hover {
        vgrad(canvas, r, 0xFF22_2129, 0xFF17_161C, 12);
    } else {
        vgrad(canvas, r, 0xFF1E_1D24, 0xFF14_1319, 12);
    }
    let edge = if selected || hover {
        accent
    } else {
        0xFF12_1218
    };
    fill(canvas, r, edge);
    fill(
        canvas,
        r.inset(1.0),
        if selected { 0xFF24_1F10 } else { 0xFF17_161C },
    );
    fill(
        canvas,
        Rect::new(r.x, r.y, 3.0, r.h),
        if on { accent } else { 0xFF2C_2C36 },
    );
    let ic = Rect::new(r.x + 10.0, r.y + (r.h - 30.0) / 2.0, 30.0, 30.0);
    fill(
        canvas,
        ic,
        if on {
            argb(250, 194, 43, 34)
        } else {
            argb(255, 255, 255, 12)
        },
    );
    let iw = canvas.text_width(icon);
    canvas.text(
        (ic.x + (ic.w - iw) / 2.0).floor(),
        (ic.y + (ic.h - 9.0) / 2.0).floor(),
        icon,
        if on { accent } else { 0xFF8D_8D99 },
        false,
    );
    let tx = r.x + 48.0;
    canvas.text(tx, r.y + 11.0, modname, 0xFFF2_F2F4, false);
    let max_w = r.w - 56.0;
    let shown = if canvas.text_width(desc) > max_w {
        let mut cut = desc;
        while !cut.is_empty() && canvas.text_width(cut) > max_w {
            cut = &cut[..cut.len() - 1];
        }
        format!("{cut}…")
    } else {
        desc.to_string()
    };
    canvas.text(tx, r.y + 31.0, &shown, 0xFF8D_8D99, false);
    toggle(canvas, switch, is_on, switch_hover, accent);
    r
}
