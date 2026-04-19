// Windows: hide the console window in release builds (keep it in debug for logs).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod pipeline;
mod tray;
mod services;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::Result;
use log::{error, info, warn};
use tao::event::Event;
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tokio::runtime::Runtime;

use global_hotkey::GlobalHotKeyEvent;
use tray_icon::menu::MenuEvent;

use crate::config::AppConfig;
use crate::services::hotkey_service::{self, HotkeyBindings};
use crate::services::transform_service::Mode;

/// Events that get fed into the tao event loop from background sources.
#[derive(Debug, Clone)]
enum AppEvent {
    HotKey(u32),
    Menu(String),
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info"),
    )
    .format_timestamp_millis()
    .init();

    info!("hot-translate starting…");

    let config = Arc::new(AppConfig::load_or_create_default());
    info!("config loaded from {}", AppConfig::config_path().display());

    // tao event loop carries both hotkey and tray-menu events as user events.
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Forward global-hotkey events into our tao event loop.
    {
        let proxy = proxy.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
            // We only care about Pressed — global-hotkey emits Pressed/Released pairs.
            if ev.state == global_hotkey::HotKeyState::Pressed {
                let _ = proxy.send_event(AppEvent::HotKey(ev.id));
            }
        }));
    }
    // Forward tray menu events similarly.
    {
        let proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
            let _ = proxy.send_event(AppEvent::Menu(ev.id.0.clone()));
        }));
    }

    // Register hotkeys. Kept alive by living in main's stack — event_loop.run() diverges.
    let HotkeyBindings { manager, id_to_mode } = hotkey_service::register_default()?;
    info!(
        "hotkeys registered: Ctrl+Shift+T (translate), Ctrl+Shift+P (polite), Ctrl+Shift+G (grammar)"
    );

    // Tray icon + menu. enabled/current_mode are shared with the event loop.
    let enabled = Arc::new(AtomicBool::new(true));
    let tray_handle = tray::build_tray(enabled.clone())?;

    // One tokio runtime for running pipelines on background worker threads.
    let rt = Runtime::new()?;

    // Single-in-flight guard — prevents overlapping pipelines if the user mashes hotkeys.
    let busy = Arc::new(AtomicBool::new(false));

    // Everything moved into the closure so it stays alive for the loop's lifetime.
    let id_to_mode: HashMap<u32, Mode> = id_to_mode;

    event_loop.run(move |event, _, control_flow| {
        // Keep these alive inside the closure.
        let _keep = (&manager, &tray_handle, &rt);

        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(AppEvent::HotKey(id)) => {
                if !enabled.load(Ordering::Relaxed) {
                    info!("hotkey received but app is disabled — ignoring");
                    return;
                }
                let Some(&mode) = id_to_mode.get(&id) else {
                    warn!("hotkey id {id} not mapped to a mode");
                    return;
                };
                if busy.swap(true, Ordering::AcqRel) {
                    warn!("pipeline already running — dropping this trigger");
                    return;
                }
                let cfg = config.clone();
                let busy = busy.clone();
                rt.spawn_blocking(move || {
                    let result = pipeline::run(mode, &cfg);
                    busy.store(false, Ordering::Release);
                    if let Err(e) = result {
                        error!("pipeline failed: {e:#}");
                    }
                });
            }
            Event::UserEvent(AppEvent::Menu(id)) => match id.as_str() {
                tray::MENU_ID_TOGGLE => {
                    let prev = enabled.fetch_xor(true, Ordering::AcqRel);
                    let now = !prev;
                    info!("toggled: enabled = {now}");
                }
                tray::MENU_ID_QUIT => {
                    info!("quit requested from tray");
                    *control_flow = ControlFlow::Exit;
                }
                other => {
                    warn!("unknown menu id: {other}");
                }
            },
            _ => {}
        }
    });
}
