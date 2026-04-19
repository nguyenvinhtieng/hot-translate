use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{Context, Result};
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const MENU_ID_TOGGLE: &str = "toggle-enabled";
pub const MENU_ID_QUIT: &str = "quit";

/// Builds and shows the system tray icon. The returned `TrayIcon` must be
/// kept alive to keep the icon visible.
pub fn build_tray(enabled: Arc<AtomicBool>) -> Result<TrayIcon> {
    let menu = Menu::new();

    // Reflect the initial state so the checkmark is in sync with `enabled`.
    let initial_enabled = enabled.load(Ordering::Relaxed);
    let toggle = CheckMenuItem::with_id(
        MENU_ID_TOGGLE,
        "Enabled",
        true,
        initial_enabled,
        None,
    );
    let info_item = MenuItem::new(
        "Ctrl+Shift+T  Translate    \
         Ctrl+Shift+P  Polite    \
         Ctrl+Shift+G  Grammar",
        false,
        None,
    );
    let quit = MenuItem::with_id(MENU_ID_QUIT, "Quit", true, None);

    menu.append(&toggle).context("append toggle item")?;
    menu.append(&PredefinedMenuItem::separator()).context("append separator")?;
    menu.append(&info_item).context("append info item")?;
    menu.append(&PredefinedMenuItem::separator()).context("append separator")?;
    menu.append(&quit).context("append quit item")?;

    let icon = make_icon();

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("hot-translate — Ctrl+Shift+T / P / G")
        .with_icon(icon)
        .build()
        .context("failed to build tray icon")?;
    Ok(tray)
}

/// Tiny procedurally-generated 16×16 icon: an orange square with a small inner
/// gap, so it's recognizable in the system tray without shipping an asset file.
fn make_icon() -> Icon {
    const SIZE: u32 = 16;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let border = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            let inner_hole = x >= 6 && x <= 9 && y >= 6 && y <= 9;
            let pixel: [u8; 4] = if border {
                [0x20, 0x20, 0x20, 0xFF] // dark border
            } else if inner_hole {
                [0x00, 0x00, 0x00, 0x00] // transparent hole
            } else {
                [0xFF, 0x8C, 0x00, 0xFF] // orange body
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).expect("16x16 RGBA icon should always build")
}
