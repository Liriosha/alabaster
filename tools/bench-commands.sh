#!/usr/bin/env bash
set -euo pipefail

side=${1:?usage: bench-commands.sh vanilla|ours [seconds per case] [port]}
seconds=${2:-12}
source "$(dirname "$0")/bench-common.sh"
port=${3:-$(free_port)}
dir=$scratch

average() {
  grep 'Average time per tick' "$dir/log" | tail -1 | sed -E 's/.*tick: ([0-9.]+)ms.*/\1/'
}

measure() {
  local name
  local number
  name=$1
  number=$2
  echo "scoreboard players set #case case $number" >&"$console"
  sleep "$seconds"
  echo "tick query" >&"$console"
  sleep 1
  printf '%-16s %s ms\n' "$name" "$(average)"
}

write_config "$dir" "server-port=$port"
mkdir -p "$dir/world"
mapfile -t cases < <(python3 "$root/tools/bench-commands.py" "$dir/world")
start_server "$side" "$dir" server console
wait_for "$dir/log" 'Done (' 180 "$server"
echo "forceload add 0 0" >&"$console"
sleep 4
echo "function bench:setup" >&"$console"
sleep 3
echo "== $side, average tick per case"
measure base 0
for index in "${!cases[@]}"; do
  measure "${cases[index]}" $((index + 1))
done
echo "stop" >&"$console"
exec {console}>&-
wait "$server" || true
