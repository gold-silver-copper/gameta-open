#!/usr/bin/env bash
# Production and test line counts (the same split and line rule the
# previous game's scripts/loc.sh used, so the numbers compare).
#
# production = every *.rs under src/ and crates/*/src/ except files named tests.rs,
#              *_tests.rs or testing.rs (the headless test driver), every
#              file under tests/, crates/*/tests/ or crates/*/benches/, and the body of any
#              `#[cfg(test)]` item (a `mod`, `impl`, `fn`, ... block)
# test       = everything excluded above
# count      = lines that are not blank and do not start with // or //!
#              after trimming
#
# Usage: scripts/loc.sh            totals
#        scripts/loc.sh --files    per-file production counts, largest first
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target

is_test_file() {
  case "$1" in
    */tests.rs|*_tests.rs|*/testing.rs|tests/*|crates/*/tests/*|crates/*/benches/*) return 0 ;;
    *) return 1 ;;
  esac
}

# Prints the production part of a file (cfg(test) module bodies removed)
# to stdout, and the test part to fd 3.
split_file() {
  awk '
    function trimmed(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
    BEGIN { intest = 0; depth = 0; pending = 0 }
    {
      line = $0
      t = trimmed(line)
      if (!intest && pending && t ~ /^(pub(\([a-z]+\))? )?(mod|impl|fn|struct|enum|const|static|type)[ <]/ && t ~ /[{=]/) {
        intest = 1; depth = 0; pending = 0
      } else if (!intest && t == "#[cfg(test)]") {
        pending = 1
        print line > "/dev/fd/3"
        next
      } else if (pending && t !~ /^#\[/) {
        pending = 0
      }
      if (intest) {
        n = gsub(/\{/, "{", t); m = gsub(/\}/, "}", t)
        depth += n - m
        print line > "/dev/fd/3"
        if (depth <= 0) { intest = 0 }
        next
      }
      print line
    }' "$1"
}

count_lines() {
  awk '{ t = $0; sub(/^[ \t]+/, "", t); if (t == "" || t ~ /^\/\//) next; c++ } END { print c + 0 }'
}

prod_total=0; test_total=0
declare -a rows
while IFS= read -r f; do
  if is_test_file "$f"; then
    n=$(count_lines < "$f"); test_total=$((test_total + n))
  else
    tmp_test=$(mktemp -p target loc.XXXXXX)
    p=$(split_file "$f" 3>"$tmp_test" | count_lines)
    t=$(count_lines < "$tmp_test"); rm -f "$tmp_test"
    prod_total=$((prod_total + p)); test_total=$((test_total + t))
    rows+=("$p $f")
  fi
done < <(find src tests crates -name '*.rs' | sort)

case "${1:-}" in
  --files)
    printf '%s\n' "${rows[@]}" | sort -rn | awk '{ printf "%6d  %s\n", $1, $2 }'
    ;;
  *)
    printf 'production %d\ntest       %d\n' "$prod_total" "$test_total"
    ;;
esac
