#!/bin/sh
if [ -n "$STUB_RECORD" ]; then
  printf '%s\n' "$@" > "$STUB_RECORD"
fi
config=
if [ -n "$STUB_SYSTEM_RECORD" ] || [ -n "$STUB_LINK_RECORD" ]; then
  previous=
  for argument in "$@"; do
    if [ "$previous" = "--config" ]; then
      config=$argument
    fi
    previous=$argument
  done
fi
if [ -n "$STUB_SYSTEM_RECORD" ]; then
  system_dir=
  if [ -n "$config" ] && [ -r "$config" ]; then
    system_dir=$(sed -n 's/^system_directory = "\(.*\)"$/\1/p' "$config")
  fi
  resolved="$system_dir/$STUB_SYSTEM_FILE"
  link=no
  if [ -L "$resolved" ]; then
    link=yes
  fi
  target=
  if [ "$link" = yes ]; then
    target=$(readlink "$resolved")
  fi
  {
    printf 'CONFIG=%s\n' "$config"
    printf 'SYSTEM_DIR=%s\n' "$system_dir"
    printf 'SYSTEM_FILE=%s\n' "$resolved"
    printf 'LINK=%s\n' "$link"
    printf 'TARGET=%s\n' "$target"
  } > "$STUB_SYSTEM_RECORD"
fi
if [ -n "$STUB_LINK_RECORD" ]; then
  launch_dir=${config%/*}
  link_path="$launch_dir/$STUB_LINK_FILE"
  link=no
  if [ -L "$link_path" ]; then
    link=yes
  fi
  bytes=
  if [ "$link" = yes ]; then
    bytes=$(cat "$link_path")
  fi
  {
    printf 'LINK_PATH=%s\n' "$link_path"
    printf 'LINK=%s\n' "$link"
    printf 'BYTES=%s\n' "$bytes"
  } > "$STUB_LINK_RECORD"
fi
exit "${STUB_EXIT:-0}"
