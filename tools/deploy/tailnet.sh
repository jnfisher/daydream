#!/usr/bin/env bash
# Run Daydream on this Linux or macOS machine for your own Tailscale tailnet only: nothing on
# the internet, no Funnel and no `tailscale serve` (so anything else the machine serves on
# 443 is left alone). Daydream listens on this machine's tailnet address at port 7340, and
# you open http://<machine>:7340/ from any device on the tailnet. See docs/deploy-tailnet.md.
#
# This is funnel.sh with DAYDREAM_TAILNET_ONLY=1: the same realm, access token, user service
# and updates, and the same settings (DAYDREAM_PORT, ...). It installs the latest GitHub
# release's binary rather than building (DAYDREAM_INSTALL=source builds from source).
# The choice is remembered, and setup installs `daydream-tailnet` for later runs:
#
#   tailnet.sh                  set up, or redo the whole setup
#   daydream-tailnet update     install and restart when there is a newer release
#   daydream-tailnet auto-update on|off
#   daydream-tailnet off        stop the service and auto-update (realm and token stay)
set -euo pipefail
export DAYDREAM_TAILNET_ONLY=1

here=$(cd "$(dirname "$0")" && pwd -P)
if [ -f "$here/funnel.sh" ]; then
    funnel=$here/funnel.sh
elif [ -f "$here/daydream-funnel" ]; then
    funnel=$here/daydream-funnel
else
    # Run on its own (downloaded with curl): fetch funnel.sh from the same branch.
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    curl -fsSL "https://raw.githubusercontent.com/jnfisher/daydream/${DAYDREAM_REF:-main}/tools/deploy/funnel.sh" \
        -o "$tmp/funnel.sh"
    funnel=$tmp/funnel.sh
fi
bash "$funnel" "$@"

# Later runs: `daydream-tailnet`, beside the `daydream-funnel` that setup installs.
bin=$HOME/.local/bin
self=$(cd "$(dirname "$0")" && pwd -P)/$(basename "$0")
if [ -x "$bin/daydream-funnel" ] && [ "$self" != "$bin/daydream-tailnet" ] &&
    ! cmp -s "$self" "$bin/daydream-tailnet"; then
    cp "$self" "$bin/daydream-tailnet.new" 2>/dev/null && chmod 755 "$bin/daydream-tailnet.new" &&
        mv -f "$bin/daydream-tailnet.new" "$bin/daydream-tailnet"
fi
