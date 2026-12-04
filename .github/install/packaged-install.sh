#!/usr/bin/env bash
# Leave out --locked: only then does cargo check the manifest's [profile.*.package.*] sections against the
# install graph, which has no dev-dependencies, as `cargo install knave` does.
set -euo pipefail

readonly PACKAGES="$PWD/target/package"
readonly TARGET="$PWD/target"
readonly UNPACKED=$(mktemp -d)
readonly LOG="$UNPACKED/install.log"
readonly PATH_REMINDER='be sure to add .* to your PATH'

main() {
  unpack_crates
  cd "$UNPACKED"
  install_knave
  refuse_warnings
}

unpack_crates() {
  for crate in "$PACKAGES"/*.crate; do
    tar --extract --gzip --file "$crate" --directory "$UNPACKED"
  done
}

install_knave() {
  local knave expand
  knave=$(echo "$UNPACKED"/knave-[0-9]*/)
  expand=$(echo "$UNPACKED"/knave-expand-[0-9]*/)
  cargo install --debug --color never --path "$knave" --root "$UNPACKED/root" --target-dir "$TARGET" \
    --config "patch.crates-io.knave-expand.path=\"$expand\"" 2>&1 | tee "$LOG"
}

refuse_warnings() {
  if grep '^warning:' "$LOG" | grep --invert-match --quiet "$PATH_REMINDER"; then
    echo "::error::cargo install of the packaged crate printed a warning. A [profile.*.package.*] section that names a dev-dependency belongs in .cargo/config.toml, which cargo package leaves out."
    exit 1
  fi
}

main
