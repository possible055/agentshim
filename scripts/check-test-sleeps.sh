#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <base-sha> <head-sha>" >&2
    exit 2
fi
base=$1
head=$2

changed=$(mktemp)
trap 'rm -f "$changed"' EXIT
git diff --name-only --diff-filter=ACMRT -z "$base" "$head" > "$changed"

status=0
while IFS= read -r -d '' file; do
    case "$file" in
        crates/test-support/src/* | adapters/dsh/tests/helpers/*) continue ;;
    esac
    case "$file" in
        *.rs | *.ts) ;;
        *) continue ;;
    esac

    test_ranges=
    case "$file" in
        tests/* | benches/* | */tests/* | */tests.rs) ;;
        src/*.rs | crates/*/src/*.rs)
            test_ranges=$(git show "$head:$file" | awk '
                !start && /^[[:space:]]*mod (tests|test_suite)[[:space:]]*\{/ {
                    match($0, /^[[:blank:]]*/)
                    indent = substr($0, 1, RLENGTH)
                    start = NR
                    next
                }
                start && $0 ~ ("^" indent "[}][[:space:]]*(//.*)?$") {
                    print start, NR
                    start = 0
                }
            ')
            [ -n "$test_ranges" ] || continue
            ;;
        *) continue ;;
    esac

    git diff --no-ext-diff --unified=1 "$base" "$head" -- "$file" |
    awk -v file="$file" -v test_ranges="$test_ranges" '
        BEGIN { count = split(test_ranges, bounds, /[[:space:]]+/) }
        function in_test(line, i) {
            if (count == 0) return 1
            for (i = 1; i < count; i += 2) {
                if (line >= bounds[i] && line <= bounds[i + 1]) return 1
            }
            return 0
        }
        /^\+\+\+|^---/ { next }
        /^@@ / {
            split(substr($0, index($0, "+") + 1), range, ",")
            newline = range[1] + 0
            prev = ""
            next
        }
        /^ / { newline++; prev = substr($0, 2); next }
        /^-/ { next }
        /^\+/ {
            line = substr($0, 2)
            is_rs_sleep = file ~ /\.rs$/ && line ~ /(thread|tokio::time)::sleep[[:space:]]*\(/
            is_ts_sleep = file ~ /\.ts$/ && line ~ /(^|[^[:alnum:]_$])setTimeout[[:space:]]*\(/
            if ((is_rs_sleep || is_ts_sleep) && in_test(newline) &&
                line !~ /sleep-allow:/ && prev !~ /sleep-allow:/) {
                printf "%s:%d: new sleep without a sleep-allow marker: %s\n", file, newline, line
                bad = 1
            }
            newline++
            prev = line
            next
        }
        END { exit bad }
    ' || status=1
done < "$changed"

if [ "$status" -ne 0 ]; then
    echo "test-sleep gate: fixed sleeps are not allowed in test code; poll with a deadline" >&2
    echo "(crates/test-support helpers, or add a 'sleep-allow: <reason>' comment when no event exists)" >&2
fi
exit "$status"
