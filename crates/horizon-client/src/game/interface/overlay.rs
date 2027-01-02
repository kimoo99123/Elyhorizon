//! Registered overlay screens (`horizon_hooks::screens`): drawn over the
//! world, not pausing. The engine opens, closes and draws whichever screen
//! is registered under the current `Screen::Overlay` id and forwards its
//! trigger key, digits, Escape, clicks and trigger release to it; what the
//! screen offers and does is the registering crate's.

use super::*;

use super::king_menus::KingAction;
use super::king_menus::{king_options, king_values};
use horizon_king_menus::MENU_ID;
use horizon_client::hud::{HudAtlas, HudBatch};
use horizon_hooks::screens::{Canvas, Entry, Host, Key, OverlayScreen, WardrobeSnapshot};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

impl Game<'_> {
    pub(in crate::game) fn overlay_screen(&self) -> Option<&'static dyn OverlayScreen> {
        match self.screen {
            Screen::Overlay(id) => horizon_hooks::screens::engine::find(id),
            _ => None,
        }
    }

    pub(in crate::game) fn open_overlay_screen(&mut self, screen: &'static dyn OverlayScreen) {
        self.set_screen(Screen::Overlay(screen.id()));
        if self.screen != Screen::Overlay(screen.id()) {
            // A mod's `screen_opening` answered.
            return;
        }
        self.native_input.mappings.release_all();
        self.keys.clear();
        self.left = false;
        self.right = false;
        self.mining = None;
        self.capture(false);
        // Last, so a close or choose asked from `opened` stands.
        screen.opened(self);
        if screen.id() == MENU_ID {
            super::king_menus::open_v3();
        }
    }

    pub(in crate::game) fn close_overlay(&mut self) {
        let overlay = self.overlay_screen();
        self.set_screen(Screen::Playing);
        if matches!(self.screen, Screen::Overlay(_)) {
            // A mod's `screen_opening` kept the overlay.
            return;
        }
        if let Some(overlay) = overlay {
            overlay.closed();
        }
        if self.screen == Screen::Playing {
            self.capture(true);
        }
    }

    /// The screen was already replaced (a server-driven close): deliver
    /// `closed` to the dismissed screen itself, not the current one.
    pub(in crate::game) fn overlay_dismissed(&mut self, id: &'static str) {
        if let Some(screen) = horizon_hooks::screens::engine::find(id) {
            screen.closed();
        }
        self.audio.resume();
        self.capture(true);
    }

    fn trigger_key(screen: &'static dyn OverlayScreen) -> Option<KeyCode> {
        screen.trigger().and_then(|m| {
            horizon_client::keybinds::key_code(horizon_client::keybinds::KeyBinds::default_of(m))
        })
    }

    pub(in crate::game) fn overlay_key(&mut self, key: KeyCode) -> bool {
        if self.screen == Screen::Playing {
            for screen in horizon_hooks::screens::engine::all().iter().copied() {
                if screen.enabled() && Self::trigger_key(screen) == Some(key) {
                    self.open_overlay_screen(screen);
                    return true;
                }
            }
            return false;
        }
        let Some(screen) = self.overlay_screen() else {
            return false;
        };
        if Self::trigger_key(screen) == Some(key) {
            screen.key(Key::Trigger, self);
            return true;
        }
        let slot = match key {
            KeyCode::Digit1
            | KeyCode::Digit2
            | KeyCode::Digit3
            | KeyCode::Digit4
            | KeyCode::Digit5
            | KeyCode::Digit6
            | KeyCode::Digit7
            | KeyCode::Digit8 => (key as u32).wrapping_sub(KeyCode::Digit1 as u32) as usize,
            _ => return false,
        };
        screen.key(Key::Digit(slot as u8), self);
        true
    }

    pub(in crate::game) fn overlay_escape(&mut self) {
        if let Some(screen) = self.overlay_screen() {
            if screen.id() == MENU_ID {
                super::king_menus::key_v3(Key::Escape, self);
            } else {
                screen.key(Key::Escape, self);
            }
        }
    }

    pub(in crate::game) fn overlay_event(&mut self, event: &WindowEvent) -> bool {
        let Some(screen) = self.overlay_screen() else {
            return false;
        };
        match event {
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && screen.id() == MENU_ID =>
            {
                if matches!(event.physical_key, PhysicalKey::Code(KeyCode::Backspace)) {
                    super::king_menus::type_v3('\u{8}');
                    return true;
                }
                if let Some(text) = event.text.as_deref() {
                    for character in text.chars() {
                        super::king_menus::type_v3(character);
                    }
                    return !text.is_empty();
                }
                false
            }
            WindowEvent::MouseWheel { delta, .. } if screen.id() == MENU_ID => {
                let down = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y < 0.0,
                    MouseScrollDelta::PixelDelta(position) => position.y < 0.0,
                };
                super::king_menus::scroll_v3(down);
                true
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released => {
                if let PhysicalKey::Code(k) = event.physical_key
                    && self.settings.keys.translate(k) == Self::trigger_key(screen).map(Ok)
                {
                    if screen.id() == MENU_ID {
                        super::king_menus::key_v3(Key::Trigger, self);
                    } else {
                        screen.trigger_released(self);
                    }
                    return true;
                }
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if screen.id() == MENU_ID {
                    let mut host = DrawHost {
                        game: self,
                        entries: Vec::new(),
                        pending: None,
                        queued: Vec::new(),
                        refresh_requested: false,
                    };
                    super::king_menus::click_v3(self.cursor.input(), &mut host);
                    let queued = std::mem::take(&mut host.queued);
                    let pending = std::mem::take(&mut host.pending);
                    drop(host);
                    for action in queued {
                        self.king_apply_action(action);
                    }
                    match pending {
                        Some(None) => horizon_hooks::screens::Host::close(self),
                        Some(Some(id)) => {
                            let _ = horizon_hooks::screens::Host::choose(self, &id);
                        }
                        None => {}
                    }
                } else {
                    screen.click(self);
                }
                true
            }
            _ => false,
        }
    }

    pub(in crate::game) fn overlay_control_name(&self) -> Option<&'static str> {
        self.overlay_screen().map(|s| s.control_name())
    }

    pub(in crate::game) fn draw_overlay(&mut self, batch: &mut HudBatch) {
        let Some(screen) = self.overlay_screen() else {
            return;
        };
        horizon_client::widgets::begin_screen(|| {
            horizon_client::widgets::ScreenInfo::new(screen.id(), screen.title())
        });
        let entries = horizon_hooks::screens::Host::entries(self);
        let cursor = self.cursor.input();
        let mut host = DrawHost {
            game: self,
            entries,
            pending: None,
            queued: Vec::new(),
            refresh_requested: false,
        };
        {
            if screen.id() == MENU_ID {
                let mut draw = super::host::draw::GameDrawContext::new(self, batch);
                super::king_menus::draw_v3(&mut draw, cursor, &mut host);
            } else {
                let mut canvas = OverlayCanvas {
                    game: self,
                    batch,
                    atlas: &self.gui.atlas,
                    cursor,
                };
                screen.draw(&mut canvas, &mut host);
            }
        }
        let queued = std::mem::take(&mut host.queued);
        let pending = std::mem::take(&mut host.pending);
        let refresh = host.refresh_requested;
        drop(host);
        if refresh && pending.is_none() {
            horizon_hooks::screens::Host::refresh(self);
        }
        for action in queued {
            self.king_apply_action(action);
        }
        match pending {
            Some(None) => horizon_hooks::screens::Host::close(self),
            Some(Some(id)) => horizon_hooks::screens::Host::choose(self, &id),
            None => {}
        }
    }
}

struct DrawHost<'a, 'g> {
    game: &'a Game<'g>,
    entries: Vec<Entry>,
    pending: Option<Option<String>>,
    queued: Vec<KingAction>,
    refresh_requested: bool,
}

impl Host for DrawHost<'_, '_> {
    fn entries(&mut self) -> Vec<Entry> {
        self.entries.clone()
    }

    fn close(&mut self) {
        self.pending = Some(None);
    }

    fn choose(&mut self, id: &str) {
        self.pending = Some(Some(id.to_string()));
    }

    fn refresh(&mut self) {
        self.refresh_requested = true;
    }

    fn values(&self, id: &str) -> Option<Vec<usize>> {
        king_values(&self.game.settings.extras.pvp, id)
    }

    fn options(&self, id: &str, row: usize) -> Option<Vec<String>> {
        king_options(id, row)
    }

    fn set(&mut self, id: &str, row: usize, index: usize) {
        self.queued.push(KingAction::Set {
            id: id.into(),
            row,
            idx: index,
        });
    }

    fn toggle(&mut self, id: &str, row: usize) {
        self.queued.push(KingAction::Toggle { id: id.into(), row });
    }

    fn reset(&mut self, id: &str) {
        self.queued.push(KingAction::Reset { id: id.into() });
    }

    fn edit_hud(&mut self, id: &str) -> bool {
        super::king_menus::king_edit_hud(id)
    }

    fn set_enabled(&mut self, id: &str, on: bool) {
        self.queued.push(KingAction::Enable { id: id.into(), on });
    }

    fn enabled(&self, id: &str) -> bool {
        self.game.king_on(id)
    }

    fn account(&self) -> Option<String> {
        Some(self.game.options.player_name())
    }

    fn wardrobe(&self) -> Option<WardrobeSnapshot> {
        super::cosmetics::wardrobe_snapshot()
    }

    fn wear(&mut self, slot: &str, item: Option<&str>) {
        super::cosmetics::wear(slot, item);
    }

    fn notify(&mut self, id: String) {
        self.queued.push(KingAction::Notify(id));
    }
}

struct OverlayCanvas<'g, 'a> {
    game: &'a Game<'g>,
    batch: &'a mut HudBatch,
    atlas: &'a HudAtlas,
    cursor: (f32, f32),
}

impl Canvas for OverlayCanvas<'_, '_> {
    fn size(&self) -> (f32, f32) {
        (self.batch.width, self.batch.height)
    }

    fn cursor(&self) -> (f32, f32) {
        self.cursor
    }

    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32) {
        self.batch.fill_quad(self.atlas, points, argb);
    }

    fn text(&mut self, x: f32, y: f32, text: &str, argb: u32, shadow: bool) {
        self.batch.text(self.atlas, text, x, y, argb, shadow);
    }

    fn text_key(&mut self, x: f32, y: f32, key: &str, argb: u32, shadow: bool) {
        self.batch.text_styled(
            self.atlas,
            &horizon_client::text::Text::translate(key, &[]),
            x,
            y,
            argb,
            shadow,
        );
    }

    fn text_width(&self, text: &str) -> f32 {
        HudBatch::text_width(self.atlas, text)
    }

    fn key_text(&self, key: &str) -> String {
        horizon_client::text::Text::translate(key, &[]).plain()
    }

    fn key_width(&self, key: &str) -> f32 {
        HudBatch::text_width(self.atlas, &self.key_text(key))
    }

    fn background(&mut self) {
        self.game.draw_screen_phase(
            self.batch,
            horizon_client::screen_draw::RenderPhase::Background,
        );
    }

    fn foreground(&mut self) {
        self.game.draw_screen_phase(
            self.batch,
            horizon_client::screen_draw::RenderPhase::Foreground,
        );
    }
}
