#!/bin/bash
# This job may run again with the original image, without the signing key.
set +x
set -euo pipefail
umask 077
: "${APPLE_ID:?Brak APPLE_ID}"
: "${APPLE_PASSWORD:?Brak APPLE_PASSWORD}"
export -n APPLE_ID APPLE_PASSWORD
[[ "$SUBMISSION_ID" =~ ^[0-9a-fA-F-]{36}$ && "$TEAM_ID" =~ ^[A-Z0-9]{10}$ ]] || { echo "::error::Nieprawidłowe dane lub suma kontrolna w wierszu $LINENO." >&2; exit 1; }
[[ "$APP_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "$DMG_SHA256" =~ ^[0-9a-f]{64}$ ]] || { echo "::error::Nieprawidłowe dane lub suma kontrolna w wierszu $LINENO." >&2; exit 1; }
product="Ewidencja schroniska"
work=$(mktemp -d "$RUNNER_TEMP/verify-macos.XXXXXXXX")
mount="$work/mounted"
mounted=false
cleanup() {
  if [[ "$mounted" == true ]]; then hdiutil detach "$mount" || return; fi
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 1' INT TERM
dmg="$work/${product}_${APP_VERSION}_aarch64.dmg"
printf '%s\n' "$APPLE_PASSWORD" | /usr/bin/openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 \
  -md sha256 -pass stdin -in pending.dmg.enc -out "$dmg"
[[ $(shasum -a 256 "$dmg" | awk '{print $1}') == "$DMG_SHA256" ]] || { echo "::error::Nieprawidłowe dane lub suma kontrolna w wierszu $LINENO." >&2; exit 1; }
codesign --verify --strict --verbose=2 "$dmg"

echo "Sprawdzanie zgłoszenia Apple $SUBMISSION_ID"
if ! xcrun notarytool wait "$SUBMISSION_ID" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" \
    --team-id "$TEAM_ID" --timeout 60m --output-format json > "$work/decision.json"; then
  echo "::error::Sprawdź status zgłoszenia $SUBMISSION_ID. Po przekroczeniu limitu ponów tylko zadanie verify-macos."
  exit 1
fi
unset APPLE_ID APPLE_PASSWORD
jq '{id,status,message}' "$work/decision.json"
jq -e --arg id "$SUBMISSION_ID" '.id == $id and .status == "Accepted"' "$work/decision.json" >/dev/null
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
