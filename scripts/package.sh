#!/bin/zsh
# Build distributable macOS artifacts (Universal binary: Apple Silicon + Intel, macOS 11+):
#   dist/뚝딱 압축-<version>.dmg  Disk image containing the app and Applications link
#   dist/뚝딱 압축-<version>.zip  App bundle archive without macOS resource forks
#   dist/설치 방법.txt            Installation instructions
# Run from repository root: ./scripts/package.sh
set -euo pipefail
cd "$(dirname "$0")/.."

NAME="뚝딱 압축"
BIN="dduk-zip"
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
DIST="dist"
# Build in a temporary directory to avoid iCloud extended attributes that break codesign.
WORK=$(mktemp -d "${TMPDIR:-/tmp}/ddukzip-package.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/$NAME.app"
export MACOSX_DEPLOYMENT_TARGET=11.0

echo "1/5 Build universal binaries (aarch64 + x86_64)"
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

echo "2/5 Create app bundle"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/$BIN" \
  "target/aarch64-apple-darwin/release/$BIN" \
  "target/x86_64-apple-darwin/release/$BIN"

# Verify the binary links only against macOS system libraries.
if otool -L "$APP/Contents/MacOS/$BIN" | grep -E '^[[:space:]]' | grep -v -E '^[[:space:]]*/(System|usr/lib)/' ; then
  echo "Error: binary links against non-system libraries (see above)." >&2
  exit 1
fi

echo "3/5 Generate app icon"
"target/aarch64-apple-darwin/release/$BIN" --make-icon "$WORK/icon.png"
ICONSET="$WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s "$WORK/icon.png" --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d "$WORK/icon.png" --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>ko</string>
	<key>CFBundleDisplayName</key>
	<string>$NAME</string>
	<key>CFBundleName</key>
	<string>$NAME</string>
	<key>CFBundleExecutable</key>
	<string>$BIN</string>
	<key>CFBundleIconFile</key>
	<string>AppIcon</string>
	<key>CFBundleIdentifier</key>
	<string>app.ddukzip.DdukZip</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$VERSION</string>
	<key>CFBundleVersion</key>
	<string>$VERSION</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.utilities</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null

echo "4/5 Ad-hoc code signing"
xattr -cr "$APP"
codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

echo "5/5 Create DMG and ZIP"
STAGE="$WORK/dmg"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/$NAME.app"
ln -s /Applications "$STAGE/Applications"
cat > "$STAGE/설치 방법.txt" <<'TXT'
뚝딱 압축 설치 절차

1. "뚝딱 압축" 앱을 "Applications"(응용 프로그램) 폴더로 이동
2. 응용 프로그램 폴더에서 "뚝딱 압축" 우클릭 후 [열기] 클릭 (최초 1회, 미서명 앱 경고 해제)
   - [열기] 항목 미표시 시: 시스템 설정 > 개인정보 보호 및 보안 > [그래도 열기] 클릭
3. 앱 [설정] 탭에서 [오른쪽 클릭 메뉴에 등록] 클릭 후 [Finder 다시 시작] 클릭
4. Finder에서 파일 우클릭 > [빠른 동작] 메뉴에서 "뚝딱 압축하기", "뚝딱 여기에 풀기" 사용

광고 없음 · 업데이트 확인 없음 · 네트워크 통신 없음
TXT
hdiutil create -quiet -volname "$NAME" -srcfolder "$STAGE" -fs HFS+ -format UDZO "$WORK/$NAME-$VERSION.dmg"
ditto -c -k --norsrc --noextattr --keepParent "$APP" "$WORK/$NAME-$VERSION.zip"

mkdir -p "$DIST"
rm -rf "$DIST/$NAME.app" "$DIST/.work"
rm -f "$DIST/$NAME-$VERSION.dmg" "$DIST/$NAME-$VERSION.zip"
cp "$WORK/$NAME-$VERSION.dmg" "$WORK/$NAME-$VERSION.zip" "$STAGE/설치 방법.txt" "$DIST/"

echo "Done:"
ls -lh "$DIST"
