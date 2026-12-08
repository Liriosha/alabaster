#!/usr/bin/env bash
set -euo pipefail

binary=$1
objdump=${2:-objdump}
allowed=$(dirname "$0")/cpu-dispatch.txt

scan=$("$objdump" -d --no-show-raw-insn -C "$binary" | awk '
  /^[0-9a-f]+ <.*>:$/ { name = substr($0, index($0, "<") + 1); sub(/>:$/, "", name); functions++; next }
  /^ *[0-9a-f]+:\t/ {
    if (name in flagged) next
    text = $0
    sub(/^ *[0-9a-f]+:\t/, "", text)
    count = split(text, words, " ")
    first = 1
    while (first < count && words[first] ~ /^(lock|rep|repz|repe|repnz|repne|notrack|bnd|data16|addr32|rex(\.[WRXB]+)?|[cdefgs]s)$/) first++
    mnemonic = words[first]
    if (mnemonic ~ /^(\{v?ex|\{evex|v[a-z]|(andn|bextr|blsi|blsmsk|blsr|bzhi|mulx|pdep|pext|rorx|sarx|shlx|shrx|lzcnt|movbe|adcx|adox|rdrand|rdseed)[wlq]?$|aes|pclmul|sha1|sha256|gf2p8)/ || text ~ /%[yz]mm|%xmm(1[6-9]|2[0-9]|3[01])([^0-9]|$)|%k[0-7]([^0-9]|$)/) {
      flagged[name] = 1
      print "above " name
    }
  }
  END { print "functions " functions + 0 }
')

if grep -q -x 'functions 0' <<< "$scan"; then
  echo "$binary has no symbols, so its instructions can't be told apart by function" >&2
  exit 1
fi
found=$(sed -n 's/^above //p' <<< "$scan")
unexpected=$(grep -v -E -f <(grep -v -E '^(#|$)' "$allowed") <<< "$found" || true)
if [[ -n $unexpected ]]; then
  echo "$binary runs instructions above x86-64-v2 outside the runtime-dispatched code in tools/cpu-dispatch.txt, so it would crash on older CPUs:" >&2
  echo "$unexpected" >&2
  exit 1
fi
echo "$(grep -c . <<< "$found") runtime-dispatched functions above x86-64-v2, none elsewhere"
