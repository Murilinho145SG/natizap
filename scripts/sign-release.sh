#!/bin/sh
# Signs a release's checksums with natizap's release key and publishes it.
#
# The release workflow leaves every release a draft, which the updater
# never sees. This runs on the maintainer's computer, where the secret key
# is: it checks that SHA256SUMS lists every file of the release as GitHub
# holds it, signs the list for that version (the updater refuses a
# signature made for another), uploads the signature and publishes.
#
#   scripts/sign-release.sh v0.11.0
#
# Needs gh, signed in, jq and minisign. The key is ~/.minisign/natizap.key
# unless NATIZAP_RELEASE_KEY names another; minisign asks its password.

set -eu

tag=${1:?usage: scripts/sign-release.sh vX.Y.Z}
version=${tag#v}
key=${NATIZAP_RELEASE_KEY:-$HOME/.minisign/natizap.key}
public="$(dirname "$0")/../crates/natizap-update/release.pub"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

if [ "$(gh release view "$tag" --json isDraft --jq .isDraft)" != true ]; then
  echo "$tag is not a draft: it is already published" >&2
  exit 1
fi

gh release download "$tag" --pattern SHA256SUMS --dir "$work"

# GitHub's own SHA-256 of each file, as "<hex>  <name>" like sha256sum.
gh release view "$tag" --json assets --jq '.assets[]
  | select(.name != "SHA256SUMS" and .name != "SHA256SUMS.minisig")
  | "\(.digest | ltrimstr("sha256:"))  \(.name)"' | sort -k2 > "$work/held"
sed 's/ \*/  /' "$work/SHA256SUMS" | sort -k2 > "$work/listed"
if ! cmp -s "$work/held" "$work/listed"; then
  echo "SHA256SUMS does not list the release's files as GitHub holds them:" >&2
  diff "$work/listed" "$work/held" >&2 || true
  exit 1
fi
echo "SHA256SUMS lists all $(wc -l < "$work/held") files of $tag."

minisign -S -s "$key" -m "$work/SHA256SUMS" -t "natizap $version"
# A key other than the one natizap carries would sign releases no copy
# accepts.
minisign -V -q -p "$public" -m "$work/SHA256SUMS"

gh release upload "$tag" "$work/SHA256SUMS.minisig"
gh release edit "$tag" --draft=false --latest
echo "$tag is signed and published."
