#!/bin/sh
# Universal desktop build. Run on macOS with both Rust targets installed.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release -p coleccion --target aarch64-apple-darwin --target x86_64-apple-darwin
out=dist/desktop/mac-universal
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
bundle="$out/Brevi Museum.app"
app="$bundle/Contents"
mkdir -p "$app/MacOS" "$app/Resources" "$tmp/Museum.iconset"
lipo -create target/aarch64-apple-darwin/release/coleccion target/x86_64-apple-darwin/release/coleccion -output "$app/MacOS/Brevi Museum"
sips -c 1117 1117 games/coleccion/itch/portada.png --out "$tmp/cover.png" >/dev/null
for n in 16 32 128 256 512; do
    sips -z "$n" "$n" "$tmp/cover.png" --out "$tmp/Museum.iconset/icon_${n}x${n}.png" >/dev/null
    sips -z "$((2*n))" "$((2*n))" "$tmp/cover.png" --out "$tmp/Museum.iconset/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$tmp/Museum.iconset" -o "$app/Resources/Museum.icns"
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>io.itch.elvisbrevi.brevi-museum</string>
    <key>CFBundleName</key><string>Brevi Museum</string>
    <key>CFBundleDisplayName</key><string>Brevi Museum</string>
    <key>CFBundleExecutable</key><string>Brevi Museum</string>
    <key>CFBundleIconFile</key><string>Museum</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Info.plist"
codesign --force --sign - --timestamp=none "$bundle"
codesign --verify --deep --strict --all-architectures "$bundle"
cp games/coleccion/itch/README.txt "$out/"
