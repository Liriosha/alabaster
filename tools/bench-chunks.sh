#!/usr/bin/env bash
set -euo pipefail

side=${1:?usage: bench-chunks.sh vanilla|ours|<a folder in .rivals> [chunks per side] [port]}
chunks=${2:-32}
quiet_seconds=3
source "$(dirname "$0")/bench-common.sh"
port=${3:-$(free_port)}
dir=$scratch

write_config "$dir" "server-port=$port" level-type=minecraft:normal level-seed=12345 generate-structures=true
start_server "$side" "$dir" server console
wait_for "$dir/log" 'Done (' 300 "$server"
sleep 5
hz=$(getconf CLK_TCK)
edge=$((chunks * 16 - 1))
cpu_before=$(cpu_ticks "$server")
started=$(date +%s%N)
for (( x = 0; x <= edge; x += 256 )); do
  for (( z = 0; z <= edge; z += 256 )); do
    echo "forceload add $x $z $(( x + 255 < edge ? x + 255 : edge )) $(( z + 255 < edge ? z + 255 : edge ))" >&"$console"
  done
done
last=$cpu_before
quiet=0
while (( quiet < quiet_seconds )); do
  sleep 1
  now=$(cpu_ticks "$server")
  if (( now - last < hz )); then
    quiet=$((quiet + 1))
  else
    quiet=0
  fi
  last=$now
done
finished=$(date +%s%N)
peak=$(awk '/VmHWM/ { printf "%.0f", $2 / 1024 }' "/proc/$server/status")
echo "stop" >&"$console"
exec {console}>&-
wait "$server" || true
awk -v nanos=$((finished - started)) -v quiet="$quiet_seconds" -v used=$((last - cpu_before)) -v hz="$hz" -v peak="$peak" -v chunks="$chunks" -v side="$side" 'BEGIN { printf "== %s, %d by %d chunks\n%.1f s until under one busy core, %.1f s of CPU, %s MB at the peak\n", side, chunks, chunks, nanos / 1e9 - quiet, used / hz, peak }'
