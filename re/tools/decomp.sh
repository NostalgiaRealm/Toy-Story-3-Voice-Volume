#!/bin/bash
# decomp.sh addr...  -> re/decomp/<addr>.c
# Decompiles functions with Ghidra headless. Needs GHIDRA_HOME (Ghidra 12.x)
# and a Ghidra project re/ghidra/TS3 with your own Game-TS3.exe 1.0 imported
# (not included in this repository).
: "${GHIDRA_HOME:?set GHIDRA_HOME to your Ghidra install}"
P="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$P/re/decomp"
exec "$GHIDRA_HOME/support/analyzeHeadless" "$P/re/ghidra" TS3 -process Game-TS3.exe -noanalysis -readOnly -scriptPath "$P/re/tools/ghidra_scripts" -postScript DecompAt.java "$P/re/decomp" "$@" > "$P/re/decomp/last.log" 2>&1 < /dev/null
