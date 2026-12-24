# Prototype of parallel `knave test` (rm-5b0e)

Throwaway. Not for `main`.

- `patch.py` replaces the runner functions of a generated test program with those of `runtime.rs`, which run tests on threads or as a worker process.
- `pool.py` hands tests to worker processes, keeps each test's output apart, and can take slots from a machine-wide pool of lock files.
- `measure.sh` times a project today and with the prototype. `.github/workflows/parallel-tests-research.yml` ran it on 4-core runners: runs 51525660273 (baselines) and 51528503161.
