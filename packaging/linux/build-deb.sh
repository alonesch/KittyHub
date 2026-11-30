#!/bin/sh
set -eu

cd "$(dirname "$0")/../.."
cargo_bin=${CARGO:-cargo}
version=$("$cargo_bin" metadata --locked --no-deps --format-version 1 |
    python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "kittyhub"))')
architecture=$(dpkg --print-architecture)
target_dir=$(realpath -m "${CARGO_TARGET_DIR:-target}")
binary="$target_dir/release/kittyhub"

"$cargo_bin" build --locked --release --bin kittyhub --jobs "${CARGO_BUILD_JOBS:-1}"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
root="$stage/kittyhub"
install -d "$root/DEBIAN"
install -Dm755 "$binary" "$root/usr/bin/kittyhub"
strip --strip-unneeded "$root/usr/bin/kittyhub"
install -Dm644 packaging/linux/kittyhub.desktop "$root/usr/share/applications/kittyhub.desktop"
install -Dm644 packaging/linux/kittyhub.svg "$root/usr/share/icons/hicolor/scalable/apps/kittyhub.svg"
install -Dm644 packaging/linux/70-kittyhub-v6.rules "$root/usr/lib/udev/rules.d/70-kittyhub-v6.rules"
install -Dm644 ui/assets/instrumentsans-OFL.txt "$root/usr/share/doc/kittyhub/instrumentsans-OFL.txt"
install -Dm644 ui/assets/marcellus-OFL.txt "$root/usr/share/doc/kittyhub/marcellus-OFL.txt"

glibc_min=$(objdump -T "$root/usr/bin/kittyhub" |
    sed -nE 's/.*\(GLIBC_([0-9]+(\.[0-9]+)+)\).*/\1/p' | sort -V | tail -1)
test -n "$glibc_min"
installed_size=$(du -sk "$root/usr" | cut -f1)
cat > "$root/DEBIAN/control" <<CONTROL
Package: kittyhub
Version: $version
Section: utils
Priority: optional
Architecture: $architecture
Maintainer: KittyHub
Installed-Size: $installed_size
Depends: libc6 (>= $glibc_min), libgcc-s1, libfontconfig1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-6, libx11-xcb1, libxcb1, libudev1, udev
Description: KittyHub peripheral configuration
 Experimental Mineral Green desktop app for supported peripherals.
CONTROL

cat > "$root/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if [ "$1" = configure ] && [ -d /run/udev ] && command -v udevadm >/dev/null; then
    udevadm control --reload-rules || true
    for device in 1d57:fa60 3554:fa09 046d:c53f; do
        udevadm trigger --action=change --subsystem-match=hidraw \
            --property-match="ID_VENDOR_ID=${device%:*}" \
            --property-match="ID_MODEL_ID=${device#*:}" || true
    done
fi
POSTINST
chmod 755 "$root/DEBIAN/postinst"
dpkg-deb --root-owner-group --build "$root" "$target_dir/kittyhub_${version}_${architecture}.deb"
