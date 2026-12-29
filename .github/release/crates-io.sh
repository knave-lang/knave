#!/usr/bin/env bash
source .github/release/refuse.sh

crates_io_status() {
  curl --silent --show-error --retry 3 --output /dev/null --write-out '%{http_code}' \
    --user-agent "$CRATES_IO_USER_AGENT" "$CRATES_IO_API/$1" || refuse "could not reach crates.io for $1"
}
