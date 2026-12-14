#!/usr/bin/env bash
# 生成 macOS「仅查看」模板：scripts/make-mac-template.sh <查看器程序> <输出 .app> <图标 .icns> <版本>
# 模板里放一个空的 payload.seal 占位，用 ad-hoc 签名整个应用。制作时由 seal-macapp
# 换入真实数据并改写签名中的两个哈希，见 docs/v1/DECISIONS.md D13。
set -euo pipefail
BIN="$1"; OUT="$2"; ICNS="$3"; VER="${4:-0.1.0}"
rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"
cp "$BIN" "$OUT/Contents/MacOS/sealbox"
chmod 755 "$OUT/Contents/MacOS/sealbox"
cp "$ICNS" "$OUT/Contents/Resources/AppIcon.icns"
: > "$OUT/Contents/Resources/payload.seal"
cat > "$OUT/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>zh_CN</string>
	<key>CFBundleExecutable</key>
	<string>sealbox</string>
	<key>CFBundleIdentifier</key>
	<string>com.mjgroup.yuntu.sealbox.viewer</string>
	<key>CFBundleName</key>
	<string>__SEALBOX_TITLE__</string>
	<key>CFBundleDisplayName</key>
	<string>__SEALBOX_TITLE__</string>
	<key>CFBundleIconFile</key>
	<string>AppIcon</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>${VER}</string>
	<key>CFBundleVersion</key>
	<string>${VER}</string>
	<key>LSMinimumSystemVersion</key>
	<string>10.15</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>© M&amp;J Group · 云图SealBox</string>
</dict>
</plist>
PLIST
codesign --force --sign - --identifier com.mjgroup.yuntu.sealbox.viewer "$OUT"
codesign --verify --deep --strict --verbose=2 "$OUT"
