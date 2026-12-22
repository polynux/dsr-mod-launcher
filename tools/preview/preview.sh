#!/bin/sh
# Open the UI in your browser with a fake backend. No Rust build needed.
# Usage: tools/preview/preview.sh [ready|warn|noengine|unmodded|blocked|running|exited|many|empty]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=${XDG_RUNTIME_DIR:-/tmp}/bonfire-preview
state=${1:-ready}

rm -rf "$out"
cp -r "$root/ui" "$out"
cp "$here/mock.js" "$out/mock.js"
sed -i 's#<script src="app.js" defer></script>#<script src="mock.js"></script>\n  <script src="app.js" defer></script>#' "$out/index.html"

url="file://$out/index.html?s=$state"
echo "$url"
xdg-open "$url" >/dev/null 2>&1 || true
