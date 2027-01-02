#!/usr/bin/env bash
# Runs `just serve` in the background, and logs to tmp/serve.log.
set -euo pipefail

# The lock keeps a second `dc up` from starting a second server.
# shellcheck disable=SC2016
setsid --fork flock --nonblock /tmp/serve.lock \
    bash -c 'exec nix develop .#serve --command just serve > tmp/serve.log 2>&1' \
    < /dev/null > /dev/null 2>&1
