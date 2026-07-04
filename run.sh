#!/usr/bin/env bash
# Launch Castle Adventure in your preferred graphical terminal.
#
# Terminal choice: $CASTLE_TERM or $TERMINAL if set, else the first of konsole,
# alacritty, wezterm, kitty, foot, ghostty, gnome-terminal, xterm that's found.
# If none, runs in the current terminal.
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")"
BIN="target/release/castle_adventure"

# Build if needed. cpal/alsa link needs the nix dev shell (alsa-lib + pkg-config).
if [[ ! -x "$BIN" || "src/main.rs" -nt "$BIN" ]]; then
    echo "Building castle_adventure (release)..."
    if command -v nix >/dev/null 2>&1 && [[ -f flake.nix ]]; then
        nix develop --command cargo build --release
    else
        cargo build --release
    fi
fi

RUN="$PWD/$BIN"

# Graphical DOS view (its own SDL window; no terminal wrapper).
if [[ "${1:-}" == "--dos" || "${CASTLE_DOS:-}" == 1 ]]; then
    exec "$RUN" --dos
fi
# Keep the window open after the game exits so you can read the final screen.
WRAP="'$RUN'; printf '\n[game over — press any key to close] '; read -rsn1"

pick_term() {
    for t in "${CASTLE_TERM:-}" "${TERMINAL:-}" \
             konsole alacritty wezterm kitty foot ghostty gnome-terminal xterm; do
        [[ -n "$t" ]] && command -v "$t" >/dev/null 2>&1 && { echo "$t"; return 0; }
    done
    return 1
}

if ! TERM_BIN="$(pick_term)"; then
    echo "No graphical terminal found — running here."
    exec "$RUN"
fi

# Silence the terminal emulator's own Qt-multimedia PipeWire probe warnings
# (konsole prints "Couldn't load pipewire-0.3" — unrelated to the game's audio,
# which goes through ALSA/rodio).
export QT_LOGGING_RULES="qt.multimedia.*=false"

echo "Launching in $(basename "$TERM_BIN")..."
# The original game ran in DOS 40x25 text mode; open the window at that size
# (the game also emits a resize escape as a fallback).
case "$(basename "$TERM_BIN")" in
    konsole)  exec "$TERM_BIN" -p TerminalColumns=40 -p TerminalRows=25 -e bash -c "$WRAP" ;;
    xterm)    exec "$TERM_BIN" -geometry 40x25 -e bash -c "$WRAP" ;;
    alacritty) exec "$TERM_BIN" -o window.dimensions.columns=40 -o window.dimensions.lines=25 \
                    -e bash -c "$WRAP" ;;
    gnome-terminal) exec "$TERM_BIN" --geometry=40x25 -- bash -c "$WRAP" ;;
    wezterm)  exec "$TERM_BIN" start -- bash -c "$WRAP" ;;
    kitty)    exec "$TERM_BIN" -o initial_window_width=40c -o initial_window_height=25c bash -c "$WRAP" ;;
    foot)     exec "$TERM_BIN" -w 40x25 bash -c "$WRAP" ;;
    *)        exec "$TERM_BIN" -e bash -c "$WRAP" ;;
esac
