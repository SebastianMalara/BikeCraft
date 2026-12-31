#!/bin/sh
# The SHA-256 digest of the drivetrain data file, as base64, for the integrity
# metadata build-web.sh writes into the snippet the data fetch demands. The build
# stops unless it is exactly 44 base64 characters: an openssl failure must not write
# an empty digest, which the browser would discard and fetch the body unverified.
set -e
raw=$(mktemp)
trap 'rm -f "$raw"' EXIT
digest=
openssl dgst -sha256 -binary -out "$raw" "$1" && digest=$(openssl base64 -A -in "$raw") || digest=
printf '%s' "sha256-$digest" | grep -qE '^sha256-[A-Za-z0-9+/]{43}=$' || {
  echo "drive-data-digest.sh: no well-formed SHA-256 digest of $1 (openssl gave '$digest')" >&2
  exit 1
}
printf '%s' "$digest"
