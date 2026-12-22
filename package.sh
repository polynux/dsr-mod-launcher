#!/bin/sh
# Build the AppImage: target/appimage/Bonfire-<version>-x86_64.AppImage
# Needs jq and mksquashfs (squashfs-tools), and the network the first time, for the AppImage runtime.
set -eu
seen=
cd "$(dirname "$0")"

app_id=dev.polynux.bonfire
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=target/appimage
dir=$out/AppDir
image=$out/Bonfire-$version-x86_64.AppImage

# The part of an AppImage that mounts it and starts it. Pinned, and checked on every build.
runtime=$out/runtime-x86_64-20251108
runtime_url=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

cargo build --release --locked
mkdir -p "$out"
[ -f "$runtime" ] || curl -fL --proto '=https' -o "$runtime" "$runtime_url"
echo "$runtime_sha256  $runtime" | sha256sum -c --quiet

rm -rf "$dir"
install -Dm755 target/release/bonfire "$dir/usr/bin/bonfire"
install -Dm644 assets/fonts/OFL-PublicSans.txt "$dir/usr/share/licenses/bonfire/OFL-PublicSans.txt"
# Everything compiled into the binary asks for its licence to travel with it.
cargo metadata --format-version 1 --locked --filter-platform x86_64-unknown-linux-gnu |
    jq -r '.packages[] | select(.source) | "\(.name) \(.version)\t\(.manifest_path)"' |
    while IFS="$(printf '\t')" read -r name manifest; do
        folder=${manifest%/Cargo.toml}
        # Rune's crates keep theirs at the top of its repository.
        case $folder in */git/checkouts/*/crates/*) name=Rune folder=${folder%/crates/*} ;; esac
        for file in "$folder"/LICEN[CS]E* "$folder"/COPYING* "$folder"/NOTICE* "$folder"/THIRD_PARTY*; do
            [ -f "$file" ] || continue
            case " $seen " in *" $file "*) continue ;; esac
            seen="$seen $file"
            printf '\n===== %s: %s =====\n\n' "$name" "${file##*/}"
            cat "$file"
        done
    done > "$out/THIRD-PARTY-LICENSES.txt"
grep -q '^===== Rune: LICENSE' "$out/THIRD-PARTY-LICENSES.txt"
install -Dm644 "$out/THIRD-PARTY-LICENSES.txt" \
    "$dir/usr/share/licenses/bonfire/THIRD-PARTY-LICENSES.txt"
install -Dm644 assets/icon-256.png \
    "$dir/usr/share/icons/hicolor/256x256/apps/$app_id.png"
cp assets/icon-256.png "$dir/$app_id.png"
ln -s "$app_id.png" "$dir/.DirIcon"
ln -s usr/bin/bonfire "$dir/AppRun"
cat > "$dir/$app_id.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Bonfire
Comment=Mod launcher for Dark Souls: Remastered
Exec=bonfire
Icon=$app_id
StartupWMClass=$app_id
Categories=Game;
EOF

squashfs=$out/app.squashfs
rm -f "$squashfs" "$image"
mksquashfs "$dir" "$squashfs" -root-owned -noappend -comp zstd -Xcompression-level 19 -quiet -no-progress
cat "$runtime" "$squashfs" > "$image"
chmod +x "$image"
rm -f "$squashfs"
ls -lh "$image" | awk '{print $NF, $5}'
