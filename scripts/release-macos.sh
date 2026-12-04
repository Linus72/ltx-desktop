#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

: "${APPLE_SIGNING_IDENTITY:?set APPLE_SIGNING_IDENTITY to your Developer ID Application identity}"
: "${NOTARY_PROFILE:?set NOTARY_PROFILE to a notarytool keychain profile}"
UPDATER_KEY="${UPDATER_KEY:-$HOME/.tauri/ltx-updater.key}"
[ -f "$UPDATER_KEY" ] || { echo "updater key not found: $UPDATER_KEY" >&2; exit 1; }
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"

VERSION="$(node -p "require('./package.json').version")"
for f in src-tauri/tauri.conf.json; do
  v="$(node -p "require('./$f').version")"
  [ "$v" = "$VERSION" ] || { echo "version mismatch: package.json $VERSION, $f $v" >&2; exit 1; }
done
grep -q "^version = \"$VERSION\"$" src-tauri/Cargo.toml || { echo "version mismatch: src-tauri/Cargo.toml" >&2; exit 1; }
REPO="${REPO:-$(gh repo view --json nameWithOwner -q .nameWithOwner)}"
TAG="v$VERSION"
BUNDLE="src-tauri/target/universal-apple-darwin/release/bundle"
OUT="src-tauri/target/release-assets/$TAG"
DMG="LTX_${VERSION}_universal.dmg"
TAR="LTX_${VERSION}_universal.app.tar.gz"
CARGO_DIR="${CARGO_HOME:-$HOME/.cargo}"
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build --remap-path-prefix=$CARGO_DIR=/cargo --remap-path-prefix=$PWD=/ltx"

pnpm tauri build --target universal-apple-darwin

xcrun notarytool submit "$BUNDLE/dmg/$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
xcrun stapler staple "$BUNDLE/dmg/$DMG"
xcrun stapler staple "$BUNDLE/macos/LTX.app"
spctl -a -vv "$BUNDLE/macos/LTX.app"

rm -rf "$OUT"
mkdir -p "$OUT"
cp "$BUNDLE/dmg/$DMG" "$OUT/"
COPYFILE_DISABLE=1 tar -czf "$OUT/$TAR" -C "$BUNDLE/macos" LTX.app
pnpm -s tauri signer sign -f "$UPDATER_KEY" --app-version "$VERSION" "$OUT/$TAR" >/dev/null

node -e '
const fs = require("fs");
const [version, url, sigFile, notesFile, out] = process.argv.slice(1);
const entry = { url, signature: fs.readFileSync(sigFile, "utf8").trim() };
const notes = notesFile ? fs.readFileSync(notesFile, "utf8").trim() : `LTX ${version}`;
const manifest = { version, notes, pub_date: new Date().toISOString(), platforms: { "darwin-aarch64": entry, "darwin-x86_64": entry } };
fs.writeFileSync(out, JSON.stringify(manifest, null, 2) + "\n");
' "$VERSION" "https://github.com/$REPO/releases/download/$TAG/$TAR" "$OUT/$TAR.sig" "${NOTES_FILE:-}" "$OUT/latest.json"

if [ "${1:-}" = "--publish" ]; then
  : "${NOTES_FILE:?set NOTES_FILE to the release notes file}"
  gh release create "$TAG" "$OUT/$DMG" "$OUT/$TAR" "$OUT/$TAR.sig" "$OUT/latest.json" \
    --repo "$REPO" --target "$(git rev-parse HEAD)" --title "${TITLE:-LTX $VERSION}" --notes-file "$NOTES_FILE" --latest
fi

echo "$OUT"
