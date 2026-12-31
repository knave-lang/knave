#!/usr/bin/env bash
# Leave out --locked: only then does cargo check the manifest's [profile.*.package.*] sections against the
# install graph, which has no dev-dependencies, as `cargo install knave` does.
set -euo pipefail
shopt -s inherit_errexit

readonly PACKAGES="$PWD/target/package"
readonly TARGET="$PWD/target"
readonly PATH_REMINDER='be sure to add .* to your PATH'
UNPACKED=$(mktemp -d)
readonly UNPACKED
readonly LOG="$UNPACKED/install.log"

main() {
  local knave expand semantics
  knave=$(unpack_crate knave)
  expand=$(unpack_crate knave-expand)
  semantics=$(unpack_crate knave-semantics)
  require_release_profile "$knave"
  cd "$UNPACKED"
  install_knave "$knave" "$expand" "$semantics"
  refuse_warnings
}

unpack_crate() {
  local crate=$1 version
  version=$(cargo metadata --no-deps --format-version 1 |
    jq --exit-status --raw-output --arg crate "$crate" '.packages[] | select(.name == $crate) | .version')
  tar --extract --gzip --file "$PACKAGES/$crate-$version.crate" --directory "$UNPACKED"
  echo "$UNPACKED/$crate-$version"
}

require_release_profile() {
  if ! grep --quiet '^\[profile\.release\]$' "$1/Cargo.toml"; then
    echo "::error::The packaged compiler carries no [profile.release], so cargo install would build it without the workspace's release settings. Run cargo xtask ship-profiles before cargo package." >&2
    exit 1
  fi
}

install_knave() {
  local knave=$1 expand=$2 semantics=$3
  cargo install --debug --color never --path "$knave" --root "$UNPACKED/root" --target-dir "$TARGET" \
    --config "patch.crates-io.knave-expand.path=\"$expand\"" \
    --config "patch.crates-io.knave-semantics.path=\"$semantics\"" 2>&1 | tee "$LOG"
}

refuse_warnings() {
  local warnings
  warnings=$(grep '^warning:' "$LOG" | grep --invert-match "$PATH_REMINDER" || true)
  if [ -n "$warnings" ]; then
    echo "::error::cargo install of the packaged crate printed a warning, such as for a [profile.*.package.*] section that names a dev-dependency. Such a section belongs in .cargo/config.toml, which cargo package leaves out."
    echo "$warnings" >&2
    exit 1
  fi
}

main
