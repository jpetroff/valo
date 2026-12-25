#!/usr/bin/env bash
# The consumer outside of its sources (12.0): build it on its own, check that
# the executable's dependencies hold no compiler, then run a copy of the
# executable in an empty folder. `make test-consumer`; PROFILE=release for the
# optimised build.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
target=${CONSUMER_TARGET:-$here/../../../target/consumer}
profile=${PROFILE:-debug}
flags=()
[ "$profile" = release ] && flags=(--release)

tree=$(cargo tree --manifest-path "$here/Cargo.toml" -e normal --prefix none)
if grep -q '^valo-compiler ' <<<"$tree"; then
    echo "the runtime depends on valo-compiler:" >&2
    echo "$tree" >&2
    exit 1
fi
cargo build --manifest-path "$here/Cargo.toml" --target-dir "$target" "${flags[@]}"

empty=$(mktemp -d)
trap 'rm -rf "$empty"' EXIT
cp "$target/$profile/valo-consumer" "$empty/"
(cd "$empty" && env -i ./valo-consumer)
echo "consumer ok ($profile, $(wc -c <"$empty/valo-consumer") bytes)"
