#!/bin/sh
# Builds TS3VoiceVolume.asi (32-bit) with MinGW-w64.
set -e
cd "$(dirname "$0")"
mkdir -p ../build
i686-w64-mingw32-gcc -O2 -Wall -Wextra -std=gnu11 -shared -s \
  -static-libgcc -Wl,--enable-stdcall-fixup \
  -o ../build/TS3VoiceVolume.asi ts3voice.c -lm
echo built ../build/TS3VoiceVolume.asi
