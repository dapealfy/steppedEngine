#!/bin/sh
# Builds "target/Terrain Studio.app", so the app has its own name in the Dock
# and can be opened from Finder.
set -eu
cd "$(dirname "$0")/.."
cargo build --release
app="target/Terrain Studio.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
# macOS takes the name in the menu bar from the executable.
cp target/release/terrain-studio "$app/Contents/MacOS/Terrain Studio"
# Connects MCP clients with the running app.
cp target/release/terrain-mcp "$app/Contents/MacOS/"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Terrain Studio</string>
    <key>CFBundleIdentifier</key><string>local.terrain-studio</string>
    <key>CFBundleExecutable</key><string>Terrain Studio</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>GCSupportsControllerUserInteraction</key><true/>
    <key>GCSupportedGameControllers</key>
    <array><dict><key>ProfileName</key><string>ExtendedGamepad</string></dict></array>
</dict>
</plist>
PLIST
codesign --force --sign - "$app/Contents/MacOS/terrain-mcp"
codesign --force --sign - "$app"
echo "$app"
