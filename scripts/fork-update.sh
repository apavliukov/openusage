#!/usr/bin/env bash
# Install or update OpenUsage from the fork's latest Linux build.
set -euo pipefail
URL="https://github.com/apavliukov/openusage/releases/download/fork-latest/openusage-fork_amd64.deb"
TMP=$(mktemp --suffix=.deb)
trap 'rm -f "$TMP"' EXIT
curl -fL "$URL" -o "$TMP"
sudo apt install -y "$TMP"
pkill -x openusage || true
nohup openusage >/dev/null 2>&1 &
echo "OpenUsage (fork) installed and restarted."
