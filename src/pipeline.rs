use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use enigo::{
    Direction::{Click, Press, Release},
    Enigo, Key, Keyboard, Settings,
};
use log::{info, warn};

use crate::config::AppConfig;
use crate::services::{clipboard_service, transform_service};
use crate::services::transform_service::Mode;

/// End-to-end pipeline:
///   1. wait for user to release the hotkey modifiers
///   2. synthesize Ctrl+C so the active app copies its current selection
///   3. read the clipboard (fallback: previous clipboard content)
///   4. transform via the (fake) API
///   5. write the result to the clipboard
///   6. synthesize Ctrl+V to paste it back
///
/// Runs on a blocking worker thread (spawned from the tokio runtime in main).
pub fn run(mode: Mode, config: &AppConfig) -> Result<()> {
    info!("pipeline: mode={:?}", mode);

    let mut enigo = Enigo::new(&Settings::default()).context("enigo init failed")?;

    // (1) Let the user finish releasing Ctrl/Shift from the hotkey press. If we
    //     synthesize Ctrl+C while Shift is still held, we'd actually send
    //     Ctrl+Shift+C, which most apps don't bind to "copy".
    thread::sleep(Duration::from_millis(config.pre_copy_delay_ms));

    // (2) Ctrl+C
    send_ctrl_chord(&mut enigo, 'c').context("failed to send Ctrl+C")?;

    // (3) Give the foreground app time to populate the clipboard, then read.
    thread::sleep(Duration::from_millis(config.post_copy_delay_ms));

    let input = match clipboard_service::read_text()? {
        Some(s) if !s.is_empty() => s,
        _ => {
            warn!("clipboard is empty — nothing to transform; aborting pipeline");
            return Ok(());
        }
    };
    info!("input ({} chars): {}", input.chars().count(), preview(&input, 80));

    // (4) Transform.
    let output = transform_service::transform(mode, &input, config);
    info!("output ({} chars): {}", output.chars().count(), preview(&output, 80));

    // Short-circuit if the transform produced nothing or no change — avoids
    // paste-stomping with identical text.
    if output.is_empty() {
        warn!("transform produced empty output; skipping paste");
        return Ok(());
    }

    // (5) Write back to clipboard.
    clipboard_service::write_text(&output)?;
    thread::sleep(Duration::from_millis(config.pre_paste_delay_ms));

    // (6) Ctrl+V
    send_ctrl_chord(&mut enigo, 'v').context("failed to send Ctrl+V")?;

    info!("pipeline: done");
    Ok(())
}

/// Sends Ctrl + <letter> as a single chord, using explicit press/release so the
/// letter keystroke happens while Ctrl is held.
fn send_ctrl_chord(enigo: &mut Enigo, letter: char) -> Result<()> {
    enigo.key(Key::Control, Press).context("press ctrl")?;
    // Small gap so the OS sees Ctrl as held before the letter arrives.
    thread::sleep(Duration::from_millis(15));
    enigo.key(Key::Unicode(letter), Click).context("click letter")?;
    thread::sleep(Duration::from_millis(15));
    enigo.key(Key::Control, Release).context("release ctrl")?;
    Ok(())
}

fn preview(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.push('…');
    }
    // Compact newlines for a readable single-line log.
    out.replace('\n', "⏎")
}
