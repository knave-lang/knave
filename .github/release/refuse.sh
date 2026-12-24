#!/usr/bin/env bash

refuse() {
  echo "::error::$1" >&2
  exit 1
}
