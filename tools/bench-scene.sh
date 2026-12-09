#!/usr/bin/env bash
set -euo pipefail

side=${1:?usage: bench-scene.sh vanilla|ours|<a folder in .rivals> <scene in tools/bench-scenes> [seconds] [port]}
scene=${2:?usage: bench-scene.sh vanilla|ours|<a folder in .rivals> <scene in tools/bench-scenes> [seconds] [port]}
seconds=${3:-60}
source "$(dirname "$0")/bench-common.sh"
port=${4:-$(free_port)}
dir=$scratch
file=$root/tools/bench-scenes/$scene.txt
[[ -f $file ]] || { echo "no scene $file" >&2; exit 2; }

send_scene() {
  local line
  local words
  local x
  local z
  local command
  local placed
  while IFS= read -r line || [[ -n $line ]]; do
    [[ -z $line || $line == \#* ]] && continue
    read -r -a words <<< "$line"
    case ${words[0]} in
      area)
        for (( z = words[2]; z <= words[4]; z += 128 )); do
          for (( x = words[1]; x <= words[3]; x += 128 )); do
            echo "forceload add $x $z $(( x + 127 < words[3] ? x + 127 : words[3] )) $(( z + 127 < words[4] ? z + 127 : words[4] ))" >&"$console"
          done
        done
        echo "say chunks forced" >&"$console"
        wait_for "$dir/log" 'chunks forced' 300 "$server"
        ;;
      grid)
        command=${line#grid * * * }
        for (( z = 0; z < words[2]; z++ )); do
          for (( x = 0; x < words[1]; x++ )); do
            placed=${command//\{x\}/$(( x * words[3] ))}
            echo "${placed//\{z\}/$(( z * words[3] ))}" >&"$console"
          done
        done
        ;;
      *)
        echo "$line" >&"$console"
        ;;
    esac
  done < "$file"
}

write_config "$dir" "server-port=$port"
start_server "$side" "$dir" server console
wait_for "$dir/log" 'Done (' 180 "$server"
echo "gamerule spawn_mobs false" >&"$console"
send_scene
echo "say scene built" >&"$console"
wait_for "$dir/log" 'scene built' 600 "$server"
sleep "${BENCH_SETTLE:-20}"
cpu_before=$(cpu_ticks "$server")
for (( sample = 0; sample < seconds; sample += 5 )); do
  sleep 5
  echo "tick query" >&"$console"
done
cpu_after=$(cpu_ticks "$server")
resources=$(resources "$server" $((cpu_after - cpu_before)) "$seconds")
settled=$(settled_memory "$side" "$server")
echo "stop" >&"$console"
exec {console}>&-
wait "$server" || true
echo "== $side, scene $scene"
echo "$resources"
echo "$settled"
awk '
  /Average time per tick/ { match($0, /tick: [0-9.]+/); sum += substr($0, RSTART + 6, RLENGTH - 6); count++ }
  /Percentiles/ { match($0, /P99: [0-9.]+/); value = substr($0, RSTART + 5, RLENGTH - 5); if (value > p99) p99 = value }
  END { if (count) printf "average tick %.1f ms, worst P99 %.1f ms\n", sum / count, p99; else print "no tick query answered" }
' "$dir/log"
