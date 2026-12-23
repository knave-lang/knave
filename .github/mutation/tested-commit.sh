#!/usr/bin/env bash

tested_commit_in() {
  sed -n 's/.*<!-- tested: \([0-9a-f]\{40\}\) -->.*/\1/p' | head -n 1
}
