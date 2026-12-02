#!/bin/sh
# Builds dist/1search.app and dist/1search.dmg, versioned from app/Cargo.toml.
# With SIGN_KEYCHAIN set to a keychain holding a Developer ID Application certificate, both are
# signed for notarization; without it they are signed ad hoc, which only this Mac trusts.
set -eu
cd "$(dirname "$0")/.."
sign() {
  if [ -n "${SIGN_KEYCHAIN:-}" ]; then
    codesign --force --timestamp --keychain "$SIGN_KEYCHAIN" --sign "Developer ID Application" "$@"
  else
    codesign --force --sign - "$@"
  fi
}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' app/Cargo.toml | head -n 1)
cargo build --release --manifest-path app/Cargo.toml
app=dist/1search.app
rm -rf "$app" dist/1search.dmg
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "${CARGO_TARGET_DIR:-app/target}/release/1search" "$app/Contents/MacOS/"
if [ -d app/extensions ]; then
  cp -R app/extensions "$app/Contents/Resources/extensions"
fi
iconset=$(mktemp -d)/icon.iconset
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z $size $size app/assets/icon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) app/assets/icon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>dev.1search.app</string>
  <key>CFBundleName</key><string>1search</string>
  <key>CFBundleExecutable</key><string>1search</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSUIElement</key><true/>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>dev.1search.app</string>
      <key>CFBundleURLSchemes</key><array><string>onesearch</string></array>
    </dict>
  </array>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>1search runs AppleScript for system commands.</string>
</dict>
</plist>
PLIST
# The hardened runtime notarization requires blocks Apple Events unless the app is entitled to them.
sign --options runtime --entitlements app/assets/entitlements.plist "$app"
hdiutil create -volname 1search -srcfolder "$app" -ov -format UDZO dist/1search.dmg >/dev/null
sign dist/1search.dmg
du -sh "$app" dist/1search.dmg
