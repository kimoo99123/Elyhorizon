//! King Client menus, laid out on a 1100x700 canvas exactly like the design.
//! The host scales that canvas to the window and implements `Painter`.
use super::art::{self, Art};
use horizon_king_menus::data::{Kind, MODS};

pub const W: f32 = 1100.0;
pub const H: f32 = 700.0;
const GOLD: u32 = 0xFFFA_C22B;
const GOLD_HI: u32 = 0xFFFF_D766;
const GOLD_LO: u32 = 0xFFE9_A812;
const TEXT: u32 = 0xFFF2_F2F4;
const DIM: u32 = 0xFF8D_8D99;
const DARK: u32 = 0xFF17_1100;
const LINE: u32 = 0x14FF_FFFF;

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    fn grow(self, n: f32) -> Self {
        Rect::new(self.x - n, self.y - n, self.w + 2.0 * n, self.h + 2.0 * n)
    }
}
pub type Vertex = ([f32; 2], u32);
pub trait Painter {
    fn triangles(&mut self, t: &[[Vertex; 3]]);
    /// `y` is the vertical middle; `x` is the left edge, or the middle when `centered`.
    fn text(&mut self, x: f32, y: f32, text: &str, argb: u32, size: f32, centered: bool);
    fn clip(&mut self, r: Option<Rect>);
    /// Pictures keep their own colours.
    fn raw(&mut self, _on: bool) {}
}

pub const ACCENTS: [(&str, u32); 6] = [
    ("Gold", 0xFFFAC22B),
    ("Red", 0xFFFF4D5E),
    ("Blue", 0xFF3FA9FF),
    ("Green", 0xFF35D07F),
    ("Purple", 0xFFA66BFF),
    ("White", 0xFFE8E8F0),
];
/// name, base colour, top light
pub const BACKGROUNDS: [(&str, u32, u32); 5] = [
    ("Royal", 0xFF08080B, 0x2E6B4F0C),
    ("Night blue", 0xFF070B18, 0x661B3C8C),
    ("Purple", 0xFF0F0818, 0x665A2296),
    ("Crimson", 0xFF140609, 0x668C1426),
    ("Pure black", 0xFF000000, 0x00000000),
];

/// Applies the accent colour to everything gold (not to pictures) and shifts a panel sideways.
struct Skin<'a> {
    inner: &'a mut dyn Painter,
    accent: u32,
    dx: f32,
    raw: bool,
}
impl Skin<'_> {
    fn color(&self, c: u32) -> u32 {
        let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
        if self.raw || self.accent == GOLD || !(r >= g && g > b && r - b > 60) {
            return c;
        }
        let f = |s: u32| (((self.accent >> s) & 255) * r / 250).min(255) << s;
        (c & 0xFF00_0000) | f(16) | f(8) | f(0)
    }
}
impl Skin<'_> {
    fn triangles(&mut self, t: &[[Vertex; 3]]) {
        let out: Vec<_> = t
            .iter()
            .map(|tri| tri.map(|(p, c)| ([p[0] + self.dx, p[1]], self.color(c))))
            .collect();
        self.inner.triangles(&out);
    }
}
impl Painter for Skin<'_> {
    fn triangles(&mut self, t: &[[Vertex; 3]]) {
        Skin::triangles(self, t)
    }
    fn text(&mut self, x: f32, y: f32, text: &str, c: u32, size: f32, centered: bool) {
        let c = self.color(c);
        self.inner.text(x + self.dx, y, text, c, size, centered);
    }
    fn clip(&mut self, r: Option<Rect>) {
        self.inner
            .clip(r.map(|r| Rect::new(r.x + self.dx, r.y, r.w, r.h)));
    }
    fn raw(&mut self, on: bool) {
        self.raw = on;
    }
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f =
        |s: u32| ((((a >> s) & 255) as f32 * (1.0 - t) + ((b >> s) & 255) as f32 * t) as u32) << s;
    f(24) | f(16) | f(8) | f(0)
}
/// Points around a rounded rectangle, clockwise.
fn outline(r: Rect, rad: f32) -> Vec<[f32; 2]> {
    let rad = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let mut out = Vec::with_capacity(28);
    for (cx, cy, start) in [
        (r.x + r.w - rad, r.y + rad, -90.0f32),
        (r.x + r.w - rad, r.y + r.h - rad, 0.0),
        (r.x + rad, r.y + r.h - rad, 90.0),
        (r.x + rad, r.y + rad, 180.0),
    ] {
        for i in 0..=6 {
            let a = (start + i as f32 * 15.0).to_radians();
            out.push([cx + rad * a.cos(), cy + rad * a.sin()]);
        }
    }
    out
}
/// A rounded rectangle with a top-to-bottom gradient.
fn round(p: &mut dyn Painter, r: Rect, rad: f32, top: u32, bottom: u32) {
    let pts = outline(r, rad);
    let v = |q: [f32; 2]| (q, mix(top, bottom, ((q[1] - r.y) / r.h).clamp(0.0, 1.0)));
    let c = v([r.x + r.w / 2.0, r.y + r.h / 2.0]);
    let tris: Vec<_> = (0..pts.len())
        .map(|i| [c, v(pts[i]), v(pts[(i + 1) % pts.len()])])
        .collect();
    p.triangles(&tris);
}
/// A band from `inner` to `outer`, fading between two colours. Used for borders and glow.
fn ring(p: &mut dyn Painter, a: Rect, ra: f32, ca: u32, b: Rect, rb: f32, cb: u32) {
    let (i, o) = (outline(a, ra), outline(b, rb));
    let mut tris = Vec::with_capacity(i.len() * 2);
    for k in 0..i.len() {
        let n = (k + 1) % i.len();
        tris.push([(i[k], ca), (o[k], cb), (o[n], cb)]);
        tris.push([(i[k], ca), (o[n], cb), (i[n], ca)]);
    }
    p.triangles(&tris);
}
fn glow(p: &mut dyn Painter, r: Rect, rad: f32, size: f32, argb: u32) {
    ring(
        p,
        r,
        rad,
        argb,
        r.grow(size),
        rad + size,
        argb & 0x00FF_FFFF,
    );
}
fn border(p: &mut dyn Painter, r: Rect, rad: f32, argb: u32) {
    ring(p, r.grow(-1.0), rad - 1.0, argb, r, rad, argb);
}
fn quad(p: &mut dyn Painter, q: [[f32; 2]; 4], c: [u32; 4]) {
    p.triangles(&[
        [(q[0], c[0]), (q[1], c[1]), (q[2], c[2])],
        [(q[0], c[0]), (q[2], c[2]), (q[3], c[3])],
    ]);
}
fn fill(p: &mut dyn Painter, r: Rect, c: u32) {
    quad(
        p,
        [
            [r.x, r.y],
            [r.x + r.w, r.y],
            [r.x + r.w, r.y + r.h],
            [r.x, r.y + r.h],
        ],
        [c; 4],
    );
}
fn picture(p: &mut dyn Painter, a: &Art, r: Rect, tint: Option<u32>) {
    let (sx, sy) = (r.w / a.w as f32, r.h / a.h as f32);
    // The logo follows the accent colour; capes and hats keep theirs.
    p.raw(a.w != art::LOGO.w);
    for &(x, y, n, c) in a.runs {
        fill(
            p,
            Rect::new(r.x + x as f32 * sx, r.y + y as f32 * sy, n as f32 * sx, sy),
            tint.unwrap_or(c),
        );
    }
    p.raw(false);
}
fn art_of(name: &str) -> Option<&'static Art> {
    Some(match name {
        "King Crest" => &art::CREST,
        "Ice" => &art::ICE,
        "Ramadan" => &art::RAMADAN,
        "Galaxy" => &art::GALAXY,
        "Fire" => &art::FIRE,
        "Royal Cape" => &art::ROYAL,
        "Tarboosh" => &art::TARBOOSH,
        "Headphones" => &art::HEADPHONES,
        "Fire Crown" => &art::FIRE_CROWN,
        "Ice Crown" => &art::ICE_CROWN,
        "Royal Crown" => &art::ROYAL_CROWN,
        _ => return None,
    })
}
/// The category icons on the mod cards.
fn icon(p: &mut dyn Painter, category: &str, x: f32, y: f32, c: u32) {
    match category {
        "Combat" => {
            quad(
                p,
                [
                    [x - 8.0, y - 6.0],
                    [x - 6.0, y - 8.0],
                    [x + 8.0, y + 6.0],
                    [x + 6.0, y + 8.0],
                ],
                [c; 4],
            );
            quad(
                p,
                [
                    [x + 6.0, y - 8.0],
                    [x + 8.0, y - 6.0],
                    [x - 6.0, y + 8.0],
                    [x - 8.0, y + 6.0],
                ],
                [c; 4],
            );
        }
        "Player" => {
            round(p, Rect::new(x - 4.0, y - 9.0, 8.0, 8.0), 4.0, c, c);
            quad(
                p,
                [
                    [x - 4.0, y],
                    [x + 4.0, y],
                    [x + 8.0, y + 9.0],
                    [x - 8.0, y + 9.0],
                ],
                [c; 4],
            );
        }
        "Info" => {
            fill(p, Rect::new(x - 2.0, y - 9.0, 4.0, 4.0), c);
            fill(p, Rect::new(x - 2.0, y - 2.0, 4.0, 11.0), c);
        }
        _ => quad(
            p,
            [[x, y - 9.0], [x + 9.0, y], [x, y + 9.0], [x - 9.0, y]],
            [c; 4],
        ),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Title,
    Menu,
    Mods,
    Settings(usize),
    Wardrobe,
    Appearance,
    Accounts,
}
pub struct Item {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub locked: bool,
    pub note: String,
}
#[derive(Clone)]
pub enum Event {
    Singleplayer,
    Multiplayer,
    Options,
    Quit,
    Close,
    EditHud,
    RedeemCode,
    Equip(String),
    Unequip(String),
    Account(String),
    Changed,
}
#[derive(Clone)]
enum Act {
    Go(Screen),
    Emit(Event),
    Cat(usize),
    View(usize),
    Tab(usize),
    Enable(usize),
    Toggle(usize, usize),
    Cycle(usize, usize, i32),
    Reset(usize),
    Wear(usize),
    Try(usize),
    Turn,
    Accent(usize),
    Background(usize),
    Pick(usize),
    AddAccount,
}

const CATS: [&str; 5] = ["All", "Combat", "Player", "Info", "Visual"];
const TABS: [(&str, &str); 4] = [
    ("Capes", "back"),
    ("Hats", "head"),
    ("Auras", "aura"),
    ("Emotes", "emote"),
];

pub struct Ui {
    pub screen: Screen,
    pub enabled: Vec<bool>,
    pub values: Vec<Vec<usize>>,
    pub items: Vec<Item>,
    pub equipped: Vec<String>,
    pub search: String,
    pub view: usize,
    pub accent: usize,
    pub background_id: usize,
    pub accounts: Vec<String>,
    pub account: usize,
    pub new_name: String,
    /// Items being tried on in the preview, by index.
    tried: Vec<usize>,
    back_view: bool,
    cat: usize,
    tab: usize,
    scroll: f32,
    max_scroll: f32,
    mouse: (f32, f32),
    hits: Vec<(Rect, Act)>,
}

fn default_values(m: usize) -> Vec<usize> {
    MODS[m]
        .rows
        .iter()
        .map(|(_, k)| match k {
            Kind::Toggle(b) => *b as usize,
            Kind::Cycle(_, i) => *i,
        })
        .collect()
}

impl Ui {
    pub fn new() -> Self {
        Ui {
            screen: Screen::Title,
            enabled: MODS.iter().map(|m| m.on).collect(),
            values: (0..MODS.len()).map(default_values).collect(),
            items: Vec::new(),
            equipped: Vec::new(),
            search: String::new(),
            view: 0,
            accent: 0,
            background_id: 0,
            accounts: vec!["Steve".into()],
            account: 0,
            new_name: String::new(),
            tried: Vec::new(),
            back_view: true,
            cat: 0,
            tab: 0,
            scroll: 0.0,
            max_scroll: 0.0,
            mouse: (0.0, 0.0),
            hits: Vec::new(),
        }
    }

    fn over(&self, r: Rect) -> bool {
        r.contains(self.mouse.0, self.mouse.1)
    }

    fn button(
        &mut self,
        p: &mut dyn Painter,
        r: Rect,
        label: &str,
        gold: bool,
        size: f32,
        act: Act,
    ) {
        let hover = self.over(r);
        let r2 = if hover {
            Rect::new(r.x, r.y - 1.0, r.w, r.h)
        } else {
            r
        };
        if gold {
            glow(p, r2, 10.0, 16.0, 0x55FA_C22B);
            round(p, r2, 10.0, GOLD_HI, GOLD_LO);
            border(p, r2, 10.0, 0xFFFF_E08A);
        } else {
            round(p, r2, 10.0, 0xFF27_262E, 0xFF1B_1A21);
            border(p, r2, 10.0, if hover { GOLD } else { LINE });
        }
        p.text(
            r2.x + r2.w / 2.0,
            r2.y + r2.h / 2.0,
            label,
            if gold { DARK } else { TEXT },
            size,
            true,
        );
        self.hits.push((r, act));
    }

    /// A menu button with its label on the left, as on the start screen.
    fn wide(&mut self, p: &mut dyn Painter, r: Rect, label: &str, gold: bool, act: Act) {
        self.button(p, r, "", gold, 14.0, act);
        p.text(
            r.x + 20.0,
            r.y + r.h / 2.0,
            label,
            if gold { DARK } else { TEXT },
            if gold { 17.0 } else { 14.0 },
            false,
        );
    }

    fn switch(&mut self, p: &mut dyn Painter, x: f32, y: f32, on: bool, act: Act) {
        let r = Rect::new(x, y, 40.0, 22.0);
        if on {
            glow(p, r, 11.0, 8.0, 0x55FA_C22B);
        }
        round(
            p,
            r,
            11.0,
            if on { 0xFFE9_B21C } else { 0xFF34_333D },
            if on { 0xFFC4_8A12 } else { 0xFF34_333D },
        );
        let knob = Rect::new(if on { x + 20.0 } else { x + 2.0 }, y + 2.0, 18.0, 18.0);
        round(
            p,
            knob,
            9.0,
            if on { 0xFFFF_FFFF } else { 0xFFAA_AAAA },
            if on { 0xFFFF_FFFF } else { 0xFFAA_AAAA },
        );
        self.hits.push((r, act));
    }

    fn background(&self, p: &mut dyn Painter) {
        let (_, base, light) = BACKGROUNDS[self.background_id % BACKGROUNDS.len()];
        p.raw(true);
        fill(p, Rect::new(0.0, 0.0, W, H), base);
        // Warm light from the top and the faint diagonal pattern.
        round(
            p,
            Rect::new(W * 0.2, -260.0, W * 0.6, 520.0),
            260.0,
            light,
            light & 0x00FF_FFFF,
        );
        p.raw(false);
        for i in -8..32 {
            let x = i as f32 * 46.0;
            quad(
                p,
                [[x, 0.0], [x + 1.0, 0.0], [x + 405.0, H], [x + 404.0, H]],
                [0x05FF_FFFF; 4],
            );
            quad(
                p,
                [[x + 405.0, 0.0], [x + 406.0, 0.0], [x + 1.0, H], [x, H]],
                [0x05FF_FFFF; 4],
            );
        }
    }

    fn panel(&self, p: &mut dyn Painter, r: Rect) {
        glow(p, r, 18.0, 46.0, 0x24FA_C22B);
        round(p, r, 18.0, 0xF81C_1A20, 0xFA0E_0E13);
        border(p, r, 18.0, 0x44FA_C22B);
        let (x, w) = (r.x + r.w * 0.12, r.w * 0.38);
        quad(
            p,
            [
                [x, r.y - 1.0],
                [x + w, r.y - 1.0],
                [x + w, r.y + 2.0],
                [x, r.y + 2.0],
            ],
            [0x00FA_C22B, GOLD, GOLD, 0x00FA_C22B],
        );
        quad(
            p,
            [
                [x + w, r.y - 1.0],
                [x + 2.0 * w, r.y - 1.0],
                [x + 2.0 * w, r.y + 2.0],
                [x + w, r.y + 2.0],
            ],
            [GOLD, 0x00FA_C22B, 0x00FA_C22B, GOLD],
        );
    }

    fn header(&mut self, p: &mut dyn Painter, r: Rect, title: &str, sub: &str, back: Screen) {
        let (x, y) = (r.x + 23.0, r.y + 23.0);
        picture(p, &art::LOGO, Rect::new(x, y + 1.0, 36.0, 36.0), None);
        p.text(
            x + 46.0,
            y + if sub.is_empty() { 18.0 } else { 11.0 },
            title,
            TEXT,
            19.0,
            false,
        );
        if !sub.is_empty() {
            p.text(x + 46.0, y + 30.0, sub, DIM, 12.0, false);
        }
        self.button(
            p,
            Rect::new(r.x + r.w - 94.0, y + 2.0, 71.0, 35.0),
            "BACK",
            false,
            13.0,
            Act::Go(back),
        );
        fill(p, Rect::new(x, y + 50.0, r.w - 46.0, 1.0), 0x33FA_C22B);
    }

    pub fn draw(&mut self, p: &mut dyn Painter, mouse: (f32, f32)) {
        self.mouse = mouse;
        self.hits.clear();
        self.max_scroll = 0.0;
        let mut skin = Skin {
            inner: p,
            accent: ACCENTS[self.accent % ACCENTS.len()].1,
            dx: 0.0,
            raw: false,
        };
        let p = &mut skin;
        self.background(p);
        match self.screen {
            Screen::Appearance => self.appearance(p),
            Screen::Accounts => self.accounts_screen(p),
            Screen::Title => self.title(p),
            Screen::Menu => self.menu(p),
            Screen::Mods => self.mods(p),
            Screen::Settings(m) => self.settings(p, m),
            Screen::Wardrobe => {
                self.preview(p);
                // The wardrobe panel moves left to make room for the preview.
                p.dx = -147.0;
                self.mouse.0 += 147.0;
                let first = self.hits.len();
                self.wardrobe(p);
                for (r, _) in &mut self.hits[first..] {
                    r.x -= 147.0;
                }
                p.dx = 0.0;
            }
        }
    }

    fn title(&mut self, p: &mut dyn Painter) {
        quad(
            p,
            [[733.0, 0.0], [747.0, 0.0], [464.0, H], [450.0, H]],
            [0x14FA_C22B; 4],
        );
        quad(
            p,
            [[747.0, 0.0], [W, 0.0], [W, H], [464.0, H]],
            [0x08FA_C22B; 4],
        );
        glow(
            p,
            Rect::new(753.0, 300.0, 100.0, 100.0),
            50.0,
            320.0,
            0x445A_430E,
        );
        p.text(88.0, 184.0, "KING", TEXT, 60.0, false);
        p.text(88.0, 226.0, "C L I E N T", GOLD, 30.0, false);
        fill(p, Rect::new(88.0, 255.0, 3.0, 18.0), GOLD);
        p.text(101.0, 264.0, "Play like a king", DIM, 14.0, false);
        self.wide(
            p,
            Rect::new(88.0, 304.0, 320.0, 52.0),
            "> SINGLEPLAYER",
            true,
            Act::Emit(Event::Singleplayer),
        );
        self.wide(
            p,
            Rect::new(88.0, 370.0, 320.0, 49.0),
            "MULTIPLAYER",
            false,
            Act::Emit(Event::Multiplayer),
        );
        self.wide(
            p,
            Rect::new(88.0, 433.0, 320.0, 49.0),
            "MODS AND COSMETICS",
            false,
            Act::Go(Screen::Menu),
        );
        self.wide(
            p,
            Rect::new(88.0, 496.0, 153.0, 49.0),
            "OPTIONS",
            false,
            Act::Emit(Event::Options),
        );
        self.wide(
            p,
            Rect::new(255.0, 496.0, 153.0, 49.0),
            "QUIT",
            false,
            Act::Emit(Event::Quit),
        );
        glow(
            p,
            Rect::new(763.0, 309.0, 80.0, 80.0),
            40.0,
            210.0,
            0x38FA_C22B,
        );
        picture(p, &art::LOGO, Rect::new(594.0, 140.0, 418.0, 418.0), None);
        let b = Rect::new(900.0, 24.0, 172.0, 54.0);
        round(p, b, 12.0, 0x18FF_FFFF, 0x0CFF_FFFF);
        border(p, b, 12.0, if self.over(b) { GOLD } else { LINE });
        let name = self.accounts[self.account.min(self.accounts.len() - 1)].clone();
        p.text(918.0, 42.0, &name, TEXT, 14.0, false);
        p.text(918.0, 61.0, "Switch account", DIM, 12.0, false);
        self.hits.push((b, Act::Go(Screen::Accounts)));
    }

    fn menu(&mut self, p: &mut dyn Painter) {
        let r = Rect::new(380.0, 80.0, 340.0, 540.0);
        self.panel(p, r);
        picture(p, &art::LOGO, Rect::new(490.0, 96.0, 120.0, 120.0), None);
        p.text(550.0, 245.0, "K I N G   C L I E N T", GOLD_HI, 20.0, true);
        for (i, (label, act)) in [
            ("MODS", Act::Go(Screen::Mods)),
            ("WARDROBE", Act::Go(Screen::Wardrobe)),
            ("APPEARANCE", Act::Go(Screen::Appearance)),
            ("ACCOUNTS", Act::Go(Screen::Accounts)),
            ("EDIT HUD", Act::Emit(Event::EditHud)),
            ("CLOSE", Act::Emit(Event::Close)),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                p,
                Rect::new(402.0, 272.0 + i as f32 * 55.0, 296.0, 43.0),
                label,
                i == 0,
                14.0,
                act,
            );
        }
    }

    fn appearance(&mut self, p: &mut Skin) {
        let r = Rect::new(187.0, 110.0, 726.0, 470.0);
        self.panel(p, r);
        self.header(p, r, "A P P E A R A N C E", "", Screen::Menu);
        p.text(214.0, 214.0, "Accent colour", TEXT, 14.0, false);
        for (i, (name, c)) in ACCENTS.iter().enumerate() {
            let b = Rect::new(210.0 + i as f32 * 115.0, 232.0, 105.0, 80.0);
            round(p, b, 12.0, 0xFF21_1F27, 0xFF14_1319);
            border(
                p,
                b,
                12.0,
                if self.accent == i { 0xFFFF_FFFF } else { LINE },
            );
            p.raw(true);
            round(
                p,
                Rect::new(b.x + 34.0, b.y + 10.0, 36.0, 36.0),
                18.0,
                *c,
                *c,
            );
            p.raw(false);
            p.text(b.x + 52.0, b.y + 63.0, name, TEXT, 12.0, true);
            self.hits.push((b, Act::Accent(i)));
        }
        p.text(214.0, 352.0, "Main menu background", TEXT, 14.0, false);
        for (i, (name, base, light)) in BACKGROUNDS.iter().enumerate() {
            let b = Rect::new(210.0 + i as f32 * 138.0, 370.0, 128.0, 130.0);
            p.raw(true);
            round(
                p,
                b,
                12.0,
                mix(*base, *light | 0xFF00_0000, (*light >> 24) as f32 / 255.0),
                *base,
            );
            p.raw(false);
            border(
                p,
                b,
                12.0,
                if self.background_id == i {
                    GOLD
                } else {
                    0x33FF_FFFF
                },
            );
            p.text(b.x + 64.0, b.y + 108.0, name, TEXT, 12.0, true);
            self.hits.push((b, Act::Background(i)));
        }
    }

    fn accounts_screen(&mut self, p: &mut Skin) {
        let r = Rect::new(330.0, 70.0, 440.0, 560.0);
        self.panel(p, r);
        self.header(p, r, "A C C O U N T S", "", Screen::Menu);
        for i in 0..self.accounts.len().min(6) {
            let name = self.accounts[i].clone();
            let b = Rect::new(353.0, 156.0 + i as f32 * 52.0, 394.0, 44.0);
            self.button(p, b, "", i == self.account, 14.0, Act::Pick(i));
            p.text(
                b.x + 18.0,
                b.y + 22.0,
                &name,
                if i == self.account { DARK } else { TEXT },
                14.0,
                false,
            );
        }
        let input = Rect::new(353.0, 482.0, 290.0, 40.0);
        round(p, input, 10.0, 0xFF0B_0B0F, 0xFF0B_0B0F);
        border(p, input, 10.0, LINE);
        let typed = if self.new_name.is_empty() {
            "Type a new offline name"
        } else {
            &self.new_name
        };
        p.text(
            368.0,
            502.0,
            typed,
            if self.new_name.is_empty() { DIM } else { TEXT },
            13.0,
            false,
        );
        self.button(
            p,
            Rect::new(655.0, 482.0, 92.0, 40.0),
            "ADD",
            false,
            13.0,
            Act::AddAccount,
        );
        p.text(
            550.0,
            560.0,
            "A new account applies after you restart the game.",
            DIM,
            12.0,
            true,
        );
    }

    fn preview(&mut self, p: &mut Skin) {
        let r = Rect::new(803.0, 54.0, 260.0, 593.0);
        self.panel(p, r);
        p.text(933.0, 86.0, "PREVIEW", TEXT, 15.0, true);
        // Worn items, with anything being tried on replacing the same slot.
        let pick = |slot: &str| {
            self.tried
                .iter()
                .copied()
                .find(|&i| self.items.get(i).is_some_and(|it| it.slot == slot))
                .or_else(|| {
                    (0..self.items.len()).find(|&i| {
                        self.items[i].slot == slot && self.equipped.contains(&self.items[i].id)
                    })
                })
        };
        let cape = pick("back").and_then(|i| art_of(&self.items[i].name));
        let hat = pick("head").and_then(|i| art_of(&self.items[i].name));
        let aura = pick("aura").is_some();
        let back = self.back_view;
        let (u, x, y) = (11.0, 933.0, 150.0);
        let part = |p: &mut Skin, x0: f32, y0: f32, w: f32, h: f32, c: u32| {
            p.raw(true);
            fill(p, Rect::new(x + x0 * u, y + y0 * u, w * u, h * u), c);
            p.raw(false);
        };
        let skin = 0xFFC6_8C64;
        part(
            p,
            -4.0,
            0.0,
            8.0,
            8.0,
            if back { 0xFF2D_1C12 } else { skin },
        );
        if !back {
            part(p, -4.0, 0.0, 8.0, 2.0, 0xFF2D_1C12);
            for e in [-3.0, 1.0] {
                part(p, e, 4.0, 1.0, 1.0, 0xFFFF_FFFF);
                part(p, e + 1.0, 4.0, 1.0, 1.0, 0xFF3C_2819);
            }
        }
        for e in [-8.0, 4.0] {
            part(p, e, 8.0, 4.0, 9.0, 0xFF18_181C);
            part(p, e, 17.0, 4.0, 3.0, skin);
        }
        part(p, -4.0, 8.0, 8.0, 12.0, 0xFF18_181C);
        for e in [-4.0, 0.0] {
            part(p, e + 0.05, 20.0, 3.9, 12.0, 0xFF26_2830);
            part(p, e + 0.05, 31.0, 3.9, 1.0, GOLD);
        }
        if back {
            if let Some(a) = cape {
                picture(
                    p,
                    a,
                    Rect::new(x - 5.0 * u, y + 8.0 * u, 10.0 * u, 16.0 * u),
                    None,
                );
            }
        } else {
            picture(
                p,
                &art::LOGO,
                Rect::new(x - 3.0 * u, y + 10.0 * u, 6.0 * u, 6.0 * u),
                None,
            );
        }
        if let Some(a) = hat {
            picture(
                p,
                a,
                Rect::new(x - 4.5 * u, y - 0.5 * u, 9.0 * u, 9.0 * u),
                None,
            );
        }
        if aura {
            for i in 0..12 {
                let a = i as f32 * std::f32::consts::TAU / 12.0;
                fill(
                    p,
                    Rect::new(
                        x + a.cos() * 100.0 - 4.0,
                        y + 32.0 * u + a.sin() * 22.0 - 4.0,
                        8.0,
                        8.0,
                    ),
                    GOLD,
                );
            }
        }
        self.button(
            p,
            Rect::new(826.0, 592.0, 214.0, 33.0),
            if back { "SHOW FRONT" } else { "SHOW BACK" },
            false,
            13.0,
            Act::Turn,
        );
    }

    fn mods(&mut self, p: &mut dyn Painter) {
        let r = Rect::new(167.0, 26.0, 766.0, 648.0);
        self.panel(p, r);
        let on = format!("{} on", self.enabled.iter().filter(|e| **e).count());
        self.header(p, r, "M O D S", &on, Screen::Menu);
        let search = Rect::new(190.0, 112.0, 720.0, 35.0);
        round(p, search, 10.0, 0xFF0B_0B0F, 0xFF0B_0B0F);
        border(p, search, 10.0, LINE);
        let typed = if self.search.is_empty() {
            "Search mods..."
        } else {
            &self.search
        };
        p.text(
            206.0,
            130.0,
            typed,
            if self.search.is_empty() { DIM } else { TEXT },
            14.0,
            false,
        );
        for (i, c) in CATS.iter().enumerate() {
            self.button(
                p,
                Rect::new(190.0 + i as f32 * 145.25, 157.0, 139.0, 33.0),
                c,
                self.cat == i,
                14.0,
                Act::Cat(i),
            );
        }
        for (i, (v, x, w)) in [
            ("Grid", 706.0, 53.0),
            ("List", 765.0, 49.0),
            ("Compact", 820.0, 82.0),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                p,
                Rect::new(x, 200.0, w, 25.0),
                v,
                self.view == i,
                12.0,
                Act::View(i),
            );
        }
        let needle = self.search.to_lowercase();
        let shown: Vec<usize> = (0..MODS.len())
            .filter(|&i| {
                (self.cat == 0 || MODS[i].category == CATS[self.cat])
                    && MODS[i].name.to_lowercase().contains(&needle)
            })
            .collect();
        let (cols, ch, gap) =
            [(2usize, 67.0f32, 18.0f32), (1, 57.0, 10.0), (3, 41.0, 10.0)][self.view.min(2)];
        let area = Rect::new(190.0, 232.0, 720.0, 424.0);
        let total = shown.len().div_ceil(cols) as f32 * (ch + gap) + 6.0;
        self.max_scroll = (total - area.h).max(0.0);
        self.scroll = self.scroll.min(self.max_scroll);
        p.clip(Some(area));
        let cw = (704.0 - gap * (cols - 1) as f32) / cols as f32;
        for (n, &i) in shown.iter().enumerate() {
            let c = Rect::new(
                198.0 + (n % cols) as f32 * (cw + gap),
                area.y + 6.0 + (n / cols) as f32 * (ch + gap) - self.scroll,
                cw,
                ch,
            );
            if c.y + c.h < area.y || c.y > area.y + area.h {
                continue;
            }
            let (on, hover) = (self.enabled[i], self.over(c) && self.over(area));
            let c = if hover {
                Rect::new(c.x, c.y - 2.0, c.w, c.h)
            } else {
                c
            };
            round(
                p,
                c,
                12.0,
                if on { 0xFF34_2B13 } else { 0xFF22_2129 },
                0xFF17_161C,
            );
            border(
                p,
                c,
                12.0,
                if on {
                    0x77FA_C22B
                } else if hover {
                    GOLD
                } else {
                    0x12FF_FFFF
                },
            );
            let mut tx = c.x + 16.0;
            if self.view != 2 {
                let b = Rect::new(c.x + 16.0, c.y + c.h / 2.0 - 17.0, 34.0, 34.0);
                round(
                    p,
                    b,
                    9.0,
                    if on { 0x22FA_C22B } else { 0x0CFF_FFFF },
                    if on { 0x22FA_C22B } else { 0x0CFF_FFFF },
                );
                icon(
                    p,
                    MODS[i].category,
                    b.x + 17.0,
                    b.y + 17.0,
                    if on { GOLD } else { DIM },
                );
                tx = b.x + 48.0;
                p.text(tx, c.y + c.h / 2.0 - 8.0, MODS[i].name, TEXT, 14.0, false);
                p.text(tx, c.y + c.h / 2.0 + 10.0, MODS[i].desc, DIM, 12.0, false);
            } else {
                p.text(tx - 6.0, c.y + c.h / 2.0, MODS[i].name, TEXT, 13.0, false);
            }
            let first = self.hits.len();
            self.hits.push((c, Act::Go(Screen::Settings(i))));
            self.switch(
                p,
                c.x + c.w - 52.0,
                c.y + c.h / 2.0 - 11.0,
                on,
                Act::Enable(i),
            );
            // Nothing outside the scroll area can be clicked.
            if !self.over(area) {
                self.hits.truncate(first);
            }
        }
        p.clip(None);
    }

    fn settings(&mut self, p: &mut dyn Painter, m: usize) {
        let rows = MODS[m].rows;
        let h = 150.0 + (rows.len() + 1) as f32 * 39.0;
        let r = Rect::new(187.0, ((H - h) / 2.0).floor(), 726.0, h);
        self.panel(p, r);
        self.header(p, r, MODS[m].name, "", Screen::Mods);
        let mut y = r.y + 84.0;
        p.text(224.0, y + 19.0, MODS[m].desc, DIM, 12.0, false);
        self.switch(p, 836.0, y + 8.0, self.enabled[m], Act::Enable(m));
        for (i, (name, kind)) in rows.iter().enumerate() {
            y += 39.0;
            if i % 2 == 0 {
                round(
                    p,
                    Rect::new(210.0, y, 680.0, 39.0),
                    9.0,
                    0x08FF_FFFF,
                    0x08FF_FFFF,
                );
            }
            p.text(224.0, y + 19.5, name, TEXT, 14.0, false);
            match kind {
                Kind::Toggle(_) => {
                    self.switch(p, 836.0, y + 8.0, self.values[m][i] == 1, Act::Toggle(m, i))
                }
                Kind::Cycle(o, _) => {
                    self.button(
                        p,
                        Rect::new(706.0, y + 8.0, 30.0, 23.0),
                        "<",
                        false,
                        13.0,
                        Act::Cycle(m, i, -1),
                    );
                    p.text(
                        791.0,
                        y + 19.5,
                        o[self.values[m][i] % o.len()],
                        GOLD_HI,
                        14.0,
                        true,
                    );
                    self.button(
                        p,
                        Rect::new(846.0, y + 8.0, 30.0, 23.0),
                        ">",
                        false,
                        13.0,
                        Act::Cycle(m, i, 1),
                    );
                }
            }
        }
        let fy = r.y + r.h - 55.0;
        self.button(
            p,
            Rect::new(210.0, fy, 74.0, 33.0),
            "RESET",
            false,
            13.0,
            Act::Reset(m),
        );
        if MODS[m].hud {
            self.button(
                p,
                Rect::new(792.0, fy, 98.0, 33.0),
                "EDIT HUD",
                false,
                13.0,
                Act::Emit(Event::EditHud),
            );
        }
    }

    fn wardrobe(&mut self, p: &mut dyn Painter) {
        let r = Rect::new(187.0, 54.0, 726.0, 593.0);
        self.panel(p, r);
        self.header(p, r, "W A R D R O B E", "", Screen::Menu);
        for (i, (name, _)) in TABS.iter().enumerate() {
            self.button(
                p,
                Rect::new(210.0 + i as f32 * 171.5, 138.0, 166.0, 33.0),
                name,
                self.tab == i,
                14.0,
                Act::Tab(i),
            );
        }
        let shown: Vec<usize> = (0..self.items.len())
            .filter(|&i| self.items[i].slot == TABS[self.tab].1)
            .collect();
        let area = Rect::new(210.0, 181.0, 680.0, 396.0);
        self.max_scroll = (shown.len().div_ceil(3) as f32 * 237.0 - 6.0 - area.h).max(0.0);
        self.scroll = self.scroll.min(self.max_scroll);
        p.clip(Some(area));
        for (n, &i) in shown.iter().enumerate() {
            let c = Rect::new(
                212.0 + (n % 3) as f32 * 228.0,
                183.0 + (n / 3) as f32 * 237.0 - self.scroll,
                220.0,
                227.0,
            );
            if c.y + c.h < area.y || c.y > area.y + area.h {
                continue;
            }
            let worn = self.equipped.contains(&self.items[i].id);
            let (name, note, locked) = (
                self.items[i].name.clone(),
                self.items[i].note.clone(),
                self.items[i].locked,
            );
            if worn {
                glow(p, c, 14.0, 22.0, 0x55FA_C22B);
            }
            round(p, c, 14.0, 0xFF21_1F27, 0xFF14_1319);
            border(p, c, 14.0, if worn { GOLD } else { LINE });
            let pic = Rect::new(c.x + 11.0, c.y + 11.0, 198.0, 128.0);
            round(p, pic, 10.0, 0xFF0C_0C10, 0xFF0C_0C10);
            let (cx, cy) = (pic.x + 99.0, pic.y + 64.0);
            if self.over(area) {
                self.hits.push((pic, Act::Try(i)));
            }
            glow(
                p,
                Rect::new(cx - 10.0, cy - 10.0, 20.0, 20.0),
                10.0,
                52.0,
                0x40FA_C22B,
            );
            match art_of(&name) {
                Some(a) if a.h > a.w => {
                    picture(p, a, Rect::new(cx - 35.0, cy - 56.0, 70.0, 112.0), None)
                }
                Some(a) => {
                    round(
                        p,
                        Rect::new(cx - 40.0, cy - 40.0, 80.0, 80.0),
                        2.0,
                        0xFFC6_8C64,
                        0xFFC6_8C64,
                    );
                    fill(p, Rect::new(cx - 30.0, cy, 20.0, 10.0), 0xFF28_283C);
                    fill(p, Rect::new(cx + 10.0, cy, 20.0, 10.0), 0xFF28_283C);
                    picture(p, a, Rect::new(cx - 40.0, cy - 40.0, 80.0, 80.0), None);
                }
                None => icon(p, "Visual", cx, cy, GOLD),
            }
            if locked {
                // A small padlock in the corner.
                let (lx, ly) = (pic.x + pic.w - 18.0, pic.y + 12.0);
                round(
                    p,
                    Rect::new(lx - 9.0, ly - 7.0, 20.0, 20.0),
                    7.0,
                    0xBB00_0000,
                    0xBB00_0000,
                );
                border(p, Rect::new(lx - 3.0, ly - 3.0, 8.0, 10.0), 4.0, GOLD);
                fill(p, Rect::new(lx - 5.0, ly + 2.0, 12.0, 8.0), GOLD);
            }
            p.text(c.x + 110.0, c.y + 156.0, &name, TEXT, 14.0, true);
            p.text(c.x + 110.0, c.y + 173.0, &note, DIM, 12.0, true);
            let b = Rect::new(c.x + 11.0, c.y + 187.0, 198.0, 29.0);
            if locked {
                round(p, b, 10.0, 0x80_27262E, 0x80_1B1A21);
                p.text(b.x + 99.0, b.y + 14.5, "LOCKED", 0xFF6A_6A72, 13.0, true);
            } else {
                let first = self.hits.len();
                self.button(
                    p,
                    b,
                    if worn { "EQUIPPED" } else { "EQUIP" },
                    worn,
                    13.0,
                    Act::Wear(i),
                );
                if !self.over(area) {
                    self.hits.truncate(first);
                }
            }
        }
        p.clip(None);
        self.button(
            p,
            Rect::new(210.0, 592.0, 128.0, 33.0),
            "REDEEM CODE",
            false,
            13.0,
            Act::Emit(Event::RedeemCode),
        );
    }
    /// Left click. Returns what the game has to do, if anything.
    pub fn click(&mut self, x: f32, y: f32) -> Option<Event> {
        let act = self.hits.iter().find(|(r, _)| r.contains(x, y))?.1.clone();
        match act {
            Act::Go(s) => {
                if !matches!(s, Screen::Settings(_)) {
                    self.search.clear();
                }
                self.screen = s;
                return None;
            }
            Act::Emit(e) => return Some(e),
            Act::Cat(c) => {
                self.cat = c;
                self.scroll = 0.0;
                return None;
            }
            Act::View(v) => {
                self.view = v;
                self.scroll = 0.0;
                return Some(Event::Changed);
            }
            Act::Tab(t) => {
                self.tab = t;
                self.scroll = 0.0;
                return None;
            }
            Act::Enable(m) => self.enabled[m] = !self.enabled[m],
            Act::Toggle(m, i) => self.values[m][i] ^= 1,
            Act::Cycle(m, i, d) => {
                if let Kind::Cycle(o, _) = &MODS[m].rows[i].1 {
                    self.values[m][i] =
                        (self.values[m][i] as i32 + d).rem_euclid(o.len() as i32) as usize;
                }
            }
            Act::Try(i) => {
                let slot = self.items[i].slot.clone();
                let items = &self.items;
                self.tried.retain(|&t| items[t].slot != slot);
                self.tried.push(i);
                return None;
            }
            Act::Turn => {
                self.back_view = !self.back_view;
                return None;
            }
            Act::Accent(i) => self.accent = i,
            Act::Background(i) => self.background_id = i,
            Act::Pick(i) => {
                self.account = i;
                return Some(Event::Account(self.accounts[i].clone()));
            }
            Act::AddAccount => {
                // Minecraft names are 3 to 16 characters.
                if self.new_name.len() < 3
                    || self.accounts.len() >= 6
                    || self
                        .accounts
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&self.new_name))
                {
                    return None;
                }
                self.accounts.push(std::mem::take(&mut self.new_name));
                self.account = self.accounts.len() - 1;
                return Some(Event::Account(self.accounts[self.account].clone()));
            }
            Act::Reset(m) => self.values[m] = default_values(m),
            Act::Wear(i) => {
                self.tried.clear();
                let (id, slot) = (self.items[i].id.clone(), self.items[i].slot.clone());
                if self.equipped.contains(&id) {
                    self.equipped.retain(|e| *e != id);
                    return Some(Event::Unequip(id));
                }
                // One item per slot; several emotes are allowed.
                if slot != "emote" {
                    let items = &self.items;
                    self.equipped
                        .retain(|e| !items.iter().any(|it| it.id == *e && it.slot == slot));
                }
                self.equipped.push(id.clone());
                return Some(Event::Equip(id));
            }
        }
        Some(Event::Changed)
    }

    pub fn scroll(&mut self, down: bool) {
        self.scroll = (self.scroll + if down { 40.0 } else { -40.0 }).clamp(0.0, self.max_scroll);
    }
    pub fn typed(&mut self, c: char) {
        if self.screen == Screen::Accounts {
            if c == '\u{8}' {
                self.new_name.pop();
            } else if (c.is_ascii_alphanumeric() || c == '_') && self.new_name.len() < 16 {
                self.new_name.push(c);
            }
            return;
        }
        if self.screen != Screen::Mods {
            return;
        }
        if c == '\u{8}' {
            self.search.pop();
        } else if !c.is_control() {
            self.search.push(c);
        }
        self.scroll = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NullPainter;
    impl Painter for NullPainter {
        fn triangles(&mut self, _: &[[Vertex; 3]]) {}
        fn text(&mut self, _: f32, _: f32, _: &str, _: u32, _: f32, _: bool) {}
        fn clip(&mut self, _: Option<Rect>) {}
    }

    #[test]
    fn appearance_selection_changes_the_preview_skin() {
        let mut ui = Ui::new();
        ui.screen = Screen::Appearance;
        ui.draw(&mut NullPainter, (0.0, 0.0));

        assert!(matches!(ui.click(377.5, 272.0), Some(Event::Changed)));
        assert_eq!(ui.accent, 1);
    }

    #[test]
    fn accounts_accept_a_valid_name_and_reject_duplicates() {
        let mut ui = Ui::new();
        ui.screen = Screen::Accounts;
        ui.draw(&mut NullPainter, (0.0, 0.0));
        for character in "King_1".chars() {
            ui.typed(character);
        }

        assert!(matches!(
            ui.click(701.0, 502.0),
            Some(Event::Account(name)) if name == "King_1"
        ));
        assert_eq!(ui.accounts, ["Steve", "King_1"]);

        ui.new_name = "steve".into();
        ui.draw(&mut NullPainter, (0.0, 0.0));
        assert!(ui.click(701.0, 502.0).is_none());
        assert_eq!(ui.accounts.len(), 2);
    }

    #[test]
    fn wardrobe_preview_try_on_does_not_equip_until_requested() {
        let mut ui = Ui::new();
        ui.screen = Screen::Wardrobe;
        ui.items.push(Item {
            id: "royal_cape".into(),
            name: "Royal Cape".into(),
            slot: "back".into(),
            locked: false,
            note: "Owned".into(),
        });

        ui.draw(&mut NullPainter, (150.0, 250.0));
        assert!(ui.click(150.0, 250.0).is_none());
        assert_eq!(ui.tried, [0]);
        assert!(ui.equipped.is_empty());

        ui.draw(&mut NullPainter, (175.0, 384.5));
        assert!(matches!(
            ui.click(175.0, 384.5),
            Some(Event::Equip(id)) if id == "royal_cape"
        ));
        assert_eq!(ui.equipped, ["royal_cape"]);

        ui.draw(&mut NullPainter, (175.0, 384.5));
        assert!(matches!(
            ui.click(175.0, 384.5),
            Some(Event::Unequip(id)) if id == "royal_cape"
        ));
        assert!(ui.equipped.is_empty());
    }
}
