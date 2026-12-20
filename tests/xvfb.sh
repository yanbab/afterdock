#!/bin/sh
# Smoke test: dock wmclock under a bare Xvfb and check that its icon window
# ended up inside the dock window. Needs: Xvfb, wmclock, x11-utils.
set -eu
cd "$(dirname "$0")/.."
cargo build -q
D=:99
Xvfb $D -screen 0 400x300x24 >/dev/null 2>&1 &
XVFB=$!
trap 'kill $XVFB $AD 2>/dev/null || true' EXIT
sleep 1
DISPLAY=$D ./target/debug/afterdock wmclock 2>/tmp/afterdock-test.log &
AD=$!
sleep 3
tree=$(DISPLAY=$D xwininfo -root -tree)
echo "$tree"
echo "$tree" | grep -A3 '"AfterDock"' | grep -q '64x64+0+0' || { echo "FAIL: no 64x64 child in the dock"; exit 1; }
echo "OK"
