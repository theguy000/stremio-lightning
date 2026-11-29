# macOS Development

This guide covers macOS-specific local development. See the
[packaging guide](../packaging.md#macos) for `.app` bundle and `.dmg` requirements.

## Prerequisites

Install the common prerequisites from the
[developer guide](../developer-guide.md#prerequisites), plus `mpv` and `ffmpeg`
via Homebrew:

```bash
brew install mpv ffmpeg
```

Native development and packaging must run on macOS with the Apple command-line
tools (`otool`, `install_name_tool`, `codesign`, `sips`, `iconutil`, `hdiutil`)
available.

## Setup

Download the headless macOS `stream-server` binary and stage `ffmpeg` and
`ffprobe`:

```bash
cargo xtask setup-macos
```

This populates:

```text
crates/stremio-lightning/resources/stream-server
crates/stremio-lightning/resources/ffmpeg
crates/stremio-lightning/resources/ffprobe
```

On Intel Macs, or when testing a local `stream-server` build, pass
`STREAM_SERVER_BIN=/path/to/stream-server cargo xtask setup-macos`.

`cargo xtask package-macos` also resolves `libmpv` and its transitive dylibs
from:

- `MPV_DIR`
- `STREMIO_LIGHTNING_MPV_DIR`
- `crates/stremio-lightning/mpv-dev`
- Homebrew prefixes (`/opt/homebrew`, `/usr/local`)

## Run Locally

```bash
cargo run -p stremio-lightning
```

This runs the native client from Cargo's target directory without producing an
app bundle.
