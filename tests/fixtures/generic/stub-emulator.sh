#!/bin/sh
if [ -n "$EMULATOR_RECORD" ]; then
  printf '%s\n' "$@" > "$EMULATOR_RECORD"
fi
exit "${EMULATOR_EXIT:-0}"
