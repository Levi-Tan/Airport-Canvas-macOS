#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release
swift build -c release
APP="dist/Airport Canvas.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp .build/release/AirportCanvas "$APP/Contents/MacOS/AirportCanvas"
cp macOS/Info.plist "$APP/Contents/Info.plist"
cp Examples/ZSQD.ACP LICENSE NOTICE THIRD_PARTY_NOTICES.txt "$APP/Contents/Resources/"
cp -R macOS/Resources/*.lproj "$APP/Contents/Resources/"
if [ -f macOS/AppIcon.icns ]; then cp macOS/AppIcon.icns "$APP/Contents/Resources/"; fi
codesign --force --deep --sign - "$APP"
ditto -c -k --sequesterRsrc --keepParent "$APP" "dist/AirportCanvas-macOS-$(uname -m).zip"
echo "Built: $APP"
