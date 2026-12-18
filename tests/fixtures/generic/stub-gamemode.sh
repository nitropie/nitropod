#!/bin/sh
if [ -n "$GAMEMODE_RECORD" ]; then
  printf '%s\n' "$@" > "$GAMEMODE_RECORD"
fi
exec "$@"
