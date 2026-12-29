#!/usr/bin/env bash
# Sign only a validated digest with a specified existing release key.
set -euo pipefail
iso=$(realpath "${1:?pass the final ISO}")
key=${2:?pass a full signing key fingerprint}
[[ $key =~ ^([a-fA-F0-9]{40}|[a-fA-F0-9]{64})$ ]] || exit 2
cd "$(dirname "$iso")"
name=$(basename "$iso")
[[ $name =~ ^YAIBA-[a-zA-Z0-9.-]+-amd64\.iso$ ]]
[[ -s $name.sha256 && ! -e $name.sha256.asc ]]
sha256sum "$name" | cmp - "$name.sha256"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
gpg --local-user "$key" --armor --detach-sign -o "$work/sig" "$name.sha256"
gpg --batch --export "$key" >"$work/key.gpg"
gpg --batch --no-auto-key-retrieve --no-default-keyring --keyring "$work/key.gpg" --verify "$work/sig" "$name.sha256"
mv -n "$work/sig" "$name.sha256.asc"
test ! -e "$work/sig"
