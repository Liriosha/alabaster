root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
scratch=$(mktemp -d)
trap 'pkill -P $$ 2> /dev/null || true; rm -rf "$scratch"' EXIT
trap 'exit 1' INT TERM HUP PIPE

free_port() {
  python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'
}

write_config() {
  local dir
  dir=$1
  shift
  printf 'eula=true\n' > "$dir/eula.txt"
  printf '%s\n' server-ip=127.0.0.1 online-mode=false level-type=minecraft:flat generate-structures=false level-seed=1 pause-when-empty-seconds=0 max-tick-time=-1 spawn-protection=0 "$@" > "$dir/server.properties"
}

start_server() {
  local side
  local dir
  local -n started_ref=$3
  local -n console_ref=$4
  local java
  local classpath
  local launcher
  local fd
  side=$1
  dir=$2
  mkfifo "$dir/in"
  java=$root/.vanilla/jdk-25/bin/java
  if [[ $side == vanilla ]]; then
    classpath=$(find "$root/.vanilla/26.3/bundle/META-INF" -name '*.jar' | sort | paste -sd:)
    (cd "$dir" && exec "$java" -Xmx"${BENCH_HEAP:-4G}" ${BENCH_JAVA_OPTS:-} -cp "$classpath" net.minecraft.server.Main nogui < "$dir/in" > "$dir/log" 2>&1) &
  elif [[ $side != ours ]]; then
    cp -r "$root/.rivals/$side/." "$dir/"
    launcher=paper.jar
    if [[ -f $dir/fabric-server-launch.jar ]]; then
      launcher=fabric-server-launch.jar
    fi
    (cd "$dir" && exec "$java" -Xmx"${BENCH_HEAP:-4G}" ${BENCH_JAVA_OPTS:-} -jar "$launcher" nogui < "$dir/in" > "$dir/log" 2>&1) &
  else
    mkdir -p "$dir/versions/26.3"
    cp "$root/.vanilla/26.3/bundle/META-INF/versions/26.3/server-26.3.jar" "$dir/versions/26.3/"
    (cd "$dir" && exec "${BENCH_BIN:-$root/target/dist/calcite-server}" nogui < "$dir/in" > "$dir/log" 2>&1) &
  fi
  started_ref=$!
  exec {fd}> "$dir/in"
  console_ref=$fd
}

wait_for() {
  local log
  local pattern
  local limit
  local pid
  local waited
  log=$1
  pattern=$2
  limit=$3
  pid=$4
  waited=0
  until grep -q "$pattern" "$log"; do
    sleep 1
    waited=$((waited + 1))
    if (( waited > limit )); then
      echo "timed out waiting for $pattern in $log" >&2
      tail -5 "$log" >&2
      kill "$pid"
      exit 1
    fi
  done
}

cpu_ticks() {
  awk '{ print $14 + $15 }' "/proc/$1/stat"
}

machine_ticks() {
  awk '/^cpu / { print $2 + $3 + $4 + $7 + $8, $5 + $6 }' /proc/stat
}

settled_memory() {
  local side
  local pid
  local jcmd
  local used
  side=$1
  pid=$2
  if [[ $side != ours ]]; then
    jcmd=$root/.vanilla/jdk-25/bin/jcmd
    "$jcmd" "$pid" GC.run > /dev/null
    sleep 3
    used=$("$jcmd" "$pid" GC.heap_info | awk '/garbage-first heap/ { for (i = 1; i < NF; i++) if ($i == "used") { value = $(i + 1); sub(/K.*/, "", value); printf "%.0f", value / 1024 } }')
    awk -v used="$used" '/VmRSS/ { printf "settled: %.0f MB resident after a full collection, %s MB of it live Java heap\n", $2 / 1024, used }' "/proc/$pid/status"
  else
    awk '/VmRSS/ { printf "settled: %.0f MB resident\n", $2 / 1024 }' "/proc/$pid/status"
  fi
}

resources() {
  local pid
  local used
  local seconds
  pid=$1
  used=$2
  seconds=$3
  awk -v used="$used" -v hz="$(getconf CLK_TCK)" -v seconds="$seconds" '/VmRSS|VmHWM|Threads/ { printf "%s %s %s  ", $1, $2, $3 } END { printf "CPU %.0f%% of one core", 100 * used / hz / seconds }' "/proc/$pid/status"
}
