#!/usr/bin/env bash
set -euo pipefail

side=${1:?usage: bench-mobs.sh vanilla|ours|<a folder in .rivals> [mobs] [seconds] [port]}
mobs=${2:-20000}
seconds=${3:-60}
source "$(dirname "$0")/bench-common.sh"
port=${4:-$(free_port)}
dir=$scratch
kinds=(cow sheep pig chicken villager villager husk husk creeper spider)
spacing=2

summon_mobs() {
  local side_length
  local index
  local x
  local z
  side_length=$(awk -v n="$mobs" 'BEGIN { s = int(sqrt(n)); if (s * s < n) s++; print s }')
  for (( index = 0; index < mobs; index++ )); do
    x=$(( (index % side_length) * spacing ))
    z=$(( (index / side_length) * spacing ))
    echo "summon ${kinds[index % ${#kinds[@]}]} $x.5 -60 $z.5" >&"$console"
  done
  echo "$side_length"
}

write_config "$dir" "server-port=$port"
start_server "$side" "$dir" server console
wait_for "$dir/log" 'Done (' 180 "$server"
side_length=$(awk -v n="$mobs" 'BEGIN { s = int(sqrt(n)); if (s * s < n) s++; print s }')
extent=$(( side_length * spacing ))
for (( row = 0; row < extent; row += 128 )); do
  for (( column = 0; column < extent; column += 128 )); do
    echo "forceload add $column $row $((column + 127)) $((row + 127))" >&"$console"
  done
done
echo "gamerule spawn_mobs false" >&"$console"
echo "say chunks forced" >&"$console"
wait_for "$dir/log" 'chunks forced' 300 "$server"
summon_mobs > /dev/null
echo "say mobs summoned" >&"$console"
wait_for "$dir/log" 'mobs summoned' 600 "$server"
sleep 30
if [[ -n ${BENCH_PERF:-} ]]; then
  perf record -F 499 -g -p "$server" -o "$BENCH_PERF" -- sleep 20 > /dev/null 2>&1
fi
if [[ -n ${BENCH_COUNT:-} ]]; then
  perf stat -e instructions:u,cycles:u -p "$server" -o "$BENCH_COUNT" -- sleep 20 > /dev/null 2>&1
fi
cpu_before=$(cpu_ticks "$server")
for (( sample = 0; sample < seconds; sample += 5 )); do
  sleep 5
  echo "tick query" >&"$console"
done
cpu_after=$(cpu_ticks "$server")
resources=$(resources "$server" $((cpu_after - cpu_before)) "$seconds")
settled=$(settled_memory "$side" "$server")
sleep 2
echo "execute if entity @e" >&"$console"
sleep 3
echo "stop" >&"$console"
exec {console}>&-
wait "$server" || true
echo "== $side, $mobs mobs"
echo "$resources"
echo "$settled"
grep -E 'Average time per tick|Percentiles|Test passed, count' "$dir/log" | sed 's/^.*INFO\]: //'
