# Usage: measure.sh <project directory> <project name> <baseline|threads|processes|whole>. Times `knave test`, then the prototype, on this machine.
here=$(cd "$(dirname "$0")" && pwd); cd "$1"; p=$2; mode=$3
export GITHUB_WORKFLOW=Knave CARGO_TARGET_DIR=$HOME/measure-target; w=$HOME/measure; mkdir -p $w/crate/src $w/shim
stamp() { python3 -u -c 'import sys,time
t=time.time()
for l in sys.stdin: print("%.3f %s"%(time.time()-t,l),end="")'; }
nproc; uptime; real=$(command -v knave)
time knave build
filter=; [ $mode = baseline ] || filter="--filter no-such-test"
time knave test $filter 2>&1 | stamp > $w/base.log; grep -E "running [0-9]+ tests|passed, | FAIL " $w/base.log; uptime
[ $mode = baseline ] && { python3 $here/durations.py $w/base.log; exit; }
r=target/knave/$p/test_runner; cp $r/Cargo.* $w/crate/
python3 $here/patch.py $r/src/main.rs $here/runtime.rs $w/crate/src/main.rs
name=$(sed -n 's/^name = "\(.*-tests-.*\)"/\1/p' $w/crate/Cargo.toml)
(cd $w/crate && time cargo rustc --message-format=json --test $name -- --cap-lints allow > $w/cargo.json)
cp "$(python3 -c 'import json,sys
for l in open(sys.argv[1]):
    e=json.loads(l).get("executable")
    if e: print(e)' $w/cargo.json | tail -1)" $w/$p-tests || exit 1
cat > $w/shim/knave <<SHIM
#!/bin/sh
err=\$(mktemp); $real "\$@" 2>\$err; code=\$?
grep -q "Text file busy" \$err && { code=0; echo busy >> $w/busy; }
cat \$err >&2; rm \$err; exit \$code
SHIM
chmod +x $w/shim/knave; export PATH=$w/shim:$PATH
threads() { start=$(date +%s.%N); PROTO_JOBS=$1 $w/$p-tests > $w/t$1.txt 2>/dev/null; echo "THREADS $1: $(grep SUMMARY $w/t$1.txt)  $(uptime | sed 's/.*load/load/')"; grep '^RESULT' $w/t$1.txt | grep -v ' ok$' | cut -c1-300 | head -40; }
pool() { echo "PROCESSES $*"; n=$1; shift; python3 $here/pool.py $w/$p-tests $n $w/p.json show=40 "$@"; }
[ $mode = whole ] || export KOGWORKS_SKIP_CONVERGENCE=1
case $mode in
  threads) threads 1; for round in 1 2; do threads 2; threads 4; threads 8; done
    for seed in 1 2 3 4 5; do export PROTO_SHUFFLE=$seed; threads 4; done;;
  processes) pool 1; for round in 1 2; do pool 2; pool 4; pool 8; done
    for seed in 1 2 3 4 5; do pool 4 shuffle=$seed; done;;
  whole) threads 4; pool 4;;
esac
[ -f $w/busy ] && echo "text file busy: $(wc -l < $w/busy)"; true
