#!/bin/sh
# Build the AppImage: target/appimage/Bonfire-<version>-x86_64.AppImage
# Needs mksquashfs (squashfs-tools), and the network the first time, for the AppImage runtime.
set -eu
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
install -Dm755 target/release/bonfire-native "$dir/usr/bin/bonfire-native"
install -Dm644 fonts/OFL-PublicSans.txt "$dir/usr/share/licenses/bonfire/OFL-PublicSans.txt"
install -Dm644 ../src-tauri/icons/128x128@2x.png \
    "$dir/usr/share/icons/hicolor/256x256/apps/$app_id.png"
cp ../src-tauri/icons/128x128@2x.png "$dir/$app_id.png"
ln -s "$app_id.png" "$dir/.DirIcon"
ln -s usr/bin/bonfire-native "$dir/AppRun"
cat > "$dir/$app_id.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Bonfire
Comment=Mod launcher for Dark Souls: Remastered
Exec=bonfire-native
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
