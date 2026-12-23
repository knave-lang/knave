#!/usr/bin/env bash

last_tested_commit() {
  issue_titled "$ISSUE_TITLE" | issue_body_text | tested_commit_in
}

tested_commit_in() {
  sed -n 's/.*<!-- tested: \([0-9a-f]\{40\}\) -->.*/\1/p' | head -n 1
}
