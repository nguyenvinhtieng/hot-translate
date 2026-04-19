use anyhow::{Context, Result};
use arboard::Clipboard;

/// Reads the current clipboard as UTF-8 text.
///
/// Returns `Ok(None)` when the clipboard holds no text (e.g. image only) — the
/// caller should treat that as "nothing to transform" rather than an error.
pub fn read_text() -> Result<Option<String>> {
    let mut cb = Clipboard::new().context("failed to open clipboard")?;
    match cb.get_text() {
        Ok(s) => Ok(Some(s)),
        // arboard returns a specific error when there's no text on the clipboard.
        // We don't pattern-match the variant (it changes between versions); treating
        // any read error here as "no text available" is safe because the caller
        // just aborts the pipeline in that case.
        Err(e) => {
            log::debug!("clipboard read returned no text: {e}");
            Ok(None)
        }
    }
}

/// Writes UTF-8 text to the clipboard.
pub fn write_text(s: &str) -> Result<()> {
    let mut cb = Clipboard::new().context("failed to open clipboard")?;
    cb.set_text(s.to_owned()).context("failed to set clipboard text")?;
    Ok(())
}
