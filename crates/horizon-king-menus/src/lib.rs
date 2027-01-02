//! King Client's menus, drawn through `horizon_hooks::screens::Canvas` in a 1100x700 design
//! space scaled to the HUD. Right Shift opens [`MENU`]; MODS opens the list, a mod's settings,
//! or the wardrobe. [`title`] is the start menu. The client answers [`Host`] and writes back
//! every change; see the glue in `horizon-client`.

use draw::{Rect, argb, cta, fill, mod_card, panel2, toggle};
use horizon_hooks::screens::{Canvas, Host, Key, OverlayScreen, WardrobeSnapshot};
use std::sync::{Mutex, MutexGuard, OnceLock};

pub mod data;
pub mod draw;
pub mod title;

use data::{Kind, MODS as MODELS};

pub const MENU_ID: &str = "king_menu";
pub const MODS_ID: &str = "king_mods";
pub const WARDROBE_ID: &str = "king_wardrobe";
pub const SETTINGS_ID: &str = "king_settings";

/// The mapping's default: Right Shift.
pub static MAPPINGS: &horizon_hooks::actions::Mappings =
    &[("key.king.menu", "key.keyboard.right.shift", "misc")];

const CATS: [&str; 5] = ["All", "Combat", "Player", "Info", "Visual"];
const VIEWS: [&str; 3] = ["Grid", "List", "Compact"];
const TABS: [&str; 4] = ["Capes", "Hats", "Auras", "Emotes"];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sub {
    Mods,
    Settings(usize),
    Wardrobe,
    WardrobePreview(usize),
}

#[derive(Clone)]
enum Act {
    Back,
    OpenMods,
    OpenWardrobe,
    Settings(usize),
    Toggle(usize),
    Cat(usize),
    View(usize),
    Tab(usize),
    ToggleRow(usize, usize),
    CycleRow(usize, usize, i32),
    Page(i32),
    Reset(usize),
    EditHud(usize),
    Equip(usize),
    Unequip(usize),
    Preview(usize),
    Redeem,
    Close,
}

struct State {
    cursor: (f32, f32),
    size: (f32, f32),
    sub: Sub,
    cat: usize,
    view: usize,
    tab: usize,
    page: usize,
    equipped: Vec<String>,
    /// The current tab's items, from the launcher's snapshot when there is one.
    items: Vec<Item>,
    opened: std::time::Instant,
}

impl Default for State {
    fn default() -> Self {
        Self {
            cursor: (0.0, 0.0),
            size: (1100.0, 700.0),
            sub: Sub::Mods,
            cat: 0,
            view: 0,
            tab: 0,
            page: 0,
            equipped: Vec::new(),
            items: Vec::new(),
            opened: std::time::Instant::now(),
        }
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static HITS: OnceLock<Mutex<Vec<(Rect, Act)>>> = OnceLock::new();

fn state() -> MutexGuard<'static, State> {
    STATE
        .get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn hits() -> MutexGuard<'static, Vec<(Rect, Act)>> {
    HITS.get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn push_hit(r: Rect, a: Act) {
    hits().push((r, a));
}

/// The design space mapped into the canvas.
struct Space {
    s: f32,
    ox: f32,
    oy: f32,
}

impl Space {
    fn new(w: f32, h: f32) -> Self {
        let s = (w / 1100.0).min(h / 700.0);
        Self {
            s,
            ox: (w - 1100.0 * s) / 2.0,
            oy: (h - 700.0 * s) / 2.0,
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
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + x * self.s, self.oy + y * self.s)
    }
    fn design(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.ox) / self.s, (p.1 - self.oy) / self.s)
    }
}

fn fade(s: &State) -> f32 {
    (s.opened.elapsed().as_secs_f32() / 0.16).min(1.0)
}

fn txt(canvas: &mut dyn Canvas, sp: &Space, x: f32, y: f32, s: &str, c: u32) {
    let (x, y) = sp.p(x, y);
    canvas.text(x.floor(), y.floor(), s, c, true);
}

fn box3(canvas: &mut dyn Canvas, sp: &Space, x: f32, y: f32, w: f32, h: f32, c: u32) {
    fill(canvas, sp.r(x, y, w, h), c);
}

/// The Right Shift panel: crest, title, and four actions.
pub struct Menu;
pub static MENU: Menu = Menu;

impl OverlayScreen for Menu {
    fn id(&self) -> &'static str {
        MENU_ID
    }
    fn title(&self) -> &'static str {
        "King Client"
    }
    fn trigger(&self) -> Option<&'static str> {
        Some("key.king.menu")
    }
    fn opened(&self, _host: &mut dyn Host) {
        let mut s = state();
        s.sub = Sub::Mods;
        s.opened = std::time::Instant::now();
        hits().clear();
    }
    fn key(&self, key: Key, host: &mut dyn Host) {
        if matches!(key, Key::Escape | Key::Trigger) {
            host.close();
        }
    }
    fn click(&self, host: &mut dyn Host) {
        let (cursor, size) = {
            let s = state();
            (s.cursor, s.size)
        };
        let sp = Space::new(size.0, size.1);
        let hits = std::mem::take(&mut *hits());
        for (r, a) in hits.into_iter().rev() {
            if r.has(sp.design(cursor)) {
                run(a, host);
                return;
            }
        }
    }
    fn draw(&self, canvas: &mut dyn Canvas, _host: &mut dyn Host) {
        let (cursor, size) = {
            let s = state();
            (s.cursor, s.size)
        };
        let mut s = state();
        s.cursor = cursor;
        s.size = size;
        hits().clear();
        let f = fade(&s);
        let sp = Space::new(size.0, size.1);
        fill(
            canvas,
            sp.r(0.0, 0.0, 1100.0, 700.0),
            argb(0, 0, 0, (170.0 * f) as u8),
        );
        canvas.background();
        let accent = argb(250, 194, 43, 255);
        let w = 340.0;
        let r = sp.r(380.0, 135.0, w, 430.0);
        panel2(canvas, r, accent);
        let (lx, ly) = sp.p(550.0, 196.0);
        draw::logo(canvas, lx, ly, 96.0 * sp.s);
        txt(
            canvas,
            &sp,
            550.0,
            176.0,
            "KING CLIENT",
            argb(242, 242, 244, (255.0 * f) as u8),
        );
        box3(canvas, &sp, 520.0, 202.0, 60.0, 2.0, accent);
        let buttons: [(&str, Act); 4] = [
            ("MODS", Act::OpenMods),
            ("WARDROBE", Act::OpenWardrobe),
            ("EDIT HUD", Act::EditHud(0)),
            ("CLOSE", Act::Close),
        ];
        let mut y = 222.0;
        for (label, act) in buttons {
            let br = sp.r(398.0, y, w - 36.0, 42.0);
            let hovered = br.has(sp.design(cursor));
            cta(canvas, br, label, label == "MODS", hovered, accent);
            push_hit(br, act);
            y += 50.0;
        }
        canvas.foreground();
    }
}

/// The mod list, a mod's settings, or the wardrobe.
pub struct Mods;
pub static MODS: Mods = Mods;

impl OverlayScreen for Mods {
    fn id(&self) -> &'static str {
        MODS_ID
    }
    fn title(&self) -> &'static str {
        "Mods"
    }
    fn opened(&self, _host: &mut dyn Host) {
        let mut s = state();
        s.sub = Sub::Mods;
        s.opened = std::time::Instant::now();
        hits().clear();
    }
    fn key(&self, key: Key, host: &mut dyn Host) {
        if key == Key::Escape {
            let mut s = state();
            match s.sub {
                Sub::Settings(_) | Sub::Wardrobe | Sub::WardrobePreview(_) => s.sub = Sub::Mods,
                Sub::Mods => host.choose("open:menu"),
            }
        }
    }
    fn click(&self, host: &mut dyn Host) {
        let (cursor, size) = {
            let s = state();
            (s.cursor, s.size)
        };
        let sp = Space::new(size.0, size.1);
        let hits = std::mem::take(&mut *hits());
        for (r, a) in hits.into_iter().rev() {
            if r.has(sp.design(cursor)) {
                run(a, host);
                return;
            }
        }
    }
    fn draw(&self, canvas: &mut dyn Canvas, host: &mut dyn Host) {
        let (cursor, size, sub, cat, view, tab, page, equipped) = {
            let s = state();
            (
                s.cursor,
                s.size,
                s.sub,
                s.cat,
                s.view,
                s.tab,
                s.page,
                s.equipped.clone(),
            )
        };
        let mut s = state();
        s.cursor = cursor;
        s.size = size;
        hits().clear();
        let f = fade(&s);
        let sp = Space::new(size.0, size.1);
        fill(
            canvas,
            sp.r(0.0, 0.0, 1100.0, 700.0),
            argb(0, 0, 0, (170.0 * f) as u8),
        );
        canvas.background();
        let accent = argb(250, 194, 43, 255);
        match sub {
            Sub::Mods => draw_mods(canvas, host, &sp, f, accent, cursor, cat, view, page),
            Sub::Settings(i) => draw_settings(canvas, host, &sp, f, accent, cursor, i),
            Sub::Wardrobe => draw_wardrobe(canvas, host, &sp, f, accent, cursor, tab, &equipped),
            Sub::WardrobePreview(i) => {
                draw_wardrobe_preview(canvas, host, &sp, f, accent, cursor, tab, &equipped, i)
            }
        }
        canvas.foreground();
    }
}

fn run(a: Act, host: &mut dyn Host) {
    let mut s = state();
    match a {
        Act::Back => {
            s.sub = if matches!(s.sub, Sub::WardrobePreview(_)) {
                Sub::Wardrobe
            } else {
                Sub::Mods
            };
        }
        Act::OpenMods => {
            s.sub = Sub::Mods;
            host.choose("open:mods");
        }
        Act::OpenWardrobe => {
            s.sub = Sub::Wardrobe;
            host.choose("open:wardrobe");
        }
        Act::Settings(i) => {
            s.sub = Sub::Settings(i);
            s.opened = std::time::Instant::now();
        }
        Act::Toggle(i) => {
            let id = MODELS[i].id;
            let on = !MODELS[i].on;
            host.set_enabled(id, on);
        }
        Act::Cat(c) => {
            s.cat = c;
            s.page = 0;
        }
        Act::View(v) => {
            s.view = v;
            s.page = 0;
        }
        Act::Tab(t) => {
            s.tab = t;
            s.items = items_for_tab(host, t);
        }
        Act::ToggleRow(m, row) => host.toggle(MODELS[m].id, row),
        Act::CycleRow(m, row, d) => {
            let id = MODELS[m].id;
            let values = host.values(id).unwrap_or_default();
            let options = host.options(id, row).unwrap_or_default();
            if options.is_empty() {
                return;
            }
            let cur = values.get(row).copied().unwrap_or(0) as i32;
            let next = (cur + d).rem_euclid(options.len() as i32) as usize;
            host.set(id, row, next);
        }
        Act::Page(d) => {
            let pages = page_count(s.cat, s.view);
            s.page = (s.page as i32 + d).clamp(0, pages as i32 - 1) as usize;
        }
        Act::Reset(m) => host.reset(MODELS[m].id),
        Act::EditHud(m) => {
            if host.edit_hud(MODELS[m].id) {
                host.choose("open:hud_editor");
            }
        }
        Act::Preview(i) => {
            s.sub = Sub::WardrobePreview(i);
            s.opened = std::time::Instant::now();
        }
        Act::Equip(i) => {
            let Some(item) = s.items.get(i) else {
                return;
            };
            let id = item.0.clone();
            let slot = item.3.clone();
            if s.equipped.contains(&id) {
                s.equipped.retain(|e| e != &id);
                host.wear(&slot, None);
                host.notify("unequip:".to_string() + &id);
            } else {
                s.equipped.push(id.clone());
                host.wear(&slot, Some(&id));
                host.notify("equip:".to_string() + &id);
            }
        }
        Act::Unequip(i) => {
            let Some(item) = s.items.get(i) else {
                return;
            };
            let id = item.0.clone();
            let slot = item.3.clone();
            s.equipped.retain(|e| e != &id);
            host.wear(&slot, None);
            host.notify("unequip:".to_string() + &id);
        }
        Act::Redeem => host.notify("redeem".into()),
        Act::Close => host.close(),
    }
}

const GRID: (f32, f32, f32, f32) = (210.0, 236.0, 680.0, 392.0);
const GAP: f32 = 10.0;

fn view_layout(view: usize) -> (usize, f32) {
    match view {
        0 => (2, 92.0),
        1 => (1, 56.0),
        _ => (3, 62.0),
    }
}

fn page_count(cat: usize, view: usize) -> usize {
    let (cols, ch) = view_layout(view);
    let visible_rows = (GRID.3 / (ch + GAP)).floor() as usize;
    let per_page = (visible_rows * cols).max(1);
    let shown = if cat == 0 {
        MODELS.len()
    } else {
        MODELS.iter().filter(|m| m.category == CATS[cat]).count()
    };
    shown.div_ceil(per_page)
}

fn draw_mods(
    canvas: &mut dyn Canvas,
    host: &mut dyn Host,
    sp: &Space,
    f: f32,
    accent: u32,
    cursor: (f32, f32),
    cat: usize,
    view: usize,
    page: usize,
) {
    let r = sp.r(167.0, 26.0, 766.0, 648.0);
    panel2(canvas, r, accent);
    let logo_r = sp.r(190.0, 50.0, 36.0, 36.0);
    draw::logo(
        canvas,
        logo_r.x + logo_r.w / 2.0,
        logo_r.y + logo_r.h / 2.0,
        36.0 * sp.s,
    );
    txt(
        canvas,
        sp,
        236.0,
        62.0,
        "MODS",
        argb(242, 242, 244, (255.0 * f) as u8),
    );
    let on_count = MODELS.iter().filter(|m| host.enabled(m.id)).count();
    txt(
        canvas,
        sp,
        236.0,
        82.0,
        &format!("{on_count} on"),
        argb(141, 141, 153, (255.0 * f) as u8),
    );
    let back = sp.r(839.0, 51.0, 71.0, 35.0);
    cta(canvas, back, "BACK", false, back.has(cursor), accent);
    push_hit(back, Act::Back);

    let search = sp.r(190.0, 112.0, 720.0, 35.0);
    fill(canvas, search, argb(11, 11, 15, 235));
    fill(
        canvas,
        Rect::new(search.x, search.y, 1.0, search.h),
        argb(44, 44, 54, 255),
    );
    txt(
        canvas,
        sp,
        202.0,
        120.0,
        "Search mods...",
        argb(141, 141, 153, (255.0 * f) as u8),
    );

    let tw = 139.0;
    for (i, name) in CATS.iter().enumerate() {
        let b = sp.r(190.0 + i as f32 * tw, 157.0, tw - 4.0, 33.0);
        cta(canvas, b, name, i == cat, b.has(cursor), accent);
        push_hit(b, Act::Cat(i));
    }
    for (i, name) in VIEWS.iter().enumerate() {
        let b = sp.r(198.0 + i as f32 * 78.0, 200.0, 72.0, 22.0);
        fill(
            canvas,
            b,
            if i == view {
                argb(250, 194, 43, 51)
            } else {
                argb(27, 26, 33, 255)
            },
        );
        if i == view {
            fill(canvas, Rect::new(b.x, b.y, 2.0, b.h), accent);
        }
        let col = if i == view {
            argb(255, 215, 102, (255.0 * f) as u8)
        } else {
            argb(201, 199, 207, (255.0 * f) as u8)
        };
        let w = canvas.text_width(name) * sp.s;
        let (x, y) = sp.p(198.0 + i as f32 * 78.0 + 36.0, 211.0);
        canvas.text((x - w / 2.0).floor(), y.floor(), name, col, false);
        push_hit(b, Act::View(i));
    }

    let grid = sp.r(GRID.0, GRID.1, GRID.2, GRID.3);
    let shown: Vec<usize> = MODELS
        .iter()
        .enumerate()
        .filter(|(_, m)| cat == 0 || m.category == CATS[cat])
        .map(|(i, _)| i)
        .collect();
    let (cols, ch) = view_layout(view);
    let visible_rows = (grid.h / (ch + GAP)).floor() as usize;
    let per_page = (visible_rows * cols).max(1);
    let pages = shown.len().div_ceil(per_page);
    let page = page.min(pages.saturating_sub(1));
    let start = page * per_page;
    'cells: for row in 0..visible_rows {
        for col in 0..cols {
            let Some(&mi) = shown.get(start + row * cols + col) else {
                break 'cells;
            };
            let m = &MODELS[mi];
            let r = sp.r(
                grid.x + col as f32 * ((grid.w - GAP * (cols as f32 - 1.0)) / cols as f32 + GAP),
                grid.y + row as f32 * (ch + GAP),
                (grid.w - GAP * (cols as f32 - 1.0)) / cols as f32,
                ch,
            );
            let enabled = host.enabled(m.id);
            let hovered = r.has(cursor);
            let switch = Rect::new(r.x + r.w - 44.0, r.y + (r.h - 20.0) / 2.0, 34.0, 20.0);
            mod_card(
                canvas,
                r,
                m.name,
                m.desc,
                m.icon,
                argb(m.color[0], m.color[1], m.color[2], 255),
                enabled,
                hovered,
                hovered,
                switch,
                enabled,
                switch.has(cursor),
            );
            push_hit(switch, Act::Toggle(mi));
            push_hit(r, Act::Settings(mi));
        }
    }
    if pages > 1 {
        let prev = sp.r(210.0, 638.0, 60.0, 26.0);
        let next = sp.r(278.0, 638.0, 60.0, 26.0);
        cta(
            canvas,
            prev,
            "PREV",
            false,
            prev.has(cursor) && page > 0,
            accent,
        );
        cta(
            canvas,
            next,
            "NEXT",
            false,
            next.has(cursor) && page + 1 < pages,
            accent,
        );
        push_hit(prev, Act::Page(-1));
        push_hit(next, Act::Page(1));
        txt(
            canvas,
            sp,
            348.0,
            646.0,
            &format!("{} / {}", page + 1, pages),
            argb(141, 141, 153, (255.0 * f) as u8),
        );
    }
}

fn draw_settings(
    canvas: &mut dyn Canvas,
    host: &mut dyn Host,
    sp: &Space,
    f: f32,
    accent: u32,
    cursor: (f32, f32),
    m: usize,
) {
    let def = &MODELS[m];
    let r = sp.r(187.0, 100.0, 726.0, 501.0);
    panel2(canvas, r, accent);
    let logo_r = sp.r(210.0, 123.0, 36.0, 36.0);
    draw::logo(
        canvas,
        logo_r.x + logo_r.w / 2.0,
        logo_r.y + logo_r.h / 2.0,
        36.0 * sp.s,
    );
    txt(
        canvas,
        sp,
        256.0,
        134.0,
        def.name,
        argb(242, 242, 244, (255.0 * f) as u8),
    );
    let back = sp.r(819.0, 123.0, 71.0, 35.0);
    cta(canvas, back, "BACK", false, back.has(cursor), accent);
    push_hit(back, Act::Back);
    txt(
        canvas,
        sp,
        212.0,
        176.0,
        def.desc,
        argb(141, 141, 153, (255.0 * f) as u8),
    );
    let enable = sp.r(836.0, 192.0, 40.0, 22.0);
    let enabled = host.enabled(def.id);
    toggle(canvas, enable, enabled, enable.has(cursor), accent);
    push_hit(enable, Act::Toggle(m));

    for (i, (label, kind)) in def.rows.iter().enumerate() {
        let y = 222.0 + i as f32 * 39.0;
        if i % 2 == 0 {
            fill(
                canvas,
                sp.r(210.0, y - 4.0, 680.0, 39.0),
                argb(255, 255, 255, 8),
            );
        }
        txt(
            canvas,
            sp,
            224.0,
            y + 10.0,
            label,
            argb(242, 242, 244, (255.0 * f) as u8),
        );
        match kind {
            Kind::Toggle(on) => {
                let sw = sp.r(836.0, y + 8.0, 40.0, 22.0);
                toggle(canvas, sw, *on, sw.has(cursor), accent);
                push_hit(sw, Act::ToggleRow(m, i));
            }
            Kind::Cycle(_, _) => {
                let id = def.id;
                let options = host.options(id, i).unwrap_or_default();
                let values = host.values(id).unwrap_or_default();
                let cur = values.get(i).copied().unwrap_or(0);
                let label = options
                    .get(cur % options.len().max(1))
                    .cloned()
                    .unwrap_or_default();
                let val = sp.r(736.0, y + 8.0, 110.0, 23.0);
                fill(canvas, val, argb(250, 194, 43, 40));
                let w = canvas.text_width(&label) * sp.s;
                let (vx, vy) = sp.p(736.0 + (110.0 - w / sp.s) / 2.0, y + 19.0);
                canvas.text(
                    vx.floor(),
                    vy.floor(),
                    &label,
                    argb(255, 215, 102, (255.0 * f) as u8),
                    false,
                );
                let lft = sp.r(706.0, y + 8.0, 30.0, 23.0);
                let rgt = sp.r(846.0, y + 8.0, 30.0, 23.0);
                fill(canvas, lft, argb(27, 27, 34, 255));
                fill(canvas, rgt, argb(27, 27, 34, 255));
                txt(
                    canvas,
                    sp,
                    719.0,
                    y + 18.0,
                    "<",
                    argb(242, 242, 244, (255.0 * f) as u8),
                );
                txt(
                    canvas,
                    sp,
                    859.0,
                    y + 18.0,
                    ">",
                    argb(242, 242, 244, (255.0 * f) as u8),
                );
                push_hit(lft, Act::CycleRow(m, i, -1));
                push_hit(rgt, Act::CycleRow(m, i, 1));
            }
        }
    }

    let reset = sp.r(210.0, 543.0, 77.0, 35.0);
    cta(canvas, reset, "RESET", false, reset.has(cursor), accent);
    push_hit(reset, Act::Reset(m));
    let edit = sp.r(790.0, 543.0, 100.0, 35.0);
    cta(canvas, edit, "EDIT HUD", def.hud, edit.has(cursor), accent);
    if def.hud {
        push_hit(edit, Act::EditHud(m));
    }
}

fn draw_wardrobe(
    canvas: &mut dyn Canvas,
    host: &mut dyn Host,
    sp: &Space,
    f: f32,
    accent: u32,
    cursor: (f32, f32),
    tab: usize,
    equipped: &[String],
) {
    let r = sp.r(187.0, 54.0, 726.0, 593.0);
    panel2(canvas, r, accent);
    let logo_r = sp.r(210.0, 77.0, 36.0, 36.0);
    draw::logo(
        canvas,
        logo_r.x + logo_r.w / 2.0,
        logo_r.y + logo_r.h / 2.0,
        36.0 * sp.s,
    );
    txt(
        canvas,
        sp,
        256.0,
        88.0,
        "WARDROBE",
        argb(242, 242, 244, (255.0 * f) as u8),
    );
    if let Some(account) = host.account() {
        txt(
            canvas,
            sp,
            311.0,
            88.0,
            &account,
            argb(141, 141, 153, (255.0 * f) as u8),
        );
    }
    let back = sp.r(819.0, 77.0, 71.0, 35.0);
    cta(canvas, back, "BACK", false, back.has(cursor), accent);
    push_hit(back, Act::Back);

    let tw = 166.0;
    for (i, name) in TABS.iter().enumerate() {
        let b = sp.r(210.0 + i as f32 * tw, 138.0, tw - 4.0, 33.0);
        cta(canvas, b, name, i == tab, b.has(cursor), accent);
        push_hit(b, Act::Tab(i));
    }

    let items = state().items.clone();
    let cols = 3usize;
    let gap = 14.0;
    let cw = (680.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = 206.0;
    let step = 216.0;
    let grid_y = 181.0;
    for (i, item) in items.into_iter().enumerate() {
        let Item(name, color, unlock, _slot) = item;
        let col = i % cols;
        let row = i / cols;
        let card_x = 210.0 + col as f32 * (cw + gap);
        let card_y = grid_y + row as f32 * step;
        let r = sp.r(card_x, card_y, cw, ch);
        let worn = equipped.iter().any(|e| e == &name);
        let hovered = r.has(cursor);
        push_hit(r, Act::Preview(i));
        if worn || hovered {
            draw::shadow(canvas, r, 14.0, 90);
        }
        fill(
            canvas,
            r,
            if worn {
                argb(250, 194, 43, 255)
            } else {
                argb(44, 44, 54, 255)
            },
        );
        fill(
            canvas,
            r.inset(1.0),
            if worn {
                argb(30, 24, 12, 255)
            } else {
                argb(23, 23, 28, 255)
            },
        );
        let art = sp.r(card_x + 13.0, card_y + 13.0, cw - 20.0, 128.0);
        draw::vgrad(
            canvas,
            art,
            argb(color[0], color[1], color[2], 60),
            argb(12, 12, 16, 255),
            16,
        );
        let glyph = if tab == 0 || tab == 1 { "♦" } else { "✦" };
        let gw = canvas.text_width(glyph) * sp.s;
        let (gx, gy) = sp.p(card_x + 13.0 + (cw - 20.0 - gw) / 2.0, card_y + 77.0);
        canvas.text(
            gx.floor(),
            gy.floor(),
            glyph,
            argb(color[0], color[1], color[2], 255),
            false,
        );
        if unlock != "free" {
            let b = sp.r(card_x + cw - 44.0, card_y + 17.0, 27.0, 21.0);
            fill(canvas, b, argb(0, 0, 0, 170));
            canvas.text(
                (b.x + 6.0).floor(),
                (b.y + 3.0).floor(),
                "🔒",
                argb(242, 242, 244, (255.0 * f) as u8),
                false,
            );
        }
        txt(
            canvas,
            sp,
            card_x + 11.0,
            326.0 + row as f32 * step,
            &name,
            argb(242, 242, 244, (255.0 * f) as u8),
        );
        let note = match unlock.as_str() {
            "free" => "Free".to_string(),
            "code" => "Redeem code".to_string(),
            other => other.to_string(),
        };
        txt(
            canvas,
            sp,
            card_x + 11.0,
            343.0 + row as f32 * step,
            &note,
            argb(141, 141, 153, (255.0 * f) as u8),
        );
        let br = sp.r(card_x + 11.0, 362.0 + row as f32 * step, cw - 22.0, 22.0);
        if unlock == "free" {
            cta(
                canvas,
                br,
                if worn { "EQUIPPED" } else { "EQUIP" },
                worn,
                br.has(cursor),
                accent,
            );
            push_hit(br, if worn { Act::Unequip(i) } else { Act::Equip(i) });
        } else {
            fill(canvas, br, argb(35, 35, 45, 255));
            let w = canvas.text_width("LOCKED") * sp.s;
            canvas.text(
                (br.x + (br.w - w) / 2.0).floor(),
                (br.y + 6.0).floor(),
                "LOCKED",
                argb(242, 242, 244, (255.0 * f) as u8),
                false,
            );
        }
    }
    let redeem = sp.r(210.0, 605.0, 200.0, 35.0);
    cta(
        canvas,
        redeem,
        "REDEEM CODE",
        false,
        redeem.has(cursor),
        accent,
    );
    push_hit(redeem, Act::Redeem);
}

#[derive(Clone)]
struct Item(String, [u8; 3], String, String);

fn wardrobe_items(tab: usize) -> Vec<Item> {
    let all: Vec<Item> = match tab {
        0 => vec![
            Item("King Crest".into(), [0xFA, 0xC2, 0x2B], "free".into(), "back".into()),
            Item("Ice".into(), [0x96, 0xDC, 0xF5], "1 Jan 2027".into(), "back".into()),
            Item("Ramadan".into(), [0x6E, 0x3C, 0x96], "8 Feb 2027".into(), "back".into()),
            Item("Galaxy".into(), [0x96, 0x5A, 0xDC], "1 Apr 2027".into(), "back".into()),
            Item("Fire".into(), [0xF5, 0x64, 0x0F], "1 Jul 2027".into(), "back".into()),
            Item("Royal Cape".into(), [0x78, 0x14, 0x28], "code".into(), "back".into()),
        ],
        1 => vec![
            Item("Tarboosh".into(), [0xAA, 0x19, 0x23], "8 Feb 2027".into(), "head".into()),
            Item("Headphones".into(), [0x96, 0x5A, 0xDC], "1 Apr 2027".into(), "head".into()),
            Item("Fire Crown".into(), [0xFF, 0xB4, 0x1E], "1 Jul 2027".into(), "head".into()),
            Item("Ice Crown".into(), [0xEB, 0xFA, 0xFF], "1 Jan 2027".into(), "head".into()),
            Item("Royal Crown".into(), [0xFA, 0xC2, 0x2B], "code".into(), "head".into()),
        ],
        2 => vec![Item(
            "Gold Aura".into(),
            [0xFA, 0xC2, 0x2B],
            "1 Sep 2027".into(),
            "aura".into(),
        )],
        _ => vec![
            Item("Royal Wave".into(), [0xFA, 0xC2, 0x2B], "15 Jan 2027".into(), "emote".into()),
            Item("King Bow".into(), [0xFA, 0xC2, 0x2B], "15 Jan 2027".into(), "emote".into()),
        ],
    };
    all
}

#[cfg(test)]
fn wardrobe_item(tab: usize, i: usize) -> Item {
    wardrobe_items(tab)
        .get(i)
        .cloned()
        .unwrap_or_else(|| Item(String::new(), [0, 0, 0], String::new(), String::new()))
}

/// The colour a slot's placeholder art uses, when the snapshot has no item texture.
fn palette(slot: &str) -> [u8; 3] {
    match slot {
        "back" => [0xFA, 0xC2, 0x2B],
        "head" => [0x96, 0xDC, 0xF5],
        "aura" => [0x96, 0x5A, 0xDC],
        "emote" => [0x6E, 0x3C, 0x96],
        _ => [0xAA, 0x19, 0x23],
    }
}

/// The snapshot's owned items in one tab, as cards: a cape, hat, aura or emote. Other slots
/// (torso, shoulder, companion, trail, name tag) are shown in the launcher's Wardrobe, which
/// has their tabs.
fn snapshot_items(snapshot: &WardrobeSnapshot, tab: usize) -> Vec<Item> {
    let slot_tab = |slot: &str| match slot {
        "back" => Some(0),
        "head" => Some(1),
        "aura" => Some(2),
        "emote" => Some(3),
        _ => None,
    };
    snapshot
        .items
        .iter()
        .filter(|item| item.owned && slot_tab(&item.slot) == Some(tab))
        .map(|item| Item(
            item.id.clone(),
            palette(&item.slot),
            "free".to_string(),
            item.slot.clone(),
        ))
        .collect()
}

/// The items the wardrobe tab shows: the launcher account's owned items when the host has a
/// snapshot, else the placeholder list.
fn items_for_tab(host: &mut dyn Host, tab: usize) -> Vec<Item> {
    match host.wardrobe() {
        Some(snapshot) => snapshot_items(&snapshot, tab),
        None => wardrobe_items(tab),
    }
}

/// The wardrobe, opened from the menu.
pub struct Wardrobe;
pub static WARDROBE: Wardrobe = Wardrobe;

impl OverlayScreen for Wardrobe {
    fn id(&self) -> &'static str {
        WARDROBE_ID
    }
    fn title(&self) -> &'static str {
        "Wardrobe"
    }
    fn opened(&self, host: &mut dyn Host) {
        let mut s = state();
        s.sub = Sub::Wardrobe;
        s.tab = 0;
        s.items = items_for_tab(host, 0);
        s.opened = std::time::Instant::now();
        hits().clear();
    }
    fn key(&self, key: Key, host: &mut dyn Host) {
        if key == Key::Escape {
            host.choose("open:menu");
        }
    }
    fn click(&self, host: &mut dyn Host) {
        let (cursor, size) = {
            let s = state();
            (s.cursor, s.size)
        };
        let sp = Space::new(size.0, size.1);
        let hits = std::mem::take(&mut *hits());
        for (r, a) in hits.into_iter().rev() {
            if r.has(sp.design(cursor)) {
                run(a, host);
                return;
            }
        }
    }
    fn draw(&self, canvas: &mut dyn Canvas, host: &mut dyn Host) {
        let (cursor, size, tab, equipped) = {
            let s = state();
            (s.cursor, s.size, s.tab, s.equipped.clone())
        };
        let mut s = state();
        s.cursor = cursor;
        s.size = size;
        hits().clear();
        let f = fade(&s);
        let sp = Space::new(size.0, size.1);
        fill(
            canvas,
            sp.r(0.0, 0.0, 1100.0, 700.0),
            argb(0, 0, 0, (170.0 * f) as u8),
        );
        canvas.background();
        draw_wardrobe(
            canvas,
            host,
            &sp,
            f,
            argb(250, 194, 43, 255),
            cursor,
            tab,
            &equipped,
        );
        canvas.foreground();
    }
}

/// Registers the key and both screens. Call it once, where the client registers its cosmetics.
pub fn register() -> Result<(), horizon_hooks::TooLate> {
    horizon_hooks::actions::register(MAPPINGS)?;
    horizon_hooks::screens::register(&MENU)?;
    horizon_hooks::screens::register(&MODS)?;
    horizon_hooks::screens::register(&WARDROBE)
}

fn draw_wardrobe_preview(
    canvas: &mut dyn Canvas,
    _host: &mut dyn Host,
    sp: &Space,
    f: f32,
    accent: u32,
    cursor: (f32, f32),
    tab: usize,
    equipped: &[String],
    index: usize,
) {
    let r = sp.r(187.0, 54.0, 726.0, 593.0);
    panel2(canvas, r, accent);
    let logo_r = sp.r(210.0, 77.0, 36.0, 36.0);
    draw::logo(
        canvas,
        logo_r.x + logo_r.w / 2.0,
        logo_r.y + logo_r.h / 2.0,
        36.0 * sp.s,
    );
    txt(
        canvas,
        sp,
        256.0,
        88.0,
        "PREVIEW",
        argb(242, 242, 244, (255.0 * f) as u8),
    );
    let back = sp.r(819.0, 77.0, 71.0, 35.0);
    cta(canvas, back, "BACK", false, back.has(cursor), accent);
    push_hit(back, Act::Back);

    let Some(Item(name, color, unlock, _slot)) = state().items.get(index).cloned() else {
        return;
    };
    let [red, green, blue] = color;
    let worn = equipped.iter().any(|e| e == &name);
    let free = unlock == "free";

    let stage = sp.r(210.0, 181.0, 430.0, 430.0);
    fill(canvas, stage, argb(15, 15, 20, 235));

    if tab == 0 {
        draw::vgrad(
            canvas,
            sp.r(330.0, 250.0, 240.0, 280.0),
            argb(red, green, blue, 220),
            argb(red / 2, green / 2, blue / 2, 255),
            24,
        );
        fill(
            canvas,
            sp.r(400.0, 300.0, 120.0, 40.0),
            argb(20, 20, 26, 255),
        );
    }
    fill(
        canvas,
        sp.r(430.0, 520.0, 40.0, 90.0),
        argb(38, 38, 48, 255),
    );
    fill(
        canvas,
        sp.r(480.0, 520.0, 40.0, 90.0),
        argb(38, 38, 48, 255),
    );
    fill(
        canvas,
        sp.r(415.0, 360.0, 110.0, 170.0),
        argb(52, 52, 66, 255),
    );
    fill(
        canvas,
        sp.r(430.0, 270.0, 80.0, 80.0),
        argb(214, 178, 148, 255),
    );
    if tab == 1 {
        fill(
            canvas,
            sp.r(420.0, 240.0, 100.0, 40.0),
            argb(red, green, blue, 255),
        );
        fill(
            canvas,
            sp.r(455.0, 220.0, 30.0, 40.0),
            argb(red, green, blue, 255),
        );
    }
    if tab == 2 {
        draw::vgrad(
            canvas,
            sp.r(380.0, 220.0, 160.0, 360.0),
            argb(red, green, blue, 60),
            argb(red, green, blue, 0),
            16,
        );
    }
    if tab == 3 {
        txt(canvas, sp, 455.0, 210.0, "✦", argb(red, green, blue, 255));
    }

    let right_x = 676.0;
    txt(
        canvas,
        sp,
        right_x,
        220.0,
        &name,
        argb(242, 242, 244, (255.0 * f) as u8),
    );
    let slot = match tab {
        0 => "Cape",
        1 => "Hat",
        2 => "Aura",
        _ => "Emote",
    };
    txt(
        canvas,
        sp,
        right_x,
        252.0,
        &format!("Slot: {slot}"),
        argb(141, 141, 153, (255.0 * f) as u8),
    );
    let note = match unlock.as_str() {
        "free" => "Free".to_string(),
        "code" => "Redeem code".to_string(),
        other => other.to_string(),
    };
    txt(
        canvas,
        sp,
        right_x,
        282.0,
        &note,
        argb(141, 141, 153, (255.0 * f) as u8),
    );

    txt(
        canvas,
        sp,
        right_x,
        340.0,
        "Equipped in this tab",
        argb(201, 199, 207, (255.0 * f) as u8),
    );
    let items = state().items.clone();
    let listed: Vec<&Item> = items
        .iter()
        .filter(|item| match *item {
            Item(n, _, u, _) => u == "free" && equipped.iter().any(|e| e.as_str() == n.as_str()),
        })
        .collect();
    if listed.is_empty() {
        txt(
            canvas,
            sp,
            right_x,
            372.0,
            "Nothing equipped",
            argb(141, 141, 153, (255.0 * f) as u8),
        );
    } else {
        let mut y = 372.0;
        for item in &listed {
            let Item(n, c, _, _) = item;
            fill(
                canvas,
                sp.r(right_x, y + 4.0, 14.0, 14.0),
                argb(c[0], c[1], c[2], 255),
            );
            txt(
                canvas,
                sp,
                right_x + 24.0,
                y,
                n,
                argb(242, 242, 244, (255.0 * f) as u8),
            );
            y += 28.0;
        }
    }

    let br = sp.r(right_x, 560.0, 200.0, 40.0);
    if free {
        cta(
            canvas,
            br,
            if worn { "EQUIPPED" } else { "EQUIP" },
            worn,
            br.has(cursor),
            accent,
        );
        push_hit(
            br,
            if worn {
                Act::Unequip(index)
            } else {
                Act::Equip(index)
            },
        );
    } else {
        fill(canvas, br, argb(35, 35, 45, 255));
        let w = canvas.text_width("LOCKED") * sp.s;
        canvas.text(
            (br.x + (br.w - w) / 2.0).floor(),
            (br.y + 12.0).floor(),
            "LOCKED",
            argb(242, 242, 244, (255.0 * f) as u8),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_hooks::screens::WardrobeItem;

    #[test]
    fn every_mod_has_a_category_and_crosshair_has_color() {
        assert!(MODELS.len() >= 20);
        for m in MODELS.iter() {
            assert!(CATS.contains(&m.category), "{}", m.name);
            if m.hud {
                assert!(!m.rows.is_empty(), "{}", m.name);
            }
        }
        let x = MODELS.iter().find(|m| m.id == "crosshair").unwrap();
        let names: Vec<&&str> = x.rows.iter().map(|(n, _)| n).collect();
        assert!(names.contains(&&"Color"));
        assert!(names.contains(&&"On a target"));
    }

    #[test]
    fn every_mod_is_reachable_in_every_view() {
        for cat in 0..CATS.len() {
            for view in 0..VIEWS.len() {
                let pages = page_count(cat, view);
                assert!(pages >= 1, "cat {cat} view {view}");
                let (cols, ch) = view_layout(view);
                let visible_rows = (GRID.3 / (ch + GAP)).floor() as usize;
                let per_page = (visible_rows * cols).max(1);
                let shown: Vec<usize> = MODELS
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| cat == 0 || m.category == CATS[cat])
                    .map(|(i, _)| i)
                    .collect();
                let mut seen = vec![false; MODELS.len()];
                for page in 0..pages {
                    let start = page * per_page;
                    for row in 0..visible_rows {
                        for col in 0..cols {
                            if let Some(&i) = shown.get(start + row * cols + col) {
                                seen[i] = true;
                            }
                        }
                    }
                }
                assert!(
                    shown.iter().all(|i| seen[*i]),
                    "unreachable mod in cat {cat} view {view}"
                );
            }
        }
    }

    #[test]
    fn paged_pages_match_the_card_grid() {
        // Grid: 3 rows of 2; list: 5 rows of 1; compact: 5 rows of 3.
        assert_eq!(page_count(0, 0), MODELS.len().div_ceil(6));
        assert_eq!(page_count(0, 1), MODELS.len().div_ceil(5));
        assert_eq!(page_count(0, 2), MODELS.len().div_ceil(15));
        assert!(page_count(0, 0) > 1, "the list must be paginated");
    }

    #[test]
    fn wardrobe_cards_and_redeem_fit_the_panel() {
        // 3 columns, 2 rows of 206px cards, then the redeem bar.
        let cols = 3usize;
        let gap = 14.0;
        let cw = (680.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let ch = 206.0;
        let step = 216.0;
        let grid_y = 181.0;
        let last_bottom = grid_y + step + ch;
        let redeem_bottom = 611.0 + 35.0;
        assert!(last_bottom < 611.0, "cards overlap the redeem bar");
        assert!(redeem_bottom <= 647.0, "redeem leaves the panel");
        assert!(cw > 200.0, "card too narrow: {cw}");
        for col in 0..cols {
            let left = 210.0 + col as f32 * (cw + gap);
            assert!(left + cw <= 913.0, "card leaves the panel at col {col}");
        }
    }

    #[test]
    fn settings_rows_clear_the_buttons() {
        // Rows start at 222, every 39px, labels 15px tall; RESET/EDIT HUD start at 543.
        let max_rows = 8; // Crosshair
        let last_label_bottom = 222.0 + (max_rows - 1) as f32 * 39.0 + 10.0 + 15.0;
        assert!(last_label_bottom < 543.0, "rows overlap the buttons");
    }

    /// The preview's state and hits live in statics; one test owns them.
    static TEST_STATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn every_wardrobe_preview_draws_its_item_and_button() {
        struct RecordingCanvas {
            texts: Vec<String>,
        }
        impl Canvas for RecordingCanvas {
            fn size(&self) -> (f32, f32) {
                (1100.0, 700.0)
            }
            fn cursor(&self) -> (f32, f32) {
                (0.0, 0.0)
            }
            fn quad(&mut self, _points: [[f32; 2]; 4], _argb: u32) {}
            fn text(&mut self, _x: f32, _y: f32, text: &str, _argb: u32, _shadow: bool) {
                self.texts.push(text.to_string());
            }
            fn text_key(&mut self, _x: f32, _y: f32, key: &str, _argb: u32, _shadow: bool) {
                self.texts.push(key.to_string());
            }
            fn text_width(&self, text: &str) -> f32 {
                text.len() as f32 * 8.0
            }
            fn key_width(&self, _key: &str) -> f32 {
                60.0
            }
            fn key_text(&self, key: &str) -> String {
                key.to_string()
            }
            fn background(&mut self) {}
            fn foreground(&mut self) {}
        }

        struct RecordingHost;
        impl Host for RecordingHost {
            fn close(&mut self) {}
            fn choose(&mut self, _id: &str) {}
            fn entries(&mut self) -> Vec<horizon_hooks::screens::Entry> {
                Vec::new()
            }
            fn refresh(&mut self) {}
            fn notify(&mut self, _id: String) {}
        }

        let _serial = TEST_STATE.lock().unwrap_or_else(|e| e.into_inner());
        for tab in 0..TABS.len() {
            for index in 0..wardrobe_items(tab).len() {
                let item = &wardrobe_items(tab)[index];
                state().items = wardrobe_items(tab);
                let mut canvas = RecordingCanvas { texts: Vec::new() };
                let sp = Space::new(1100.0, 700.0);
                hits().clear();
                draw_wardrobe_preview(
                    &mut canvas,
                    &mut RecordingHost,
                    &sp,
                    1.0,
                    0,
                    (0.0, 0.0),
                    tab,
                    &[],
                    index,
                );
                assert!(
                    canvas.texts.iter().any(|t| t == &item.0),
                    "missing {} in tab {tab}",
                    item.0
                );
                assert!(canvas.texts.iter().any(|t| t == "BACK"), "BACK missing");
                let button = if item.2 == "free" { "EQUIP" } else { "LOCKED" };
                assert!(
                    canvas.texts.iter().any(|t| t == button),
                    "missing {button} for {}",
                    item.0
                );
                let hit = hits().iter().any(|(_, a)| match a {
                    Act::Equip(i) | Act::Unequip(i) => *i == index,
                    _ => false,
                });
                assert_eq!(hit, item.2 == "free", "{} button hit in tab {tab}", item.0);
            }
        }
    }

    #[test]
    fn wardrobe_uses_the_launcher_snapshot_and_wears_through_the_host() {
        let _serial = TEST_STATE.lock().unwrap_or_else(|e| e.into_inner());
        struct RecordingHost {
            snapshot: WardrobeSnapshot,
            wears: Vec<(String, Option<String>)>,
            notified: Vec<String>,
        }
        impl Host for RecordingHost {
            fn close(&mut self) {}
            fn choose(&mut self, _id: &str) {}
            fn entries(&mut self) -> Vec<horizon_hooks::screens::Entry> {
                Vec::new()
            }
            fn refresh(&mut self) {}
            fn enabled(&self, _id: &str) -> bool { true }
            fn wardrobe(&self) -> Option<WardrobeSnapshot> {
                Some(self.snapshot.clone())
            }
            fn wear(&mut self, slot: &str, item: Option<&str>) {
                self.wears.push((slot.to_string(), item.map(str::to_string)));
            }
            fn notify(&mut self, id: String) {
                self.notified.push(id);
            }
        }

        let mut host = RecordingHost {
            snapshot: WardrobeSnapshot {
                account: "Alex".into(),
                items: vec![
                    WardrobeItem {
                        id: "cape_1".into(),
                        name: "Cape".into(),
                        slot: "back".into(),
                        owned: true,
                        equipped: false,
                        unlock: String::new(),
                    },
                    WardrobeItem {
                        id: "hat_1".into(),
                        name: "Hat".into(),
                        slot: "head".into(),
                        owned: true,
                        equipped: false,
                        unlock: String::new(),
                    },
                    WardrobeItem {
                        id: "gold".into(),
                        name: "Gold".into(),
                        slot: "aura".into(),
                        owned: false,
                        equipped: false,
                        unlock: "Not yours".into(),
                    },
                ],
            },
            wears: Vec::new(),
            notified: Vec::new(),
        };
        state().items = items_for_tab(&mut host, 0);
        assert_eq!(state().items.len(), 1);
        assert_eq!(state().items[0].0, "cape_1");
        assert_eq!(state().items[0].3, "back");
        state().items = items_for_tab(&mut host, 2);
        assert!(state().items.is_empty(), "an unowned aura is not listed");
        state().items = items_for_tab(&mut host, 0);
        state().tab = 0;

        run(Act::Equip(0), &mut host);
        assert_eq!(host.wears, vec![("back".to_string(), Some("cape_1".to_string()))]);
        assert_eq!(host.notified, vec!["equip:cape_1".to_string()]);
        run(Act::Equip(0), &mut host);
        assert_eq!(host.wears[1], ("back".to_string(), None));
        assert_eq!(host.notified[1], "unequip:cape_1".to_string());
    }

    #[test]
    fn preview_equip_and_unequip_notify_the_host() {
        let _serial = TEST_STATE.lock().unwrap_or_else(|e| e.into_inner());
        struct RecordingHost {
            notified: Vec<String>,
        }
        impl Host for RecordingHost {
            fn close(&mut self) {}
            fn choose(&mut self, _id: &str) {}
            fn entries(&mut self) -> Vec<horizon_hooks::screens::Entry> {
                Vec::new()
            }
            fn refresh(&mut self) {}
            fn notify(&mut self, id: String) {
                self.notified.push(id);
            }
        }

        state().sub = Sub::WardrobePreview(0);
        state().tab = 0;
        state().items = wardrobe_items(0);
        state().equipped.clear();
        let id = wardrobe_item(0, 0).0.to_string();
        let mut host = RecordingHost {
            notified: Vec::new(),
        };
        run(Act::Equip(0), &mut host);
        assert_eq!(state().equipped, vec![id.clone()]);
        assert_eq!(host.notified, vec![format!("equip:{id}")]);
        run(Act::Equip(0), &mut host);
        assert!(state().equipped.is_empty());
        assert_eq!(host.notified[1], format!("unequip:{id}"));
        run(Act::Back, &mut host);
        assert_eq!(state().sub, Sub::Wardrobe);
    }
}
