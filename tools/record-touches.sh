#!/bin/sh
# Records raw touchscreen events (kernel timestamps, pressure, contact
# ellipse) and the screen from a phone over USB, while you play normally.
# Survives USB hiccups: waits for the phone and appends to new parts.
# Stop by killing the process.
#
#   tools/record-touches.sh SERIAL
set -u
SERIAL=${1:?which phone? adb devices lists them}
ADB=${ADB:-adb}
OUT=${CASTELLAN_DATA:-$(cd "$(dirname "$0")/.." && pwd)/data}/touch/device/$(date +%Y%m%d-%H%M%S)
mkdir -p "$OUT"
SCR=
trap '[ -n "$SCR" ] && kill -INT $SCR 2>/dev/null; wait; echo "saved to $OUT"; exit 0' INT TERM
part=0
while :; do
  until [ "$($ADB -s "$SERIAL" get-state 2>/dev/null)" = device ]; do
    echo "waiting for $SERIAL (accept the USB debugging prompt, tick Always allow)"
    sleep 3
  done
  part=$((part + 1))
  DEV=$($ADB -s "$SERIAL" shell getevent -lp | awk '/^add device/{d=$4} /ABS_MT_POSITION_X/{print d; exit}')
  [ -f "$OUT/info.txt" ] || {
    echo "serial=$SERIAL device=$DEV"
    $ADB -s "$SERIAL" shell getprop ro.product.model
    $ADB -s "$SERIAL" shell wm size
    $ADB -s "$SERIAL" shell getevent -lp "$DEV"
  } > "$OUT/info.txt"
  echo "recording part $part of $DEV to $OUT"
  # MKV stays readable if the recording is cut off.
  ADB="$ADB" scrcpy -s "$SERIAL" --no-window --no-control --no-audio --max-size 1280 --max-fps 15 \
    --record "$OUT/screen-$part.mkv" >"$OUT/scrcpy-$part.log" 2>&1 &
  SCR=$!
  $ADB -s "$SERIAL" exec-out getevent -lt "$DEV" > "$OUT/events-$part.txt"
  echo "part $part ended, reconnecting"
  kill -INT $SCR 2>/dev/null; wait $SCR 2>/dev/null; SCR=
  sleep 2
done
