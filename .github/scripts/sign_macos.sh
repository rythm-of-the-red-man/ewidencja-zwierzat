#!/bin/bash
# Run only in the isolated macos-signing job. No project code runs with the key.
set +x
set -euo pipefail
trap 'echo "::error::Błąd kroku podpisywania w wierszu $LINENO." >&2' ERR
umask 077
: "${APPLE_CERTIFICATE:?Brak APPLE_CERTIFICATE w macos-signing}"
: "${APPLE_CERTIFICATE_PASSWORD:?Brak APPLE_CERTIFICATE_PASSWORD w macos-signing}"
: "${APPLE_ID:?Brak APPLE_ID w macos-signing}"
: "${APPLE_PASSWORD:?Brak APPLE_PASSWORD w macos-signing}"
# Keep credentials out of child environments, including disk and archive tools.
export -n APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_ID APPLE_PASSWORD

product="Ewidencja schroniska"
app="app/$product.app"
plist="$app/Contents/Info.plist"
version=$(plutil -extract CFBundleShortVersionString raw "$plist")
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ $(plutil -extract CFBundleIdentifier raw "$plist") == pl.ewidencjaschroniska.desktop ]]
case "$GITHUB_EVENT_NAME:$GITHUB_REF" in
  "push:refs/tags/v$version"|"workflow_dispatch:refs/heads/main") ;;
  *) echo 'Nieprawidłowe źródło wydania lub wersja aplikacji nie pasuje do tagu.' >&2; exit 1 ;;
esac
lipo "$app/Contents/MacOS/ewidencja-schroniska" -verify_arch arm64

work=$(mktemp -d "$RUNNER_TEMP/sign-macos.XXXXXXXX")
keychain="$work/signing.keychain-db"
mount="$work/mounted"
mounted=false
cleanup() {
  if [[ "$mounted" == true ]]; then hdiutil detach "$mount" || true; fi
  if [[ -f "$keychain" ]]; then security delete-keychain "$keychain" || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 1' INT TERM

echo "Przygotowanie tymczasowego pęku kluczy"
keychain_password=$(openssl rand -hex 32)
security create-keychain -p "$keychain_password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
# The hosted runner may not search a keychain created outside ~/Library/Keychains.
# Keep the existing keychains available for the Apple certificate chain.
search_list=("$keychain")
security list-keychains -d user > "$work/search-list"
while IFS= read -r path; do
  if [[ -n "$path" && "$path" != "$keychain" ]]; then search_list+=("$path"); fi
done < <(sed -E 's/^[[:space:]]*"//;s/"[[:space:]]*$//' "$work/search-list")
security list-keychains -d user -s "${search_list[@]}"
echo "Import certyfikatu i przyznanie dostępu narzędziu codesign"
printf '%s' "$APPLE_CERTIFICATE" | base64 -D > "$work/identity.p12"
security import "$work/identity.p12" -k "$keychain" -f pkcs12 -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign -T /usr/bin/security
rm "$work/identity.p12"
unset APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$keychain_password" "$keychain" >/dev/null
unset keychain_password

# Select a single valid distribution key, never an ad-hoc or development identity.
echo "Weryfikacja tożsamości Developer ID Application"
identity=$(security find-identity -v -p codesigning "$keychain" | grep '"Developer ID Application: ' || true)
if [[ -z "$identity" || "$identity" == *$'\n'* ]]; then
  echo 'Plik P12 musi zawierać jeden ważny certyfikat Developer ID Application z kluczem prywatnym.' >&2
  exit 1
fi
fingerprint=$(awk '{print $2}' <<< "$identity")
team=$(sed -En 's/.*\(([A-Z0-9]{10})\)".*/\1/p' <<< "$identity")
[[ "$fingerprint" =~ ^[0-9A-Fa-f]{40}$ && "$team" =~ ^[A-Z0-9]{10}$ ]]

echo "Podpisywanie aplikacji"
codesign --force --sign "$fingerprint" --options runtime --timestamp "$app"
codesign --verify --deep --strict --verbose=2 "$app"
ln -s /Applications app/Applications
dmg="$work/${product}_${version}_aarch64.dmg"
hdiutil create -volname "$product" -srcfolder app -format UDZO "$dmg"
echo "Podpisywanie obrazu DMG"
codesign --sign "$fingerprint" --timestamp "$dmg"
security delete-keychain "$keychain"
codesign --verify --strict --verbose=2 "$dmg"

echo "Notaryzacja obrazu DMG"
xcrun notarytool submit "$dmg" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" \
  --team-id "$team" --wait --timeout 35m --output-format json > "$work/submission.json"
unset APPLE_ID APPLE_PASSWORD
jq '{id,status,message}' "$work/submission.json"
jq -e '.status == "Accepted"' "$work/submission.json" >/dev/null
xcrun stapler staple "$dmg"
xcrun stapler validate "$dmg"
hdiutil verify "$dmg"
codesign --verify --strict --verbose=2 "$dmg"
spctl --assess --type open --context context:primary-signature -vv "$dmg"

# Verify the exact bundle users will copy from the notarized image.
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$mount" "$dmg"
mounted=true
codesign --verify --deep --strict --verbose=2 "$mount/$product.app"
spctl --assess --type execute -vv "$mount/$product.app"
hdiutil detach "$mount"
mounted=false
mkdir verified
mv "$dmg" verified/
