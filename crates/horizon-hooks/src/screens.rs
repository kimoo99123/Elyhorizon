//! Overlay screens (docs/layers.md, "Platform registries"): a crate above the engine registers
//! a screen drawn over the world without pausing it, opened from a key mapping, without an
//! engine file naming it. The engine forwards the trigger key, the digit keys, Escape, clicks
//! and the trigger key let go to the registered screen, and draws it through [`Canvas`]; what
//! it offers and does is the registering crate's, asked through [`Host`].
use std::sync::OnceLock;

use crate::TooLate;
use crate::registry::Registry;

#[derive(Clone, Debug, PartialEq, Eq)]
/// One thing an overlay screen offers: a stable `id` the host acts on, and its `label`.
pub struct Entry {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// A key the engine forwards to the open overlay screen. `Trigger` is the screen's own
/// trigger mapping pressed again; `Digit` is a digit key's 0-based slot.
pub enum Key {
    Escape,
    Trigger,
    Digit(u8),
}

/// One item of a launcher wardrobe snapshot: an id, its name, its cosmetic slot, whether the
/// account owns it and what it wears in that slot. The client's in-game wardrobe shows these
/// instead of its own placeholder list; the launcher writes the snapshot from its saved
/// catalogue and answer before it starts the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WardrobeItem {
    pub id: String,
    pub name: String,
    /// The cosmetic slot as the service writes it (`head`, `back`, `aura`, `emote`, ...).
    pub slot: String,
    pub owned: bool,
    pub equipped: bool,
    /// Why it isn't owned yet (a code or a date), or empty when it is owned.
    pub unlock: String,
}

/// The signed-in account's wardrobe, as the launcher last saved it: the catalogue, what the
/// account owns and what each slot wears. `None` from a host that loaded nothing, and the
/// in-game wardrobe keeps its placeholder list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WardrobeSnapshot {
    pub account: String,
    pub items: Vec<WardrobeItem>,
}

/// The engine services an overlay screen asks for: `close` leaves to play, `choose` closes
/// and acts on an entry's id, `entries` is what it offers now, `refresh` reloads them.
pub trait Host {
    fn close(&mut self);
    fn choose(&mut self, id: &str);
    fn entries(&mut self) -> Vec<Entry>;
    fn refresh(&mut self);
    /// One value per row of a mod (cycles: the option index; toggles: 0/1), or `None` when the
    /// mod has no settings to show.
    fn values(&self, _id: &str) -> Option<Vec<usize>> {
        None
    }
    /// The labels of one row's cycles, or `None` for a toggle.
    fn options(&self, _id: &str, _row: usize) -> Option<Vec<String>> {
        None
    }
    fn set(&mut self, _id: &str, _row: usize, _index: usize) {}
    fn toggle(&mut self, _id: &str, _row: usize) {}
    fn reset(&mut self, _id: &str) {}
    /// True when the mod has its own HUD editor to open.
    fn edit_hud(&mut self, _id: &str) -> bool {
        false
    }
    /// Turn a mod on or off (the card switch), when the game can store it.
    fn set_enabled(&mut self, _id: &str, _on: bool) {}
    /// Whether a mod is on now, so the card shows the game's state and not a default.
    fn enabled(&self, _id: &str) -> bool {
        false
    }
    /// The account the screen belongs to, when the host knows it (the launcher account).
    fn account(&self) -> Option<String> {
        None
    }
    /// The signed-in account's wardrobe (catalogue, owned, worn), when the host loaded it.
    /// The in-game wardrobe uses it instead of its placeholder items.
    fn wardrobe(&self) -> Option<WardrobeSnapshot> {
        None
    }
    /// Wear `item` in `slot`, or take it off with `None`, on the account and in the screen.
    /// An action that must not close the screen; the host applies it and refreshes.
    fn wear(&mut self, _slot: &str, _item: Option<&str>) {}
    /// An action that must not close the screen (equip/unequip/redeem).
    fn notify(&mut self, _id: String) {}
}

/// What an overlay screen draws with, in GUI pixels. Colours are `0xAARRGGBB`.
/// `background` and `foreground` mark where the screen-render phases listeners draw.
pub trait Canvas {
    fn size(&self) -> (f32, f32);
    fn cursor(&self) -> (f32, f32);
    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32);
    fn text(&mut self, x: f32, y: f32, text: &str, argb: u32, shadow: bool);
    fn text_key(&mut self, x: f32, y: f32, key: &str, argb: u32, shadow: bool);
    fn text_width(&self, text: &str) -> f32;
    fn key_width(&self, key: &str) -> f32;
    fn key_text(&self, key: &str) -> String;
    fn background(&mut self);
    fn foreground(&mut self);
}

/// One overlay screen. Its state lives in the crate (statics, per `crate::seat`).
pub trait OverlayScreen: Sync {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    fn control_name(&self) -> &'static str {
        self.id()
    }
    fn trigger(&self) -> Option<&'static str> {
        None
    }
    fn enabled(&self) -> bool {
        true
    }
    fn opened(&self, _host: &mut dyn Host) {}
    fn closed(&self) {}
    fn key(&self, _key: Key, _host: &mut dyn Host) {}
    fn click(&self, _host: &mut dyn Host) {}
    fn trigger_released(&self, _host: &mut dyn Host) {}
    fn draw(&self, _canvas: &mut dyn Canvas, _host: &mut dyn Host) {}
}

static REGISTRY: OnceLock<Registry<dyn OverlayScreen>> = OnceLock::new();

fn registry() -> &'static Registry<dyn OverlayScreen> {
    REGISTRY.get_or_init(Registry::new)
}

/// Registers an overlay screen. Too late once the engine has sealed the registries.
pub fn register(screen: &'static dyn OverlayScreen) -> Result<(), TooLate> {
    registry().register(screen)
}

pub mod engine {
    use super::*;

    pub fn all() -> &'static [&'static dyn OverlayScreen] {
        registry().all()
    }

    pub fn find(id: &str) -> Option<&'static dyn OverlayScreen> {
        all().iter().copied().find(|screen| screen.id() == id)
    }

    pub fn find_by_trigger(mapping: &str) -> Option<&'static dyn OverlayScreen> {
        all()
            .iter()
            .copied()
            .find(|screen| screen.trigger() == Some(mapping))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        id: &'static str,
        trigger: Option<&'static str>,
    }

    impl OverlayScreen for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn title(&self) -> &'static str {
            self.id
        }
        fn trigger(&self) -> Option<&'static str> {
            self.trigger
        }
    }

    static ONE: Fake = Fake {
        id: "test_one",
        trigger: Some("key.test_one"),
    };
    static TWO: Fake = Fake {
        id: "test_two",
        trigger: None,
    };

    #[test]
    fn registers_finds_and_seals() {
        register(&ONE).unwrap();
        register(&TWO).unwrap();
        assert_eq!(engine::find("test_one").unwrap().id(), "test_one");
        assert_eq!(
            engine::find_by_trigger("key.test_one").unwrap().id(),
            "test_one"
        );
        assert!(engine::find("missing").is_none());
        assert!(engine::find_by_trigger("key.missing").is_none());
        // The finds above sealed this registry only; sealing every
        // registry here would refuse the other registries' tests.
        assert_eq!(register(&ONE), Err(TooLate));
    }
}
