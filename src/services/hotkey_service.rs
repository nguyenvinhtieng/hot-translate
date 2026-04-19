use std::collections::HashMap;

use anyhow::{Context, Result};
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyManager,
};

use crate::services::transform_service::Mode;

/// The manager must be kept alive for as long as the hotkeys are registered —
/// dropping it unregisters everything.
pub struct HotkeyBindings {
    pub manager: GlobalHotKeyManager,
    pub id_to_mode: HashMap<u32, Mode>,
}

/// Registers the three default hotkeys:
///   Ctrl+Shift+T → translate
///   Ctrl+Shift+P → polite
///   Ctrl+Shift+G → grammar
pub fn register_default() -> Result<HotkeyBindings> {
    let manager = GlobalHotKeyManager::new().context("failed to create hotkey manager")?;

    let mods = Modifiers::CONTROL | Modifiers::SHIFT;
    let hk_translate = HotKey::new(Some(mods), Code::KeyT);
    let hk_polite = HotKey::new(Some(mods), Code::KeyP);
    let hk_grammar = HotKey::new(Some(mods), Code::KeyG);

    manager.register(hk_translate).context("register Ctrl+Shift+T")?;
    manager.register(hk_polite).context("register Ctrl+Shift+P")?;
    manager.register(hk_grammar).context("register Ctrl+Shift+G")?;

    let mut id_to_mode = HashMap::new();
    id_to_mode.insert(hk_translate.id(), Mode::Translate);
    id_to_mode.insert(hk_polite.id(), Mode::Polite);
    id_to_mode.insert(hk_grammar.id(), Mode::Grammar);

    Ok(HotkeyBindings {
        manager,
        id_to_mode,
    })
}
