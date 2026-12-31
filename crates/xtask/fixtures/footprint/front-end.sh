#!/bin/sh

work() {
  step=0
  while [ "$step" -lt "$1" ]; do step=$((step + 1)); done
}

[ "$1" = --counters ] && counting=1 && shift

case "$1 $2" in
  "check "*)
    sleep 0.05
    [ -z "$counting" ] || echo '{"allocator.peak_live_bytes":2400000,"expand.lowered_forms":3}' >&2
    ;;
  "test "*) work 1000 ;;
  "run "*) mkdir -p target && printf '12345' > target/program ;;
  "eval "* | "task "*) ;;
  "interpret vectors.knv")
    echo 'error[L0607]: the interpreter has no native `vec`' >&2
    exit 1
    ;;
  "interpret hello.knv") ;;
  "interpret "*) work 100000 ;;
  "build hello.knv") printf '#!/bin/sh\n' > "$4" && chmod +x "$4" ;;
  "build "*) printf '#!/bin/sh\nstep=0\nwhile [ "$step" -lt 10000 ]; do step=$((step + 1)); done\n' > "$4" && chmod +x "$4" ;;
  *) echo "unknown command $1" >&2 && exit 2 ;;
esac
