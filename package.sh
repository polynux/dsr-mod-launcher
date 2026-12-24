#!/bin/sh
# Build the AppImage: target/appimage/Bonfire-<version>-x86_64.AppImage
# Needs mksquashfs (squashfs-tools), and the network the first time, for the AppImage runtime.
set -eu
cd "$(dirname "$0")"

# Wayland takes the window's app id from its title, so the desktop entry has the same name.
app_id=bonfire
version=$(sed -n 's/^ *version: "\(.*\)"/\1/p' app/package.blood | head -1)
out=target/appimage
dir=$out/AppDir
image=$out/Bonfire-$version-x86_64.AppImage
wgpu=/usr/local/lib/libwgpu_native.so
wgpu_sha256=be0d8270dd9d78e1039eeb413ee21be8a89776a752e56d6b0f57eefbbc2d749c

# The part of an AppImage that mounts it and starts it. Pinned, and checked on every build.
runtime=$out/runtime-x86_64-20251108
runtime_url=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

./dev build
mkdir -p "$out"
[ -f "$runtime" ] || curl -fL --proto '=https' -o "$runtime" "$runtime_url"
echo "$runtime_sha256  $runtime" | sha256sum -c --quiet
echo "$wgpu_sha256  $wgpu" | sha256sum -c --quiet

rm -rf "$dir"
install -Dm755 target/bonfire "$dir/usr/bin/bonfire"
install -Dm644 "$wgpu" "$dir/usr/lib/libwgpu_native.so"
share=$dir/usr/share/bonfire
for file in fonts/PublicSans-Regular.ttf fonts/PublicSans-Medium.ttf fonts/PublicSans-SemiBold.ttf mark-lit.png mark-unlit.png; do
    install -Dm644 "assets/$file" "$share/$file"
done

# Everything in the AppImage asks for its licence to travel with it.
licences=$dir/usr/share/licenses/bonfire
toolchain=$(sed -n 's/.*toolchain: "\(.*\)".*/\1/p' workspace.blood)
blood=$HOME/.blood/toolchains/v$toolchain
install -Dm644 LICENSE "$licences/LICENSE"
install -Dm644 assets/fonts/OFL-PublicSans.txt "$licences/OFL-PublicSans.txt"
install -m644 licences/wgpu-native-MIT.txt licences/wgpu-native-APACHE.txt "$licences/"
for file in LICENSE THIRD-PARTY-NOTICES.md UNICODE-LICENSE.txt; do install -m644 "$blood/$file" "$licences/blood-$file"; done
# The Wayland protocols compiled into `ui` have theirs near the top of each generated .c file.
for code in .blood/pkgs/*/linux/third_party/*.c .blood/pkgs/*/linux/protocols/*.c; do
    printf '===== %s =====\n' "$(basename "$code")"
    sed '/^#include/,$d' "$code"
    grep -qi 'permission' "$code" || { echo "The licence of $code is missing." >&2; exit 1; }
done > "$licences/wayland-protocols.txt"

install -Dm644 assets/icon-256.png "$dir/usr/share/icons/hicolor/256x256/apps/$app_id.png"
cp assets/icon-256.png "$dir/$app_id.png"
ln -s "$app_id.png" "$dir/.DirIcon"
# Bonfire takes these two variables out again for every program it starts (core/host.blood).
cat > "$dir/AppRun" <<'END'
#!/bin/sh
APPDIR=${APPDIR:-$(dirname "$(readlink -f "$0")")}
LD_LIBRARY_PATH=$APPDIR/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
export APPDIR LD_LIBRARY_PATH
exec "$APPDIR/usr/bin/bonfire" "$@"
END
chmod +x "$dir/AppRun"
cat > "$dir/$app_id.desktop" <<END
[Desktop Entry]
Type=Application
Name=Bonfire
Comment=Mod launcher for Dark Souls: Remastered
Exec=bonfire
Icon=$app_id
StartupWMClass=$app_id
Categories=Game;
END

squashfs=$out/app.squashfs
rm -f "$squashfs" "$image"
mksquashfs "$dir" "$squashfs" -root-owned -noappend -comp zstd -Xcompression-level 19 -quiet -no-progress
cat "$runtime" "$squashfs" > "$image"
chmod +x "$image"
rm -f "$squashfs"
ls -lh "$image" | awk '{print $NF, $5}'
