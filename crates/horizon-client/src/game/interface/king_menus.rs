//! What King Client's menus (`horizon_king_menus`) ask of the game: the HUD widgets' state,
//! switching them, and moving between the screens.

#[path = "king_menus/art.rs"]
mod art;
#[path = "king_menus/ui.rs"]
mod ui;

use super::*;
use horizon_hooks::screens::{Entry, Host, Key, OverlayScreen};
use horizon_king_menus::{MENU, MODS, MODS_ID, WARDROBE, data::MODS as LIST};
use mod_api::{DrawContext, GuiVertex};
use std::sync::{Mutex, MutexGuard, OnceLock};

impl Game<'_> {
    fn king_widget(&mut self, id: &str) -> Option<&mut bool> {
        let hud = &mut self.settings.extras.pvp.hud;
        Some(match id {
            "fps" => &mut hud.fps,
            "cps" => &mut hud.cps,
            "keys" => &mut hud.keys,
            "coords" => &mut hud.coords,
            "armour" => &mut hud.armour,
            "effects" => &mut hud.effects,
            "held" => &mut hud.held,
            "ping" => &mut hud.ping,
            "server" => &mut hud.server,
            "combo" => &mut hud.combo,
            "reach" => &mut hud.reach,
            "speed" => &mut hud.speed,
            "clock" => &mut hud.clock,
            _ => return None,
        })
    }

    /// Whether a mod is on, read from the PvP settings.
    pub(in crate::game) fn king_on(&self, id: &str) -> bool {
        let pvp = &self.settings.extras.pvp;
        return if id == "crosshair" {
            let c = &pvp.crosshair;
            c.shape != horizon_client_render::pvp::Shape::Cross
                || c.size != 7
                || c.gap != 0
                || c.thickness != 1
                || c.colour != horizon_client_render::pvp::Colour::Inverted
                || c.outline
                || c.dot
                || c.hover.is_some()
        } else if let Some(on) = hud_bool(&pvp.hud, id) {
            on
        } else {
            match id {
                "hitboxes" => pvp.hitboxes.eye_line || pvp.hitboxes.look_line,
                "hit" => pvp.hit.opacity > 0,
                "outline" => pvp.outline.opacity > 0 || pvp.outline.thickness > 1,
                "itemview" => {
                    pvp.tweaks.fire_lower > 0
                        || pvp.tweaks.shield_size != 100
                        || pvp.tweaks.totem_size != 100
                        || pvp.tweaks.numeric_enchants
                        || pvp.tweaks.glint.is_some()
                }
                "combat18" => {
                    pvp.combat.indicator
                        || pvp.combat.sounds
                        || pvp.tweaks.legacy_crouch_pose
                        || pvp.combat.rules
                }
                "chat" => {
                    pvp.chat.timestamps || pvp.chat.compact || pvp.chat.copy || pvp.chat.search
                }
                "worldview" => {
                    pvp.tweaks.clear_water
                        || pvp.tweaks.clear_lava
                        || pvp.tweaks.time.is_some()
                        || pvp.tweaks.weather.is_some()
                }
                _ => false,
            }
        };
    }
}

struct V3State {
    ui: ui::Ui,
    account_initialized: bool,
    selected_account_from_file: bool,
    window: (f32, f32),
}

static V3_STATE: OnceLock<Mutex<V3State>> = OnceLock::new();

fn v3_state() -> MutexGuard<'static, V3State> {
    V3_STATE
        .get_or_init(|| Mutex::new(load_v3_state()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn valid_offline_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn game_file(name: &str) -> Option<std::path::PathBuf> {
    match std::env::current_dir() {
        Ok(dir) => Some(dir.join(name)),
        Err(error) => {
            log::warn!("King Client: could not locate the game directory: {error}");
            None
        }
    }
}

fn read_game_file(name: &str) -> Option<String> {
    let path = game_file(name)?;
    match std::fs::read_to_string(&path) {
        Ok(contents) => Some(contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            log::warn!("King Client: could not read {}: {error}", path.display());
            None
        }
    }
}

fn write_game_file(name: &str, contents: &str) {
    if let Some(path) = game_file(name)
        && let Err(error) = std::fs::write(&path, contents)
    {
        log::warn!("King Client: could not write {}: {error}", path.display());
    }
}

fn load_v3_state() -> V3State {
    let mut state = ui::Ui::new();
    state.screen = ui::Screen::Menu;

    if let Some(contents) = read_game_file("king_client.cfg") {
        for line in contents.lines() {
            if let Some(value) = line.strip_prefix("view ") {
                state.view = value.parse().unwrap_or(0).min(2);
            } else if let Some(value) = line.strip_prefix("accent ") {
                state.accent = value.parse().unwrap_or(0).min(ui::ACCENTS.len() - 1);
            } else if let Some(value) = line.strip_prefix("background ") {
                state.background_id = value.parse().unwrap_or(0).min(ui::BACKGROUNDS.len() - 1);
            }
        }
    }

    let accounts: Vec<String> = read_game_file("king_accounts.txt")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|name| valid_offline_name(name))
        .map(str::to_owned)
        .fold(Vec::new(), |mut names, name| {
            if names.len() < 6 && !names.iter().any(|old| old.eq_ignore_ascii_case(&name)) {
                names.push(name);
            }
            names
        });
    state.accounts = accounts;
    let selected = read_game_file("king_account.txt")
        .map(|name| name.trim().to_owned())
        .filter(|name| valid_offline_name(name));
    let selected_account_from_file = selected.is_some();
    if let Some(name) = selected {
        if !state
            .accounts
            .iter()
            .any(|account| account.eq_ignore_ascii_case(&name))
            && state.accounts.len() < 6
        {
            state.accounts.push(name.clone());
        }
        state.account = state
            .accounts
            .iter()
            .position(|account| account.eq_ignore_ascii_case(&name))
            .unwrap_or(0);
    }
    if state.accounts.is_empty() {
        state.accounts.push("Steve".into());
    }

    V3State {
        ui: state,
        account_initialized: false,
        selected_account_from_file,
        window: (ui::W, ui::H),
    }
}

fn save_v3_config(state: &ui::Ui) {
    write_game_file(
        "king_client.cfg",
        &format!(
            "view {}\naccent {}\nbackground {}\n",
            state.view, state.accent, state.background_id
        ),
    );
}

fn save_v3_account(state: &ui::Ui, name: &str) {
    write_game_file("king_account.txt", &format!("{name}\n"));
    write_game_file(
        "king_accounts.txt",
        &format!("{}\n", state.accounts.join("\n")),
    );
}

fn sync_v3_from_host(state: &mut V3State, host: &dyn Host) {
    if !state.account_initialized {
        if let Some(name) = host.account().filter(|name| valid_offline_name(name)) {
            if !state.selected_account_from_file {
                if !state
                    .ui
                    .accounts
                    .iter()
                    .any(|account| account.eq_ignore_ascii_case(&name))
                    && state.ui.accounts.len() < 6
                {
                    state.ui.accounts.push(name.clone());
                }
                if let Some(index) = state
                    .ui
                    .accounts
                    .iter()
                    .position(|account| account.eq_ignore_ascii_case(&name))
                {
                    state.ui.account = index;
                }
            }
        }
        state.account_initialized = true;
    }

    for (i, model) in LIST.iter().enumerate() {
        state.ui.enabled[i] = host.enabled(model.id);
        if let Some(values) = host.values(model.id) {
            for (saved, current) in state.ui.values[i].iter_mut().zip(values) {
                *saved = current;
            }
        }
    }

    if let Some(wardrobe) = host.wardrobe() {
        state.ui.items = wardrobe
            .items
            .iter()
            .map(|item| ui::Item {
                id: item.id.clone(),
                name: item.name.clone(),
                slot: item.slot.clone(),
                locked: !item.owned,
                note: if item.owned {
                    "Owned".into()
                } else {
                    item.unlock.clone()
                },
            })
            .collect();
        state.ui.equipped = wardrobe
            .items
            .iter()
            .filter(|item| item.equipped)
            .map(|item| item.id.clone())
            .collect();
    } else if state.ui.items.is_empty() {
        state.ui.items = [
            ("King Crest", "back"),
            ("Ice", "back"),
            ("Ramadan", "back"),
            ("Galaxy", "back"),
            ("Fire", "back"),
            ("Royal Cape", "back"),
            ("Tarboosh", "head"),
            ("Headphones", "head"),
            ("Fire Crown", "head"),
            ("Ice Crown", "head"),
            ("Royal Crown", "head"),
            ("Gold Aura", "aura"),
            ("Royal Wave", "emote"),
            ("King Bow", "emote"),
        ]
        .into_iter()
        .map(|(name, slot)| ui::Item {
            id: name.to_lowercase().replace(' ', "_"),
            name: name.into(),
            slot: slot.into(),
            locked: true,
            note: "Sign in to load wardrobe".into(),
        })
        .collect();
        state.ui.equipped.clear();
    }
}

fn apply_v3_changes(
    before_enabled: &[bool],
    before_values: &[Vec<usize>],
    state: &ui::Ui,
    host: &mut dyn Host,
) {
    for (i, model) in LIST.iter().enumerate() {
        if before_enabled.get(i) != state.enabled.get(i) {
            host.set_enabled(model.id, state.enabled[i]);
        }
        for (row, (&before, &after)) in before_values[i].iter().zip(&state.values[i]).enumerate() {
            if before != after {
                host.set(model.id, row, after);
            }
        }
    }
}

struct V3Painter<'a> {
    draw: &'a mut dyn DrawContext,
    scale: f32,
    offset: [f32; 2],
    clipped: bool,
}

impl V3Painter<'_> {
    fn at(&self, point: [f32; 2]) -> [f32; 2] {
        [
            self.offset[0] + point[0] * self.scale,
            self.offset[1] + point[1] * self.scale,
        ]
    }

    fn pop_clip(&mut self) {
        if self.clipped {
            self.clipped = false;
            if let Err(error) = self.draw.pop_clip() {
                log::warn!("King Client: could not close UI clip: {error:?}");
            }
        }
    }
}

impl ui::Painter for V3Painter<'_> {
    fn triangles(&mut self, triangles: &[[ui::Vertex; 3]]) {
        let translated: Vec<[GuiVertex; 3]> = triangles
            .iter()
            .map(|triangle| {
                triangle.map(|(position, argb)| GuiVertex {
                    pos: self.at(position),
                    argb,
                })
            })
            .collect();
        self.draw.triangles(&translated);
    }

    fn text(&mut self, x: f32, y: f32, text: &str, argb: u32, size: f32, centered: bool) {
        let scale = size * self.scale / 10.0;
        let [mut x, y] = self.at([x, y]);
        if centered {
            x -= self.draw.text_width(text) * scale / 2.0;
        }
        self.draw
            .text_scaled(text, [x, y - 4.0 * scale], argb, false, scale);
    }

    fn clip(&mut self, rect: Option<ui::Rect>) {
        self.pop_clip();
        if let Some(rect) = rect {
            let [x, y] = self.at([rect.x, rect.y]);
            self.clipped =
                match self
                    .draw
                    .push_clip([x, y, rect.w * self.scale, rect.h * self.scale])
                {
                    Ok(()) => true,
                    Err(error) => {
                        log::warn!("King Client: could not open UI clip: {error:?}");
                        false
                    }
                };
        }
    }
}

impl Drop for V3Painter<'_> {
    fn drop(&mut self) {
        self.pop_clip();
    }
}

pub(super) fn draw_v3(draw: &mut dyn DrawContext, cursor: (f32, f32), host: &mut dyn Host) {
    let mut state = v3_state();
    sync_v3_from_host(&mut state, host);
    let [width, height] = draw.size();
    state.window = (width, height);
    let (scale, offset) = ui_fit(width, height);
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    draw.fill(
        [0.0, 0.0, width, height],
        ui::BACKGROUNDS[state.ui.background_id % ui::BACKGROUNDS.len()].1,
    );
    let mut painter = V3Painter {
        draw,
        scale,
        offset,
        clipped: false,
    };
    state.ui.draw(
        &mut painter,
        (
            (cursor.0 - offset[0]) / scale,
            (cursor.1 - offset[1]) / scale,
        ),
    );
}

fn ui_fit(width: f32, height: f32) -> (f32, [f32; 2]) {
    let scale = (width / ui::W).min(height / ui::H);
    (
        scale,
        [
            (width - ui::W * scale) / 2.0,
            (height - ui::H * scale) / 2.0,
        ],
    )
}

pub(super) fn open_v3() {
    v3_state().ui.screen = ui::Screen::Menu;
}

pub(super) fn key_v3(key: Key, host: &mut dyn Host) {
    let mut state = v3_state();
    match key {
        Key::Trigger => host.close(),
        Key::Escape if state.ui.screen != ui::Screen::Menu => {
            state.ui.screen = ui::Screen::Menu;
        }
        Key::Escape => host.close(),
        Key::Digit(_) => {}
    }
}

pub(super) fn click_v3(cursor: (f32, f32), host: &mut dyn Host) {
    let mut state = v3_state();
    let (scale, offset) = ui_fit(state.window.0, state.window.1);
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    sync_v3_from_host(&mut state, host);
    let before_enabled = state.ui.enabled.clone();
    let before_values = state.ui.values.clone();
    let event = state.ui.click(
        (cursor.0 - offset[0]) / scale,
        (cursor.1 - offset[1]) / scale,
    );
    apply_v3_changes(&before_enabled, &before_values, &state.ui, host);
    if let Some(event) = event {
        match event {
            ui::Event::Changed => save_v3_config(&state.ui),
            ui::Event::Account(name) => save_v3_account(&state.ui, &name),
            ui::Event::Equip(id) => {
                if let Some(item) = state.ui.items.iter().find(|item| item.id == id) {
                    if !item.locked {
                        host.wear(&item.slot, Some(&id));
                    }
                }
            }
            ui::Event::Unequip(id) => {
                if let Some(item) = state.ui.items.iter().find(|item| item.id == id) {
                    host.wear(&item.slot, None);
                }
            }
            ui::Event::Close => host.close(),
            ui::Event::EditHud => host.choose("open:hud_editor"),
            ui::Event::RedeemCode => host.notify("redeem".into()),
            ui::Event::Singleplayer
            | ui::Event::Multiplayer
            | ui::Event::Options
            | ui::Event::Quit => {}
        }
    }
}

pub(super) fn scroll_v3(down: bool) {
    v3_state().ui.scroll(down);
}

pub(super) fn type_v3(character: char) {
    v3_state().ui.typed(character);
}

impl Game<'_> {
    /// The mods screen's cards, or `None` when another screen is asking.
    pub(in crate::game) fn king_entries(&mut self) -> Option<Vec<Entry>> {
        if self.screen != Screen::Overlay(MODS_ID) {
            return None;
        }
        Some(
            LIST.iter()
                .map(|m| Entry {
                    id: m.id.into(),
                    label: if self.king_on(m.id) { "on" } else { "off" }.into(),
                })
                .collect(),
        )
    }

    /// Acts on a King menu's button. False for anything else (an emote's id).
    pub(in crate::game) fn king_choose(&mut self, id: &str) -> bool {
        if let Some(widget) = id.strip_prefix("toggle:") {
            if widget == "crosshair" {
                use horizon_client_render::pvp::{Crosshair, Shape};
                let c = &mut self.settings.extras.pvp.crosshair;
                *c = if c.changed() {
                    Crosshair::default()
                } else {
                    Crosshair {
                        shape: Shape::T,
                        outline: true,
                        ..Crosshair::default()
                    }
                };
                self.settings.save(&Self::options_path());
            } else if let Some(on) = self.king_widget(widget) {
                *on = !*on;
                self.settings.save(&Self::options_path());
            }
            return true;
        }
        let next: &'static dyn OverlayScreen = match id {
            "open:mods" => &MODS,
            "open:menu" => &MENU,
            "open:wardrobe" => &WARDROBE,
            "open:hud_editor" => {
                self.close_overlay();
                self.open_hud_editor(false);
                return true;
            }
            _ => return false,
        };
        self.open_overlay_screen(next);
        true
    }
}

// The King Client's mod list: read and write the PvP settings that back each mod.
// The overlay crate sends actions here; the values/options come from the same structs so the
// list and the game cannot disagree.

use horizon_client_render::pvp::Corner;
use horizon_client_render::pvp::{Colour, Crosshair, Hud, Shape};

pub(in crate::game) enum KingAction {
    Set { id: String, row: usize, idx: usize },
    Toggle { id: String, row: usize },
    Enable { id: String, on: bool },
    Reset { id: String },
    Notify(String),
}

const CORNERS: [&str; 4] = ["Top left", "Top right", "Bottom left", "Bottom right"];
const CROSS_SIZES: [&str; 5] = ["3", "5", "7", "9", "11"];
const HIT_STRENGTHS: [&str; 5] = ["0%", "15%", "30%", "50%", "75%"];
const OUTLINE_OPACITIES: [&str; 4] = ["20%", "40%", "70%", "100%"];
const HITBOX_THICKNESS: [&str; 2] = ["1.0", "2.5"];
const OUTLINE_THICKNESS: [&str; 3] = ["1", "2", "3"];

fn corner_index(c: Corner) -> usize {
    match c {
        Corner::TopLeft => 0,
        Corner::TopRight => 1,
        Corner::BottomLeft => 2,
        Corner::BottomRight => 3,
    }
}

fn corner_at(i: usize) -> Corner {
    match i % 4 {
        0 => Corner::TopLeft,
        1 => Corner::TopRight,
        2 => Corner::BottomLeft,
        _ => Corner::BottomRight,
    }
}

fn hud_bool(hud: &Hud, id: &str) -> Option<bool> {
    Some(match id {
        "cps" => hud.cps,
        "combo" => hud.combo,
        "reach" => hud.reach,
        "keys" => hud.keys,
        "armour" => hud.armour,
        "effects" => hud.effects,
        "held" => hud.held,
        "speed" => hud.speed,
        "fps" => hud.fps,
        "ping" => hud.ping,
        "server" => hud.server,
        "clock" => hud.clock,
        "coords" => hud.coords,
        _ => return None,
    })
}

fn hud_corner(hud: &Hud, id: &str) -> Option<Corner> {
    Some(match id {
        "cps" => hud.cps_corner,
        "combo" => hud.combo_corner,
        "reach" => hud.reach_corner,
        "keys" => hud.keys_corner,
        "armour" => hud.armour_corner,
        "effects" => hud.effects_corner,
        "held" => hud.held_corner,
        "speed" => hud.speed_corner,
        "fps" => hud.fps_corner,
        "ping" => hud.ping_corner,
        "server" => hud.server_corner,
        "clock" => hud.clock_corner,
        "coords" => hud.coords_corner,
        _ => return None,
    })
}

fn hud_set_bool(hud: &mut Hud, id: &str, on: bool) -> bool {
    match id {
        "cps" => hud.cps = on,
        "combo" => hud.combo = on,
        "reach" => hud.reach = on,
        "keys" => hud.keys = on,
        "armour" => hud.armour = on,
        "effects" => hud.effects = on,
        "held" => hud.held = on,
        "speed" => hud.speed = on,
        "fps" => hud.fps = on,
        "ping" => hud.ping = on,
        "server" => hud.server = on,
        "clock" => hud.clock = on,
        "coords" => hud.coords = on,
        _ => return false,
    }
    true
}

fn opacity_index(options: &[&str], v: u8) -> usize {
    let pct = (f32::from(v) / 100.0 * options.len() as f32).round() as usize;
    // options are evenly spaced percentages in the callers; fall back to nearest
    let mut best = 0;
    let mut bd = u8::MAX;
    for (i, o) in options.iter().enumerate() {
        let n: u8 = o.trim_end_matches('%').parse().unwrap_or(0);
        let d = n.abs_diff(v);
        if d < bd {
            bd = d;
            best = i;
        }
    }
    let _ = pct;
    best
}

pub(in crate::game) fn king_values(
    pvp: &horizon_client_render::pvp::Pvp,
    id: &str,
) -> Option<Vec<usize>> {
    match id {
        "crosshair" => {
            let c: &Crosshair = &pvp.crosshair;
            let shape = horizon_client_render::pvp::Shape::ALL
                .iter()
                .position(|s| *s == c.shape)
                .unwrap_or(0);
            let size = CROSS_SIZES
                .iter()
                .position(|o| o.parse::<u8>().ok() == Some(c.size))
                .unwrap_or(2);
            let gap = ["0", "1", "2", "3"]
                .iter()
                .position(|o| o.parse::<u8>().ok() == Some(c.gap))
                .unwrap_or(0);
            let thickness = ["1", "2", "3"]
                .iter()
                .position(|o| o.parse::<u8>().ok() == Some(c.thickness))
                .unwrap_or(0);
            let colour = ["inverted", "white", "yellow", "red", "green"]
                .iter()
                .position(|o| o == &c.colour.name())
                .unwrap_or(0);
            let hover = match c.hover {
                None => 0,
                Some(Colour::Red) => 1,
                Some(Colour::Yellow) => 2,
                Some(_) => 1,
            };
            Some(vec![
                shape,
                size,
                gap,
                thickness,
                colour,
                c.outline as usize,
                c.dot as usize,
                hover,
            ])
        }
        "hit" => Some(vec![
            ["red", "yellow", "white", "blue"]
                .iter()
                .position(|o| o == &pvp.hit.colour.name())
                .unwrap_or(0),
            opacity_index(&HIT_STRENGTHS, pvp.hit.opacity),
        ]),
        "hitboxes" => Some(vec![
            pvp.hitboxes.eye_line as usize,
            pvp.hitboxes.look_line as usize,
            HITBOX_THICKNESS
                .iter()
                .position(|o| {
                    (*o == "1.0" && pvp.hitboxes.thickness <= 17)
                        || (*o == "2.5" && pvp.hitboxes.thickness > 17)
                })
                .unwrap_or(1),
            ["white", "yellow", "red"]
                .iter()
                .position(|o| o == &pvp.hitboxes.colour.name())
                .unwrap_or(0),
        ]),
        "outline" => Some(vec![
            ["black", "white", "yellow"]
                .iter()
                .position(|o| o == &pvp.outline.colour.name())
                .unwrap_or(0),
            opacity_index(&OUTLINE_OPACITIES, pvp.outline.opacity),
            OUTLINE_THICKNESS
                .iter()
                .position(|o| o.parse::<u8>().ok() == Some(pvp.outline.thickness))
                .unwrap_or(0),
        ]),
        "itemview" => Some(vec![
            ["0", "25", "50"]
                .iter()
                .position(|o| o.parse::<u8>().ok() == Some(pvp.tweaks.fire_lower))
                .unwrap_or(0),
            ["50", "75", "100"]
                .iter()
                .position(|o| o.parse::<u8>().ok() == Some(pvp.tweaks.shield_size))
                .unwrap_or(2),
            ["50", "75", "100"]
                .iter()
                .position(|o| o.parse::<u8>().ok() == Some(pvp.tweaks.totem_size))
                .unwrap_or(2),
            pvp.tweaks.numeric_enchants as usize,
            match pvp.tweaks.glint {
                None => 0,
                Some(Colour::Yellow) => 1,
                Some(Colour::Red) => 2,
                Some(Colour::Cyan) => 3,
                Some(_) => 0,
            },
        ]),
        "combat18" => Some(vec![
            pvp.combat.indicator as usize,
            pvp.combat.sounds as usize,
            pvp.tweaks.legacy_crouch_pose as usize,
            pvp.combat.rules as usize,
        ]),
        "chat" => Some(vec![
            pvp.chat.timestamps as usize,
            pvp.chat.compact as usize,
            pvp.chat.copy as usize,
            pvp.chat.search as usize,
        ]),
        "worldview" => Some(vec![
            match pvp.tweaks.time {
                None => 0,
                Some(horizon_client_render::pvp::ViewTime::Morning) => 1,
                Some(horizon_client_render::pvp::ViewTime::Noon) => 1,
                Some(horizon_client_render::pvp::ViewTime::Sunset) => 2,
                Some(horizon_client_render::pvp::ViewTime::Midnight) => 3,
            },
            match pvp.tweaks.weather {
                None => 0,
                Some(horizon_client_render::pvp::ViewWeather::Clear) => 1,
                Some(horizon_client_render::pvp::ViewWeather::Rain) => 2,
                Some(_) => 0,
            },
            pvp.tweaks.clear_water as usize,
            pvp.tweaks.clear_lava as usize,
        ]),
        _ => hud_bool(&pvp.hud, id).map(|_| {
            let mut v = vec![corner_index(
                hud_corner(&pvp.hud, id).unwrap_or(Corner::TopLeft),
            )];
            if id == "armour" {
                v.push(pvp.hud.armour_percent as usize);
                v.push((pvp.hud.armour_gap / 2) as usize);
            }
            v
        }),
    }
}

pub(in crate::game) fn king_options(id: &str, row: usize) -> Option<Vec<String>> {
    let some =
        |v: &[&str]| -> Option<Vec<String>> { Some(v.iter().map(|s| (*s).to_string()).collect()) };
    let hud = LIST.iter().find(|m| m.id == id)?.hud;
    match (id, row) {
        ("crosshair", 0) => {
            return Some(
                ["Cross", "T", "X", "Circle", "Square", "Dot"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            );
        }
        ("crosshair", 1) => return some(&CROSS_SIZES),
        ("crosshair", 2) => return some(&["0", "1", "2", "3"]),
        ("crosshair", 3) => return some(&["1", "2", "3"]),
        ("crosshair", 4) => return some(&["Inverted", "White", "Gold", "Red", "Green"]),
        ("crosshair", 7) => return some(&["Off", "Red", "Gold"]),
        ("hit", 0) => return some(&["Red", "Gold", "White", "Blue"]),
        ("hit", 1) => return some(&HIT_STRENGTHS),
        ("hitboxes", 2) => return some(&HITBOX_THICKNESS[..]),
        ("hitboxes", 3) => return some(&["White", "Gold", "Red"]),
        ("outline", 0) => return some(&["Black", "White", "Gold"]),
        ("outline", 1) => return some(&OUTLINE_OPACITIES),
        ("outline", 2) => return some(&OUTLINE_THICKNESS),
        ("itemview", 0) => return some(&["0%", "25%", "50%"]),
        ("itemview", 1) => return some(&["50%", "75%", "100%"]),
        ("itemview", 2) => return some(&["50%", "75%", "100%"]),
        ("itemview", 4) => return some(&["Off", "Gold", "Red", "Aqua"]),
        ("worldview", 0) => return some(&["World's", "Day", "Sunset", "Night"]),
        ("worldview", 1) => return some(&["World's", "Clear", "Rain"]),
        (_, 0) if hud => return some(&CORNERS),
        ("armour", 2) => return some(&["0", "1", "2", "3", "4"]),
        _ => {}
    }
    None
}

pub(in crate::game) fn king_apply(
    pvp: &mut horizon_client_render::pvp::Pvp,
    id: &str,
    row: usize,
    idx: usize,
) {
    let idx = idx;
    match id {
        "crosshair" => {
            let c: &mut Crosshair = &mut pvp.crosshair;
            match row {
                0 => c.shape = horizon_client_render::pvp::Shape::ALL[idx % 6],
                1 => c.size = CROSS_SIZES[idx % 5].parse().unwrap_or(7),
                2 => c.gap = ["0", "1", "2", "3"][idx % 4].parse().unwrap_or(0),
                3 => c.thickness = ["1", "2", "3"][idx % 3].parse().unwrap_or(1),
                4 => {
                    c.colour = match idx % 5 {
                        0 => Colour::Inverted,
                        1 => Colour::White,
                        2 => Colour::Yellow,
                        3 => Colour::Red,
                        _ => Colour::Green,
                    }
                }
                5 => c.outline = idx % 2 == 1,
                6 => c.dot = idx % 2 == 1,
                _ => {
                    c.hover = match idx % 3 {
                        0 => None,
                        1 => Some(Colour::Red),
                        _ => Some(Colour::Yellow),
                    }
                }
            }
        }
        "hit" => match row {
            0 => {
                pvp.hit.colour = match idx % 4 {
                    0 => Colour::Red,
                    1 => Colour::Yellow,
                    2 => Colour::White,
                    _ => Colour::Blue,
                }
            }
            _ => {
                pvp.hit.opacity = HIT_STRENGTHS[idx % 5]
                    .trim_end_matches('%')
                    .parse()
                    .unwrap_or(30)
            }
        },
        "hitboxes" => match row {
            0 => pvp.hitboxes.eye_line = idx % 2 == 1,
            1 => pvp.hitboxes.look_line = idx % 2 == 1,
            2 => pvp.hitboxes.thickness = if idx % 2 == 0 { 10 } else { 25 },
            _ => {
                pvp.hitboxes.colour = match idx % 3 {
                    0 => Colour::White,
                    1 => Colour::Yellow,
                    _ => Colour::Red,
                }
            }
        },
        "outline" => match row {
            0 => {
                pvp.outline.colour = match idx % 3 {
                    0 => Colour::Black,
                    1 => Colour::White,
                    _ => Colour::Yellow,
                }
            }
            1 => {
                pvp.outline.opacity = OUTLINE_OPACITIES[idx % 4]
                    .trim_end_matches('%')
                    .parse()
                    .unwrap_or(40)
            }
            _ => pvp.outline.thickness = OUTLINE_THICKNESS[idx % 3].parse().unwrap_or(1),
        },
        "itemview" => match row {
            0 => pvp.tweaks.fire_lower = ["0", "25", "50"][idx % 3].parse().unwrap_or(0),
            1 => pvp.tweaks.shield_size = ["50", "75", "100"][idx % 3].parse().unwrap_or(100),
            2 => pvp.tweaks.totem_size = ["50", "75", "100"][idx % 3].parse().unwrap_or(100),
            3 => pvp.tweaks.numeric_enchants = idx % 2 == 1,
            _ => {
                pvp.tweaks.glint = match idx % 4 {
                    0 => None,
                    1 => Some(Colour::Yellow),
                    2 => Some(Colour::Red),
                    _ => Some(Colour::Cyan),
                }
            }
        },
        "combat18" => match row {
            0 => pvp.combat.indicator = idx % 2 == 1,
            1 => pvp.combat.sounds = idx % 2 == 1,
            2 => pvp.tweaks.legacy_crouch_pose = idx % 2 == 1,
            _ => pvp.combat.rules = idx % 2 == 1,
        },
        "chat" => match row {
            0 => pvp.chat.timestamps = idx % 2 == 1,
            1 => pvp.chat.compact = idx % 2 == 1,
            2 => pvp.chat.copy = idx % 2 == 1,
            _ => pvp.chat.search = idx % 2 == 1,
        },
        "worldview" => match row {
            0 => {
                pvp.tweaks.time = match idx % 4 {
                    0 => None,
                    1 => Some(horizon_client_render::pvp::ViewTime::Noon),
                    2 => Some(horizon_client_render::pvp::ViewTime::Sunset),
                    _ => Some(horizon_client_render::pvp::ViewTime::Midnight),
                }
            }
            1 => {
                pvp.tweaks.weather = match idx % 3 {
                    0 => None,
                    1 => Some(horizon_client_render::pvp::ViewWeather::Clear),
                    _ => Some(horizon_client_render::pvp::ViewWeather::Rain),
                }
            }
            2 => pvp.tweaks.clear_water = idx % 2 == 1,
            _ => pvp.tweaks.clear_lava = idx % 2 == 1,
        },
        _ => {
            // HUD widget: only its own rows (position, and armour's two extra rows).
            let is_armour = id == "armour";
            match row {
                0 => set_corner(&mut pvp.hud, id, corner_at(idx)),
                1 if is_armour => pvp.hud.armour_percent = idx % 2 == 1,
                2 if is_armour => pvp.hud.armour_gap = (idx % 5) as u8 * 2,
                _ => {}
            }
        }
    }
    let _ = idx;
}

fn set_corner(hud: &mut Hud, id: &str, c: Corner) {
    match id {
        "cps" => hud.cps_corner = c,
        "combo" => hud.combo_corner = c,
        "reach" => hud.reach_corner = c,
        "keys" => hud.keys_corner = c,
        "armour" => hud.armour_corner = c,
        "effects" => hud.effects_corner = c,
        "held" => hud.held_corner = c,
        "speed" => hud.speed_corner = c,
        "fps" => hud.fps_corner = c,
        "ping" => hud.ping_corner = c,
        "server" => hud.server_corner = c,
        "clock" => hud.clock_corner = c,
        "coords" => hud.coords_corner = c,
        _ => {}
    }
}

pub(in crate::game) fn king_toggle(
    pvp: &mut horizon_client_render::pvp::Pvp,
    id: &str,
    row: usize,
) {
    let values = king_values(pvp, id).unwrap_or_default();
    let cur = values.get(row).copied().unwrap_or(0);
    king_apply(pvp, id, row, 1 - cur);
}

pub(in crate::game) fn king_set_enabled(
    pvp: &mut horizon_client_render::pvp::Pvp,
    id: &str,
    on: bool,
) {
    if hud_bool(&pvp.hud, id).is_some() {
        hud_set_bool(&mut pvp.hud, id, on);
        return;
    }
    match id {
        "crosshair" => {
            if on {
                if !pvp.crosshair.changed() {
                    pvp.crosshair = Crosshair {
                        shape: Shape::T,
                        outline: true,
                        ..Crosshair::default()
                    };
                }
            } else {
                pvp.crosshair = Crosshair::default();
            }
        }
        "hitboxes" => {
            pvp.hitboxes.eye_line = on;
            pvp.hitboxes.look_line = on;
        }
        "hit" => {
            pvp.hit.colour = if on { Colour::Red } else { Colour::Red };
            pvp.hit.opacity = if on { 30 } else { 0 };
        }
        "outline" => {
            pvp.outline.colour = if on { Colour::Black } else { Colour::Black };
            pvp.outline.opacity = if on { 40 } else { 0 };
        }
        "combat18" => {
            pvp.combat.indicator = on;
            pvp.combat.sounds = on;
            pvp.tweaks.legacy_crouch_pose = on;
            pvp.combat.rules = on;
        }
        "chat" => {
            pvp.chat.timestamps = on;
            pvp.chat.compact = on;
            pvp.chat.copy = on;
            pvp.chat.search = on;
        }
        "itemview" => {
            if on {
                if !(pvp.tweaks.fire_lower > 0
                    || pvp.tweaks.shield_size != 100
                    || pvp.tweaks.totem_size != 100
                    || pvp.tweaks.numeric_enchants
                    || pvp.tweaks.glint.is_some())
                {
                    pvp.tweaks.fire_lower = 25;
                    pvp.tweaks.shield_size = 75;
                    pvp.tweaks.totem_size = 75;
                    pvp.tweaks.numeric_enchants = true;
                    pvp.tweaks.glint = Some(Colour::Yellow);
                }
            } else {
                pvp.tweaks.fire_lower = 0;
                pvp.tweaks.shield_size = 100;
                pvp.tweaks.totem_size = 100;
                pvp.tweaks.numeric_enchants = false;
                pvp.tweaks.glint = None;
            }
        }
        "worldview" => {
            if on {
                if pvp.tweaks.time.is_none()
                    && pvp.tweaks.weather.is_none()
                    && !pvp.tweaks.clear_water
                    && !pvp.tweaks.clear_lava
                {
                    pvp.tweaks.clear_water = true;
                }
            } else {
                pvp.tweaks.time = None;
                pvp.tweaks.weather = None;
                pvp.tweaks.clear_water = false;
                pvp.tweaks.clear_lava = false;
            }
        }
        _ => {}
    }
}

pub(in crate::game) fn king_reset(pvp: &mut horizon_client_render::pvp::Pvp, id: &str) {
    if hud_bool(&pvp.hud, id).is_some() {
        let defaults = Hud::default();
        if let Some(corner) = hud_corner(&defaults, id) {
            set_corner(&mut pvp.hud, id, corner);
        }
        if id == "armour" {
            pvp.hud.armour_percent = defaults.armour_percent;
            pvp.hud.armour_gap = defaults.armour_gap;
        }
        return;
    }
    match id {
        "crosshair" => {
            let c = &mut pvp.crosshair;
            c.shape = horizon_client_render::pvp::Shape::Cross;
            c.size = 7;
            c.gap = 0;
            c.thickness = 1;
            c.colour = Colour::Inverted;
            c.outline = false;
            c.dot = false;
            c.hover = None;
        }
        "hitboxes" => {
            pvp.hitboxes.eye_line = true;
            pvp.hitboxes.look_line = true;
            pvp.hitboxes.thickness = 25;
            pvp.hitboxes.colour = Colour::White;
        }
        "hit" => {
            pvp.hit.colour = Colour::Red;
            pvp.hit.opacity = 30;
        }
        "outline" => {
            pvp.outline.colour = Colour::Black;
            pvp.outline.opacity = 40;
            pvp.outline.thickness = 1;
        }
        "itemview" => {
            pvp.tweaks.fire_lower = 0;
            pvp.tweaks.shield_size = 100;
            pvp.tweaks.totem_size = 100;
            pvp.tweaks.numeric_enchants = false;
            pvp.tweaks.glint = None;
        }
        "combat18" => {
            pvp.combat.indicator = false;
            pvp.combat.sounds = false;
            pvp.tweaks.legacy_crouch_pose = false;
            pvp.combat.rules = false;
        }
        "chat" => {
            pvp.chat.timestamps = false;
            pvp.chat.compact = false;
            pvp.chat.copy = false;
            pvp.chat.search = false;
        }
        "worldview" => {
            pvp.tweaks.clear_water = false;
            pvp.tweaks.clear_lava = false;
            pvp.tweaks.time = None;
            pvp.tweaks.weather = None;
        }
        _ => {}
    }
}

pub(in crate::game) fn king_edit_hud(id: &str) -> bool {
    LIST.iter().find(|m| m.id == id).is_some_and(|m| m.hud)
}

impl Game<'_> {
    pub(in crate::game) fn king_apply_action(&mut self, a: KingAction) {
        let pvp = &mut self.settings.extras.pvp;
        match a {
            KingAction::Set { id, row, idx } => king_apply(pvp, &id, row, idx),
            KingAction::Toggle { id, row } => king_toggle(pvp, &id, row),
            KingAction::Enable { id, on } => king_set_enabled(pvp, &id, on),
            KingAction::Reset { id } => king_reset(pvp, &id),
            KingAction::Notify(msg) => {
                log::warn!("King Client menu action is unavailable: {msg}");
            }
        }
        self.settings.save(&Self::options_path());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client_render::pvp::{Hud, Pvp, ViewTime, ViewWeather};

    #[test]
    fn hud_widget_settings_change_only_that_widget() {
        let mut pvp = Pvp::default();
        king_apply(&mut pvp, "cps", 0, 3);
        assert_eq!(pvp.hud.cps_corner, Corner::BottomRight);
        assert_eq!(pvp.hud.fps_corner, Hud::default().fps_corner);
        assert_eq!(
            pvp.hud,
            Hud {
                cps_corner: Corner::BottomRight,
                ..Hud::default()
            }
        );
        assert_eq!(king_values(&pvp, "cps").unwrap(), [3]);
        assert!(king_options("cps", 1).is_none());

        king_reset(&mut pvp, "cps");
        assert_eq!(pvp.hud, Hud::default());
    }

    #[test]
    fn armour_reset_restores_only_its_own_defaults() {
        let mut pvp = Pvp::default();
        king_apply(&mut pvp, "armour", 0, 2);
        king_apply(&mut pvp, "armour", 1, 1);
        king_apply(&mut pvp, "armour", 2, 4);
        assert_eq!(pvp.hud.armour_corner, Corner::BottomLeft);
        assert!(pvp.hud.armour_percent);
        assert_eq!(pvp.hud.armour_gap, 8);

        king_reset(&mut pvp, "armour");
        assert_eq!(pvp.hud.armour_corner, Corner::BottomRight);
        assert!(!pvp.hud.armour_percent);
        assert_eq!(pvp.hud.armour_gap, Hud::default().armour_gap);
    }

    #[test]
    fn crosshair_enable_switch_applies_and_restores_the_default() {
        let mut pvp = Pvp::default();
        king_set_enabled(&mut pvp, "crosshair", true);
        assert_eq!(pvp.crosshair.shape, Shape::T);
        assert!(pvp.crosshair.outline);
        king_set_enabled(&mut pvp, "crosshair", false);
        assert_eq!(pvp.crosshair, Crosshair::default());
    }

    #[test]
    fn item_view_enable_switch_applies_and_restores_its_settings() {
        let mut pvp = Pvp::default();
        king_set_enabled(&mut pvp, "itemview", true);
        assert_eq!(pvp.tweaks.fire_lower, 25);
        assert_eq!(pvp.tweaks.shield_size, 75);
        assert_eq!(pvp.tweaks.totem_size, 75);
        assert!(pvp.tweaks.numeric_enchants);
        assert_eq!(pvp.tweaks.glint, Some(Colour::Yellow));

        king_set_enabled(&mut pvp, "itemview", false);
        assert_eq!(pvp.tweaks, horizon_client_render::pvp::Tweaks::default());
    }

    #[test]
    fn disabling_world_view_clears_all_local_overrides() {
        let mut pvp = Pvp::default();
        pvp.tweaks.time = Some(ViewTime::Sunset);
        pvp.tweaks.weather = Some(ViewWeather::Rain);
        pvp.tweaks.clear_water = true;
        pvp.tweaks.clear_lava = true;

        king_set_enabled(&mut pvp, "worldview", false);
        assert_eq!(pvp.tweaks.time, None);
        assert_eq!(pvp.tweaks.weather, None);
        assert!(!pvp.tweaks.clear_water);
        assert!(!pvp.tweaks.clear_lava);
    }
}
