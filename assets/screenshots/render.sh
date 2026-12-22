#!/bin/sh
# Render the README pictures from the made-up states in src/scenes.rs.
# No window opens, and the empty home folder keeps this machine's settings out.
set -eu
cd "$(dirname "$0")/../.."
cargo build --locked
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
render() {
    env -i PATH=/usr/bin HOME="$home" XDG_RUNTIME_DIR="$home" \
        target/debug/bonfire --snap "assets/screenshots/$1.png" --scene "$2" \
        --size "$3" --scale 2 --at 1 >/dev/null 2>&1
    echo "assets/screenshots/$1.png"
}
render launcher ready 1180x700
render problems blocked 1180x700
render proton-versions runtimes 1180x860
render display-settings display 1180x860
