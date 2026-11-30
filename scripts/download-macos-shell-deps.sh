#!/bin/bash
# Stages macOS runtime files for the native client crate.
# Run from the project root:
#   bash scripts/download-macos-shell-deps.sh

set -euo pipefail

# Headless macOS Apple Silicon build of stream-server mirrored at stremio-lightning-app/stream-server.
# Verifies against STREAM_SERVER_SHA256 when set, or against the release's SHA256SUMS.txt.
# Set STREAM_SERVER_BIN to use a local build during development.
STREAM_SERVER_VERSION="${STREAM_SERVER_VERSION:-v0.1.8-lightning.rc3}"
STREAM_SERVER_SHA256="${STREAM_SERVER_SHA256:-}"
STREAM_SERVER_ASSET="stream-server-macos-arm64-headless"
STREAM_SERVER_RELEASE_BASE="https://github.com/stremio-lightning-app/stream-server/releases/download/$STREAM_SERVER_VERSION"
STREAM_SERVER_URL="$STREAM_SERVER_RELEASE_BASE/$STREAM_SERVER_ASSET"
STREAM_SERVER_SUMS_URL="$STREAM_SERVER_RELEASE_BASE/SHA256SUMS.txt"

MACOS_DIR="crates/stremio-lightning"
TEMP_DIR=$(mktemp -d)

cleanup() {
    rm -rf "$TEMP_DIR"
}
trap cleanup EXIT

find_tool() {
    local override="$1"
    local name="$2"

    if [[ -n "$override" ]]; then
        if [[ -x "$override" ]]; then
            echo "$override"
            return 0
        fi
        echo "ERROR: configured $name override is not executable: $override" >&2
        return 1
    fi

    if command -v brew >/dev/null 2>&1; then
        local brew_ffmpeg
        brew_ffmpeg="$(brew --prefix ffmpeg 2>/dev/null || true)"
        if [[ -n "$brew_ffmpeg" && -x "$brew_ffmpeg/bin/$name" ]]; then
            echo "$brew_ffmpeg/bin/$name"
            return 0
        fi
    fi

    for candidate in "/opt/homebrew/bin/$name" "/usr/local/bin/$name"; do
        if [[ -x "$candidate" ]]; then
            echo "$candidate"
            return 0
        fi
    done

    if command -v "$name" >/dev/null 2>&1; then
        command -v "$name"
        return 0
    fi

    echo "ERROR: $name not found. Install it with: brew install ffmpeg" >&2
    return 1
}

mkdir -p "$MACOS_DIR/resources"

if [[ -n "${STREAM_SERVER_BIN:-}" ]]; then
    if [[ ! -f "$STREAM_SERVER_BIN" ]]; then
        echo "ERROR: STREAM_SERVER_BIN does not exist: $STREAM_SERVER_BIN" >&2
        exit 1
    fi
    echo "==> Using local stream-server from $STREAM_SERVER_BIN"
    rm -f "$MACOS_DIR/resources/stream-server"
    cp -L "$STREAM_SERVER_BIN" "$MACOS_DIR/resources/stream-server"
else
    if [[ "$(uname -m)" != "arm64" ]]; then
        echo "ERROR: prebuilt macOS stream-server is arm64-only; set STREAM_SERVER_BIN for $(uname -m)" >&2
        exit 1
    fi
    expected_sha="$STREAM_SERVER_SHA256"
    if [[ -z "$expected_sha" ]]; then
        echo "==> Fetching stream-server $STREAM_SERVER_VERSION SHA256SUMS.txt..."
        if ! curl -fsSL "$STREAM_SERVER_SUMS_URL" -o "$TEMP_DIR/SHA256SUMS.txt"; then
            echo "ERROR: Failed to download $STREAM_SERVER_SUMS_URL" >&2
            exit 1
        fi
        expected_sha=$(awk -v asset="$STREAM_SERVER_ASSET" '$2 == asset || $2 == ("*" asset) {print $1; exit}' "$TEMP_DIR/SHA256SUMS.txt")
        if [[ -z "$expected_sha" ]]; then
            echo "ERROR: $STREAM_SERVER_ASSET not found in $STREAM_SERVER_SUMS_URL" >&2
            exit 1
        fi
    fi
    echo "==> Downloading stream-server $STREAM_SERVER_VERSION (macOS arm64)..."
    if ! curl -fsSL "$STREAM_SERVER_URL" -o "$TEMP_DIR/stream-server"; then
        echo "ERROR: Failed to download stream-server from $STREAM_SERVER_URL" >&2
        exit 1
    fi
    actual_sha=$(shasum -a 256 "$TEMP_DIR/stream-server" | awk '{print $1}')
    if [[ "$actual_sha" != "$expected_sha" ]]; then
        echo "ERROR: stream-server checksum mismatch (expected $expected_sha, got $actual_sha)" >&2
        exit 1
    fi
    rm -f "$MACOS_DIR/resources/stream-server"
    cp "$TEMP_DIR/stream-server" "$MACOS_DIR/resources/stream-server"
fi

FFMPEG_SRC=$(find_tool "${FFMPEG_BIN:-}" "ffmpeg")
FFPROBE_SRC=$(find_tool "${FFPROBE_BIN:-}" "ffprobe")

echo "==> Staging ffmpeg and ffprobe from Homebrew..."
rm -f "$MACOS_DIR/resources/ffmpeg" "$MACOS_DIR/resources/ffprobe"
cp -L "$FFMPEG_SRC" "$MACOS_DIR/resources/ffmpeg"
cp -L "$FFPROBE_SRC" "$MACOS_DIR/resources/ffprobe"
chmod 755 \
    "$MACOS_DIR/resources/stream-server" \
    "$MACOS_DIR/resources/ffmpeg" \
    "$MACOS_DIR/resources/ffprobe"

echo "==> macOS shell dependencies ready:"
echo "    $MACOS_DIR/resources/stream-server"
echo "    $MACOS_DIR/resources/ffmpeg"
echo "    $MACOS_DIR/resources/ffprobe"
