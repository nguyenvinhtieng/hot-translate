# hot-translate

A small, production-shaped Rust desktop tool that transforms the text you have
selected in **any** app via a global hotkey. It mimics the "Raycast AI / Grammarly
hover" flow:

1. Select text anywhere.
2. Press a hotkey.
3. The selection is copied, transformed, and pasted back in-place.

Currently ships with a **fake transformation API** (no network, no AI) so the
plumbing can be verified end-to-end before wiring a real model.

Windows-first, but the stack (`tao` + `global-hotkey` + `tray-icon` + `enigo` +
`arboard`) is cross-platform; macOS and Linux should work with minor platform
caveats (see [Cross-platform notes](#cross-platform-notes)).

## Hotkeys

| Hotkey            | Mode       | Fake output            |
| ----------------- | ---------- | ---------------------- |
| `Ctrl+Shift+T`    | translate  | `[VI] <text>`          |
| `Ctrl+Shift+P`    | polite     | `Please, <text>`       |
| `Ctrl+Shift+G`    | grammar    | `<text> (fixed grammar)` |

All three are configurable in `hot-translate.config.json` — see
[Configuration](#configuration).

## File layout

```
hot-translate/
├── Cargo.toml
├── hot-translate.config.example.json   # copy to hot-translate.config.json to customize
├── README.md
└── src/
    ├── main.rs                  # entry point, event loop, hotkey → pipeline dispatch
    ├── config.rs                # JSON config (load / create-default)
    ├── pipeline.rs              # copy → read → transform → write → paste
    ├── tray.rs                  # system tray icon + menu
    └── services/
        ├── mod.rs
        ├── clipboard_service.rs # arboard wrapper
        ├── hotkey_service.rs    # global-hotkey registration
        └── transform_service.rs # the FAKE API (swap this for Ollama / Claude / etc.)
```

## Setup

### 1. Install Rust

```bash
# Windows / macOS / Linux
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# Windows: use the rustup-init.exe installer from https://rustup.rs instead
```

Verify:

```bash
rustc --version   # 1.75+ recommended
cargo --version
```

### 2. Build & run

No Tauri, no Node, no webview — it's a plain Cargo binary:

```bash
cd hot-translate
cargo run --release
```

First run creates `hot-translate.config.json` next to the executable with the
default prompts.

Logs go to stderr; bump verbosity with:

```bash
# macOS/Linux
RUST_LOG=debug cargo run --release

# Windows (PowerShell)
$env:RUST_LOG="debug"; cargo run --release

# Windows (cmd)
set RUST_LOG=debug && cargo run --release
```

### 3. Try it

1. Open any app (Notepad, browser, Slack, VS Code…).
2. Type and select some text: `hello world`.
3. Press `Ctrl+Shift+T`.
4. The selection is replaced with `[VI] hello world`.

If nothing happens, check the terminal — the pipeline logs each step and the
reason if it bails (e.g. empty clipboard).

## Configuration

`hot-translate.config.json` (auto-created on first run):

```json
{
  "prompts": {
    "translate": "[VI] {text}",
    "polite": "Please, {text}",
    "grammar": "{text} (fixed grammar)"
  },
  "pre_copy_delay_ms": 150,
  "post_copy_delay_ms": 120,
  "pre_paste_delay_ms": 80
}
```

- `{text}` is the placeholder for the selected text.
- The three `*_delay_ms` knobs tune the timing around `Ctrl+C` / `Ctrl+V`. Bump
  them if you see empty clipboards or missed pastes on a slow machine.
- Changes require a restart (config is read once on startup).

## Extending: replace the fake API with Ollama

The only file you need to touch is
[`src/services/transform_service.rs`](src/services/transform_service.rs). Here's
a drop-in replacement that calls a local [Ollama](https://ollama.com/) HTTP API
(`POST /api/generate`, non-streaming):

Add deps to `Cargo.toml`:

```toml
reqwest = { version = "0.12", features = ["json", "rustls-tls"], default-features = false }
serde_json = "1"
```

Replace the body of `transform`:

```rust
use anyhow::Result;
use serde_json::json;

pub async fn transform(mode: Mode, input: &str, config: &AppConfig) -> Result<String> {
    // Use the prompt template from config as the system/user instruction.
    let instruction = config.template_for(mode.key()).replace("{text}", input);

    let body = json!({
        "model": "llama3.2",
        "prompt": instruction,
        "stream": false
    });

    let resp: serde_json::Value = reqwest::Client::new()
        .post("http://127.0.0.1:11434/api/generate")
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    Ok(resp["response"].as_str().unwrap_or("").trim().to_string())
}
```

Then in `src/pipeline.rs`, await it: since `pipeline::run` is already called
from `tokio::runtime::Runtime::spawn_blocking`, either (a) switch to
`rt.spawn(async { ... })` and make `run` async, or (b) block inside `run` using
`tokio::runtime::Handle::current().block_on(transform(...))`.

For non-local models (Claude, OpenAI, …), the shape is identical — just change
the URL, auth header, request/response JSON, and model name.

### Customize prompts for a real model

Once wired to an LLM, the template becomes a real prompt. Example:

```json
{
  "prompts": {
    "translate": "Translate the following text to Vietnamese. Output ONLY the translation, no quotes or explanations:\n\n{text}",
    "polite":    "Rewrite the following to sound polite and professional. Keep the original language. Output ONLY the rew   rite:\n\n{text}",
    "grammar":   "Fix grammar and spelling in the following. Keep the original language and meaning. Output ONLY the corrected text:\n\n{text}"
  }
}
```

## Architecture notes

- **One event loop.** `tao::EventLoop` on the main thread handles both
  global-hotkey and tray-menu events. Both crates publish via their own global
  event receivers; we forward into a unified `AppEvent` enum via an
  `EventLoopProxy`.
- **Pipeline runs off the UI thread.** Each hotkey fire `spawn_blocking`s onto
  a small Tokio runtime. `enigo` and `arboard` are blocking C API wrappers, so
  running them on the main thread would freeze the tray's event processing.
- **Single-in-flight guard.** An `AtomicBool` drops overlapping triggers if the
  user mashes a hotkey while a pipeline is already running.
- **Infinite-loop safety.** The pipeline synthesizes `Ctrl+C` / `Ctrl+V`, which
  don't match any of our registered hotkeys (`Ctrl+Shift+{T,P,G}`), so there's
  no feedback path. The `busy` flag is belt-and-braces.
- **No selection fallback.** If the user's foreground app has nothing selected,
  `Ctrl+C` is a no-op and the clipboard still contains *whatever was last
  copied* — we use that as-is, per the spec. If the clipboard is empty the
  pipeline aborts cleanly.
- **Hidden console on Windows release.** `#![cfg_attr(...)]` in `main.rs` flips
  the subsystem so the release `.exe` doesn't spawn a console window. Debug
  builds still show one (for the logs).

## Cross-platform notes

- **Windows** — primary target, no extra setup.
- **macOS** — you'll be prompted to grant **Accessibility** permission (for
  `enigo`) and **Input Monitoring** (for `global-hotkey`) the first time. The
  tray icon lives in the menu bar.
- **Linux** — works on X11 out of the box. On Wayland, `global-hotkey` requires
  the GNOME/KDE global-shortcut portal; some compositors don't expose synthetic
  key events to `enigo`, so the `Ctrl+C` / `Ctrl+V` step may not land.

## Troubleshooting

| Symptom                                                 | Likely cause                                                                                                        |
| ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Hotkey does nothing                                     | Another app has grabbed `Ctrl+Shift+T` globally. Change the code in `hotkey_service.rs` or kill the conflicting app. |
| Pastes the *previous* clipboard content instead of the selection | `pre_copy_delay_ms` too low — modifier keys are still held when we synthesize `Ctrl+C`. Raise to 200–300.           |
| "clipboard is empty" in logs                            | Nothing was selected in the foreground app, and the clipboard was empty too.                                        |
| Paste fires but text isn't replaced                     | The foreground app disables `Ctrl+V` or uses a non-standard paste shortcut. Rare, but e.g. some terminals do this.  |

## License

MIT.
