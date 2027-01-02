//! The mods list, one entry per feature, and the options each one really has.

//! Rows map to the game's own settings (`horizon_client_render::pvp`), so an option never
//! exists here that the game cannot store.

use std::sync::LazyLock;

pub enum Kind {
    Toggle(bool),
    Cycle(&'static [&'static str], usize),
}

pub struct ModDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub desc: &'static str,
    pub icon: &'static str,
    /// This mod's accent; it never changes another mod's colours.
    pub color: [u8; 3],
    pub rows: &'static [(&'static str, Kind)],
    pub on: bool,
    pub hud: bool,
}

const CORNERS: &[&str] = &["Top left", "Top right", "Bottom left", "Bottom right"];

fn hud_rows(position: usize, armor: bool) -> Vec<(&'static str, Kind)> {
    // Each widget owns its position (and, for armour, its own rows). Shared box, opacity,
    // text colour and shadow stay out of a widget's list so one widget never changes another.
    let mut rows: Vec<(&'static str, Kind)> = vec![("Position", Kind::Cycle(CORNERS, position))];
    if armor {
        rows.push(("Show percent", Kind::Toggle(false)));
        rows.push(("Spacing", Kind::Cycle(&["0", "1", "2", "3", "4"], 2)));
    }
    rows
}

fn hud(
    id: &'static str,
    name: &'static str,
    category: &'static str,
    desc: &'static str,
    position: usize,
    on: bool,
    armor: bool,
) -> ModDef {
    ModDef {
        id,
        name,
        category,
        desc,
        icon: icon_for(category),
        color: color_for(category),
        rows: Box::leak(hud_rows(position, armor).into_boxed_slice()),
        on,
        hud: true,
    }
}

fn plain(
    id: &'static str,
    name: &'static str,
    category: &'static str,
    desc: &'static str,
    rows: &'static [(&'static str, Kind)],
    on: bool,
) -> ModDef {
    ModDef {
        id,
        name,
        category,
        desc,
        icon: icon_for(category),
        color: color_for(category),
        rows,
        on,
        hud: false,
    }
}

fn icon_for(category: &str) -> &'static str {
    match category {
        "Combat" => "⚔",
        "Player" => "♟",
        "Info" => "ℹ",
        _ => "◈",
    }
}

fn color_for(category: &str) -> [u8; 3] {
    match category {
        "Combat" => [0xF9, 0xC2, 0x2B],
        "Player" => [0x6E, 0xDC, 0xF5],
        "Info" => [0x6E, 0xDC, 0x8A],
        _ => [0xB4, 0x7A, 0xFF],
    }
}

/// The list. `on` mirrors the game defaults; a mod without a setting yet is a plain toggle.
pub static MODS: std::sync::LazyLock<Vec<ModDef>> = LazyLock::new(|| {
    vec![
        hud("cps", "CPS", "Info", "Clicks per second", 0, true, false),
        hud("combo", "Combo", "Combat", "Hits in a row", 0, false, false),
        hud(
            "reach",
            "Reach",
            "Combat",
            "Last hit range",
            0,
            false,
            false,
        ),
        plain(
            "combat18",
            "1.8 Combat",
            "Combat",
            "Old PvP feel",
            &[
                ("Attack meter", Kind::Toggle(false)),
                ("Mute new sounds", Kind::Toggle(false)),
                ("1.8 crouch pose", Kind::Toggle(false)),
                ("Own worlds: 1.8", Kind::Toggle(false)),
            ],
            false,
        ),
        hud(
            "keys",
            "Keystrokes",
            "Info",
            "Keys you press",
            2,
            true,
            false,
        ),
        hud("armour", "Armor", "Player", "Durability", 3, true, true),
        hud(
            "effects",
            "Effects",
            "Player",
            "Potion timers",
            1,
            false,
            false,
        ),
        hud(
            "held",
            "Held item",
            "Player",
            "Count you carry",
            3,
            false,
            false,
        ),
        hud(
            "speed",
            "Speed",
            "Player",
            "Blocks per second",
            0,
            false,
            false,
        ),
        hud("fps", "FPS", "Info", "Frame rate", 0, true, false),
        hud("ping", "Ping", "Info", "Server delay", 0, false, false),
        plain(
            "chat",
            "Chat",
            "Visual",
            "Chat extras",
            &[
                ("Timestamps", Kind::Toggle(false)),
                ("Stack repeats", Kind::Toggle(false)),
                ("Click to copy", Kind::Toggle(false)),
                ("Ctrl+F search", Kind::Toggle(false)),
            ],
            false,
        ),
        hud("clock", "Clock", "Info", "Local time", 1, false, false),
        hud("coords", "Coords", "Info", "XYZ and facing", 0, true, false),
        plain(
            "crosshair",
            "Crosshair",
            "Combat",
            "Shape and color",
            &[
                (
                    "Shape",
                    Kind::Cycle(&["Cross", "T", "X", "Circle", "Square", "Dot"], 0),
                ),
                ("Size", Kind::Cycle(&["3", "5", "7", "9", "11"], 2)),
                ("Gap", Kind::Cycle(&["0", "1", "2", "3"], 0)),
                ("Thickness", Kind::Cycle(&["1", "2", "3"], 0)),
                (
                    "Color",
                    Kind::Cycle(&["Inverted", "White", "Gold", "Red", "Green"], 0),
                ),
                ("Outline", Kind::Toggle(false)),
                ("Center dot", Kind::Toggle(false)),
                ("On a target", Kind::Cycle(&["Off", "Red", "Gold"], 0)),
            ],
            false,
        ),
        plain(
            "hit",
            "Hit color",
            "Combat",
            "Hurt flash",
            &[
                ("Color", Kind::Cycle(&["Red", "Gold", "White", "Blue"], 0)),
                (
                    "Strength",
                    Kind::Cycle(&["0%", "15%", "30%", "50%", "75%"], 2),
                ),
            ],
            false,
        ),
        plain(
            "hitboxes",
            "Hitboxes",
            "Combat",
            "F3+B boxes",
            &[
                ("Eye line", Kind::Toggle(true)),
                ("Look line", Kind::Toggle(true)),
                ("Thickness", Kind::Cycle(&["1.0", "2.5"], 1)),
                ("Color", Kind::Cycle(&["White", "Gold", "Red"], 0)),
            ],
            false,
        ),
        plain(
            "itemview",
            "Item view",
            "Player",
            "Fire and shield",
            &[
                ("Lower fire", Kind::Cycle(&["0%", "25%", "50%"], 0)),
                ("Shield size", Kind::Cycle(&["50%", "75%", "100%"], 2)),
                ("Totem size", Kind::Cycle(&["50%", "75%", "100%"], 2)),
                ("Level numbers", Kind::Toggle(false)),
                (
                    "Glint color",
                    Kind::Cycle(&["Off", "Gold", "Red", "Aqua"], 0),
                ),
            ],
            false,
        ),
        plain(
            "outline",
            "Block outline",
            "Visual",
            "The looked-at box",
            &[
                ("Color", Kind::Cycle(&["Black", "White", "Gold"], 0)),
                ("Opacity", Kind::Cycle(&["20%", "40%", "70%", "100%"], 1)),
                ("Thickness", Kind::Cycle(&["1", "2", "3"], 0)),
            ],
            false,
        ),
        hud("server", "Server", "Info", "Address", 0, false, false),
        plain(
            "worldview",
            "World view",
            "Visual",
            "Time and weather",
            &[
                (
                    "Time",
                    Kind::Cycle(&["World's", "Day", "Sunset", "Night"], 0),
                ),
                ("Weather", Kind::Cycle(&["World's", "Clear", "Rain"], 0)),
                ("Clear water", Kind::Toggle(false)),
                ("Clear lava", Kind::Toggle(false)),
            ],
            false,
        ),
    ]
});
