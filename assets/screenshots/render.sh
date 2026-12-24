#!/bin/sh
# Render the README pictures from the made-up states in app/scenes.blood. No window opens.
set -eu
cd "$(dirname "$0")/../.."
./dev picture ready 1180x700 assets/screenshots/launcher.png
./dev picture blocked 1180x700 assets/screenshots/problems.png
./dev picture noengine 1180x960 assets/screenshots/mod-engine.png
./dev picture runtimes 1180x860 assets/screenshots/proton-versions.png
