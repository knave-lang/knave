# Pull requests

**Every rule in this file binds each pull request and each push to one.** CI skips a draft pull request and runs on a ready one.

1. If the branch has no pull request, open one with `gh pr create --draft`.
2. You MAY push to a draft pull request at any time.
3. When the working commands pass and each CRAP forecast that this file requires passes, run `gh pr ready`.
4. Run `gh pr checks --watch --interval 60`.
5. When the head is otherwise ready to merge, test the mutants, as the section "When to test the mutants" says.

## Issues

**If a pull request fixes a GitHub issue, end its description with `Closes #<number>` for each fixed issue.** The merge closes each issue that a `Closes` line names.

**If a pull request addresses a GitHub issue only in part, name the issue in its description with `Part of #<number>`.** In the same description, state what the issue still needs.

## Release labels

**A merge to `main` releases nothing.** The project owner cuts a release with the Release workflow's `Run workflow` button on `main`.

**A release takes the newest commit of `main` since the latest release tag that passed both CI and the `macOS checks` workflow.** That commit need not be the head of `main`: other pull requests MAY merge before and during a release. To release another commit, put its hash in the button's `commit` input, or run `gh workflow run release.yml --ref main -f commit=<hash>`.

**The Release workflow refuses a commit in each of these cases:**

- CI did not pass on the commit.
- The `macOS checks` workflow did not pass on the commit.
- No push put the commit on `main` as its head, such as a commit of a pull request's branch.
- The commit is a release commit such as `Release v0.8.22`, on which CI skips every job. To retry a release whose crates never reached crates.io, name the commit that it released.
- The commit holds nothing that the last version on crates.io lacks. Either no commit follows that version, or the files differ from it only in the version number, as in a `Merge v0.8.22 into main` commit with nothing unreleased beneath it.

**Before the Release workflow commits, tags or publishes anything, it asks crates.io for each crate that `CRATES` names.** `CRATES` is in `.github/workflows/release.yml`. If crates.io knows no version of a crate, or gives no clear answer, the workflow stops. The check cannot see whether a crate has a trusted publisher.

**If a pull request adds a crate to `CRATES`, the project owner takes these steps before the next release:**

1. Publish an empty version 0.0.1 of the crate to crates.io by hand.
2. On crates.io, add a trusted publisher to the crate: the repository `knave-lang/knave`, the workflow `release.yml` and the environment `crates-io`.

**NEVER start a release between the merge of that pull request and the end of these steps.** Without the trusted publisher, the release pushes its tag and publishes its GitHub release. The release then fails to publish the crate.

**A second release waits until the first one ends, crates included.**

**The tag names the released commit plus one commit that changes only the version.** The release notes and the version number come from the pull requests up to the released commit. The next release takes the pull requests after it.

**The same push that creates the tag gives `main` the new version.** If the released commit is the head of `main`, the tagged commit becomes the head. Otherwise, a merge commit such as `Merge v0.8.22 into main` changes only the version on the head of `main`. If a pull request merges during the push, the workflow makes that commit again on the new head, up to five attempts in all. If no attempt succeeds, the release fails with no tag, and the project owner dispatches it again. If a push reports a failure and the workflow cannot read whether the tag landed, the release stops and names the released commit. The project owner then dispatches the release again with that hash in the `commit` input.

**The release takes the largest bump among the labels of the pull requests merged since the last version on crates.io.**

| Label | The change | Example |
| --- | --- | --- |
| none | breaks no program that compiled and ran | `v0.1.4` to `v0.1.5` |
| `release:minor` | before 1.0, makes a program that compiled and ran fail to compile or run | `v0.1.5` to `v0.2.0` |
| `release:major` | is the release that the project owner names as 1.0 | `v0.2.0` to `v1.0.0` |

**If a fix changes emitted Rust that rustc refused, leave the label off.** That fix is a patch.

**The behavior reviewer sets the release label for each head it reviews.** The behavior reviewer is the reviewer that judges what a head's change does. The design reviewer is the reviewer that judges a head's design.

- If the head's change takes `release:minor` by the table above, the behavior reviewer adds `release:minor`.
- Otherwise, the behavior reviewer removes `release:minor`.

**Each behavior review overwrites the release label that the last behavior review set.** The behavior reviewer NEVER applies `release:major`. The design reviewer NEVER adds or removes a release label.

## CI failures

**The `front-end instruction counts` job posts a comparison of instruction counts and counters.** The job also fails when a corpus program's `allocator.allocated_bytes`, `allocator.allocations` or `allocator.peak_live_bytes` rises more than 1% and no `Counters-Accepted:` trailer in a commit of the pull request names the program. The instruction counts leave out the allocator's own work, and the method text in the job's run summary, linked as `Every stage` from the counts comment, says what else they leave out, so those three counters are what show allocation growth. The job starts after the `front-end base counts` job and reads the base counts from it. The job's gate steps are `Check allocation growth`, `Check instruction growth` and `Check scaling`. If either job fails in another step, its tooling broke: treat the failure as a CI failure.

**No gate reads the `Since the accepted baseline` section of the counts comment and of the run summary.** The section compares the pull request with the commit that carries the `bench-baseline` tag. `Check allocation growth` and `Check instruction growth` compare with the base counts, and `Check scaling` reads no base counts.

**The job measures two commands on each corpus program, and gates each one as a program of its own.** `<program>` names the counts of `knave emit`. `<program>:lint` names the counts of `knave lint`. A trailer that names `<program>` accepts nothing for `<program>:lint`. A trailer that names `<program>:lint` accepts nothing for `<program>`.

**The `front-end base counts` job measures the base only when it finds no saved counts of the base commit.** It looks in this order:

1. The history in `refs/notes/bench`. The `Front-end instruction history` workflow saves the counts of each `main` commit there, except a release commit's.
2. The `front-end-counts-<tree>` artifact of the pull request that merged as the base commit. `<tree>` is the hash of the tree that the pull request's run measured, so the job finds the artifact only if the base commit has the same tree. The job takes no counts from a fork.

If the base commit is a release commit with no saved counts, the job looks for its parent's counts in the same way. The job refuses counts that another method measured. The counts comment says where the base counts come from.

**If the job fails on allocation growth, stop and report the programs and counters it names to the project owner.** NEVER add a `Counters-Accepted:` trailer before the project owner approves the rise.

**The job fails when a stage of a corpus program rises in instructions by more than 1% of the stage and by more than 0.01% of the program's total.** Both percentages are of the base counts. The second bound changes the result only for a stage smaller than 1% of its program: the job gates that stage as if it were 1% of the program. A rise that the job lets pass still shows in the full table of the run summary, and in the counts comment when it is one of the 20 largest changes. The job's message names each program, stage and percentage, one per line. The job also fails when the pull request's counts lack a stage or a whole program that the base counts measured, such as a corpus program that the pull request removes or renames. An `Instructions-Accepted: <program>` trailer in a commit of the pull request lets each program it names pass. The trailer accepts a rise, a removed stage and an unmeasured program. One trailer MAY list several programs. A `Counters-Accepted:` trailer accepts no instruction rise. An `Instructions-Accepted:` trailer accepts no counter rise.

**If the job fails on instruction growth, stop and report each line of its message to the project owner.** Only the project owner approves an `Instructions-Accepted:` trailer. NEVER add an `Instructions-Accepted:` trailer before the project owner approves the rise.

**The `Check scaling` step fails when the compiler's work grows faster than linear with the size of a program.** The step runs `cargo xtask scaling` with the compilers that the job already built. The command generates each program of `ScaledProgram` at sizes N, 2N and 4N, and prints how each count grows. A count is the instructions of a stage that holds at least 1% of the program at 4N, or the allocations or the allocated bytes of the whole run. The step fails in each of these cases:

- a count that `KnownSlowdown::ALL` does not list reaches the growth exponent 1.2
- a count that `KnownSlowdown::ALL` lists stays under 1.2
- a program no longer compiles, or `unbound_names`, which must be rejected, compiles
- `quadratic_source`, which grows quadratically by design, stays under 1.2 on every count

**If the step names a new slowdown, make the count grow linearly.** If you cannot, stop and report the step's message to the project owner. NEVER add an entry to `KnownSlowdown::ALL` before the project owner approves it.

**If the step names an entry of `KnownSlowdown::ALL` whose count stays under the limit, delete that entry.** Each entry names the rmap item that fixes its slowdown.

**To run the scaling tests before a pull request is ready, run `cargo xtask bench measure` on Linux, then `cargo xtask scaling`.** `cargo xtask scaling` measures the compilers that the last `cargo xtask bench measure` built, so run both again after each change to the compiler.

**The `footprint` job prints how much CPU, memory and disk the sessions of `knave` take, and does not fail on a target yet.** The job runs on each push to `main` except a release commit, and never on a pull request or in a merge group. It builds the compilers with `cargo xtask bench measure`, then runs `cargo xtask footprint`. The command prints each row of the Footprint targets table of `rfcs/0063-interpreter.md` with its target. A row that misses its target shows `missed`. The command rounds each amount up to one decimal, so a near miss never shows the same number as its target. The job fails only when a build or a measurement fails, such as when a command that it measures exits nonzero. The rmap item rm-3985 makes the job fail on a missed target.

**For the CPU of `check` and `test`, the command compares only with the 0.25 s of the target, and not with today's path.** Today's path costs about 1.1 s on GitHub's runner, so a cycle that meets the 0.25 s also costs less than today's path.

**To measure the footprint before a pull request is ready, run `cargo xtask bench measure` on Linux, then `cargo xtask footprint`.** `cargo xtask footprint` measures the compilers that the last `cargo xtask bench measure` built, so run both again after each change to the compiler. NEVER compare a local CPU time with one from CI: the two machines differ in speed.

**To read a program's counters, such as its `allocator.allocations`, read the job's comment on a ready pull request.** Before the pull request is ready, run `cargo xtask bench measure --save <file>` on Linux and read the program's line in `<file>`. Compare a local count only with another local count, and CI's only with CI's: the two environments give different counts for one tree.

**On a pull request, the `File sizes` and `Design rules` steps measure GitHub's test merge commit, which merges the pull request into its base branch.** The limits of the base branch therefore apply, even if the pull request is behind it. For these two steps, the merge base is the first parent of that commit: the commit of the base branch that GitHub merged. For the `Check coverage` step, the merge base is the commit of the base branch that the run's event names, which can be older.

**The `File sizes` and `Design rules` steps compare each subject over a limit with its count at the merge base.** A subject over a limit fails in each of these cases:

- its count rose since the merge base
- it was within the limit at the merge base
- it did not exist at the merge base

**If git detects that the pull request renamed a file, each subject of the file keeps its count from the merge base.** A moved file needs no trailer unless a count rose. Before you run a check locally, stage the new path with `git add`: git detects no rename to an untracked file. A subject that gets a new name, or that moves alone to another file, did not exist at the merge base. If a pull request moves or renames a folder, the folder at its new path did not exist at the merge base.

A `Rise-Accepted: <limit> <subject>` trailer in a commit of the pull request lets the subject pass. One trailer MAY list several subjects of one limit. The step's message names `<limit>` and gives the trailer line. If the step fails on a subject, stop and report the subject to the project owner. NEVER add a `Rise-Accepted:` trailer before the project owner approves the rise.

**CI compares each quality limit with its value at the merge base.** `AGENTS.md` defines a quality limit. A quality limit fails in each of these cases:

- it is a maximum that rose
- it is a minimum that fell
- the non-test code of `xtask/src/` no longer defines its constant, which includes a renamed constant
- the non-test code of `xtask/src/` defines its constant more than once, whether or not the merge base defines it

**CI finds a quality limit by the name of its constant and not by its file.** A quality limit that moves to another file of `xtask/src/` at the same value needs no trailer.

**Each of these checks compares every quality limit:**

| CI step | Command |
| --- | --- |
| `Design rules` | `cargo xtask design-rules` |
| `File sizes` | `cargo xtask file-sizes` |
| `Check coverage` | `cargo xtask coverage gate` |

**If a check refuses a repeated quality limit, define the limit once.** No trailer accepts a repeat.

A `Limit-Raised: <constant name>` trailer in a commit of the pull request lets every other refused change to a quality limit pass. One trailer MAY list several constant names. Only the project owner adds a `Limit-Raised:` trailer. If a check refuses any other change to a quality limit, restore the limit. If the change needs the looser limit, stop and report the refusal to the project owner. NEVER add a `Limit-Raised:` trailer.

**NEVER squash-merge a pull request whose `Rise-Accepted:` or `Limit-Raised:` trailer sits outside its last commit.** The squashed message keeps only the last commit's trailers, so the push run on `main` refuses the change.

**Run `git fetch origin` before `cargo xtask file-sizes`, `cargo xtask design-rules` or `cargo xtask prepush`.** Each of them measures against the merge base with `origin/main`.

**`cargo xtask prepush` can pass on a branch that is behind `main` while the `File sizes` or `Design rules` step fails.** `cargo xtask prepush` measures the branch with the limits of the branch, and CI measures the merge with `main`. If that happens, run these steps:

1. Run `git fetch origin`, then merge `origin/main` into the branch.
2. Run `cargo xtask prepush` again and do what its message says for each item it names.
3. Push.

**CI does not measure a pull request again when `main` moves after the run.** Nothing runs the two steps again before a merge, so two pull requests that each pass can break a limit together on `main`.

**Each `coverage (<shard>)` job runs `cargo xtask coverage shard <shard>` and ends after 25 minutes.** The `expand`, `check`, `emit` and `run` shards each run their stage's fixture test and its saved prelude test, and `emit` also runs the saved prelude test of the corpus. The `stages` shard runs each test of `tests/stages.rs` that no shard names, such as the `each_explanation_` tests. The `rest` shard runs the unit tests of every package and every other integration test target, such as `tests/cli/`. Each shard's log ends with its build time and the time of each test binary. `cargo xtask coverage shard --help` lists every shard. The `cargo (ubuntu-latest)` job checks the coverage of all shards together.

**If CI fails, run these steps:**

1. Check whether `main` fails the same check, as the next section says. If it does, stop and show the failing output to the project owner.
2. Reproduce the failure with the narrowest working command. If no working command reproduces the failure, read the cause from the CI log.
3. Fix the cause, push, and run `gh pr checks --watch --interval 60` again.

**NEVER reproduce a CI failure with a command that `AGENTS.md` bans locally.**

**If the `source-format` flake check fails, lay out each file it names with `cargo run --quiet -- fmt <file>`.** The check names each file by its Nix store path. Run the command on the same path in the repository.

**If the `lint-clean` flake check fails, run `cargo run --quiet -- lint <file>` on each file it names and clear each warning.** The check names each file by its Nix store path. Run the command on the same path in the repository.

**The `commit builds` job checks only the commits that no passing head of the pull request reaches.** A passing head is a head of the same pull request on which the job succeeded. The result of the run's other jobs does not matter. A job that failed, was cancelled, timed out or was skipped covers no commit. After a rewrite, the job checks each new commit. If the job cannot read the earlier runs, it checks every commit of the pull request. The job's log names each head that covers skipped commits. The log also counts the skipped and the checked commits.

**A passing head covers every commit it reaches, even after the base branch of the pull request changes.** The job then skips commits of the old base that it never checked.

**On each push to a pull request from a fork, the job can check every commit again.** GitHub can leave the pull request out of a fork's run. The job then finds no passing head.

**If the `commit builds` job fails, rewrite the commit that its error names:** a later fix commit leaves that commit broken.

**If the same failure survives three fixes, stop and show the failing output to the project owner.**

## The check on `main`

1. Run `gh run list --branch main --workflow CI --status completed --limit 5`.
2. Take the newest run whose conclusion is not `cancelled` and whose title is not a release subject such as `Release v0.8.22`: CI skips every job of a release commit. If no run qualifies, treat `main` as passing.
3. Run `gh run view <id> --json jobs --jq '.jobs[] | {name, conclusion}'` on that run.
4. If the job that failed on the pull request shows `failure` there, `main` fails the same check.

If the job is missing there or shows `skipped`, read the section "Repeated checks on `main`". If the job is `lint` or `coverage (rest)`, read that section too.

## Repeated checks on `main`

**If a pull request run already passed on the same tree, the run on `main` skips the Ubuntu checks.** The `push scope` job decides this. The run skips the checks when all of these conditions hold:

- The pushed commit is a merge commit of two parents.
- A CI run of the pull request tested a tree equal to the merge commit's tree.
- That run tested the head that the merge commit merged.
- That run ended in success.
- The pull request does not come from a fork.

**If a condition fails or the job cannot check it, the run on `main` runs every check.**

**A pull request run tests GitHub's test merge commit and not the head.** The `agreement` job records the tree of that commit as an artifact named `tested-tree-<tree>`. GitHub keeps the artifact for 30 days.

**A skipped check counts as passing on `main`.** The pull request run passed that check on the same tree. The log of the `push scope` job names that run. A skipped shard does not appear in the run on `main`.

**These jobs run on `main` in both cases:**

- `front-end instruction history`
- `footprint`
- `test build cache`
- `lint` and `coverage (rest)`, which save the build caches

**On a repeat, `lint` and `coverage (rest)` skip their check steps when their build cache is already saved.** Both jobs still show `success`. Otherwise, they run every step and save the cache.

**The `File sizes` and `Design rules` steps of `lint` run on `main` in both cases.**

## macOS checks

**The `macOS checks` workflow holds every check that runs on macOS.** CI runs none of them. The workflow runs at these times:

- once a day at 06:17 UTC, on the head of `main`
- on demand, when someone dispatches it
- before a release, when the person who cuts the release dispatches it on the head of `main`

**The workflow runs these jobs on macOS:**

- Each `cargo (macos-latest, <shards>)` job runs `cargo xtask test-shards <shards>` and ends after 25 minutes. The command runs the tests that `cargo xtask coverage shard <shard>` runs for each shard, without coverage. The four jobs together run every unit test and every integration test of the workspace. No shard runs a documentation test of a Rust crate.
- The `flake (macos-latest)` job runs `nix flake check` and ends after 30 minutes.

**If a new shard fits in an existing `cargo` job within 15 minutes, add the shard to that job and not to a new one.** GitHub can cancel a job that waits 15 minutes or more for a Mac, so each job added makes an incomplete run more likely.

**A bug that shows only on macOS can stay on `main` for up to a day.** The project owner accepted this delay.

**To start a run on the head of `main`, run `gh workflow run macos.yml --ref main`.** To check a pull request on macOS, give `--ref` its head branch.

**Before a release, start a run unless one already passed on the commit to release.** A run that passed still counts after `main` moves.

**If GitHub assigns no Mac to a job, the run tries that job again, up to three attempts in all.** The `macOS checks retry` workflow starts each new attempt. A new attempt also reruns each job that failed. The run's summary says which jobs never ran because GitHub assigned no Mac, apart from the jobs that failed on a Mac. If the third attempt gets no Mac either, the summary says so, and the run ends as failed.

**The `macOS checks` GitHub issue reports each failed check of a scheduled run.** The manager reads that issue. A failed scheduled run opens the issue and adds the run's link to it. The next scheduled run that passes closes the issue. A run that only got no Mac leaves the issue alone, and so does a run that someone dispatched.

## Probe binaries

**The `flake` job pushes the compiler of each ready pull request and each `main` commit except a release commit to the project's Cachix.** If a run on `main` skips the repeated checks, the pull request run already pushed the same binary. A pull request's binary holds the pull request merged into its base. A release commit changes only the version, so the block below takes a release's first parent as the base.

**If you probe a pull request's unedited code, download the binaries of the pull request and its base with this block:**

```sh
git fetch origin refs/pull/<number>/merge
merge=$(git rev-parse FETCH_HEAD)
base=$(git rev-parse "$merge^1")
[[ $(git log -1 --format=%s "$base") =~ ^Release\ v[0-9]+\.[0-9]+\.[0-9]+$ ]] && base=$(git rev-parse "$base^1")
merge_path=$(nix eval --raw "git+file://$PWD?rev=$merge#default")
base_path=$(nix eval --raw "git+file://$PWD?rev=$base#default")
nix-store --realise "$merge_path" "$base_path"
```

**Run each binary as `"$merge_path/bin/knave"` or `"$base_path/bin/knave"`.** Nix checks the signature of each download.

**If `nix-store --realise` reports `no substituter that can build it`, run `gh pr checks <number> --watch --interval 60`, then rerun the block.** If the second run reports the same error, stop and report the commit to the project owner. NEVER build a release binary to replace the download.

**A downloaded binary has no `counters` feature.** Read counters from the `front-end instruction counts` job.

### Without the substituter

**If `nix config show substituters` does not list `https://rslisp.cachix.org`, run this block in place of `nix eval` and `nix-store --realise`:**

```sh
cache=https://rslisp.cachix.org
for commit in "$merge" "$base"; do
  store_path=$(nix eval --raw "git+file://$PWD?rev=$commit#default")
  name=$(basename "$store_path")
  narinfo=$(curl --fail --silent --show-error "$cache/${name%%-*}.narinfo") || break
  nar=$(sed -n 's/^URL: //p' <<< "$narinfo")
  probe=$PWD/target/scratch/probe-$commit
  rm -rf "$probe"
  curl --fail --silent --show-error "$cache/$nar" | zstd --decompress | nix-store --restore "$probe"
  [ "sha256:$(nix-hash --type sha256 --base32 "$probe")" = "$(sed -n 's/^NarHash: //p' <<< "$narinfo")" ] ||
    echo "NarHash mismatch: $commit"
done
```

**This block checks the NarHash and no signature.** If the block prints `NarHash mismatch`, stop and report the commit to the project owner.

**If `curl` reports a 404, run `gh pr checks <number> --watch --interval 60`, then rerun the block.** If the second run reports a 404, stop and report the commit to the project owner. NEVER build a release binary to replace the download.

**Run each binary as `target/scratch/probe-<commit>/bin/.knave-wrapped` inside the dev shell:** `bin/knave` points at a store path that this block does not download.

## Debug binaries

**The `agreement` job uploads the debug `knave` of each ready pull request.** The artifact's name is `knave-debug-<head commit>`. GitHub keeps the artifact for three days.

**The binary holds the head merged with the base branch as of the CI run.** The binary lacks every commit that the base branch gained after the run started. The artifact's `base` file names the commit of the base branch that the binary holds.

**The binary runs only on Linux x86-64, in a dev shell of the same `flake.lock`.** The binary loads its C library from the Nix store paths of the CI run.

**If you probe a ready pull request with a debug `knave`, first run this block in the dev shell:**

```sh
pull_request=<number>
read -r fork head base < <(gh pr view "$pull_request" --json isCrossRepository,headRefOid,baseRefName --jq '"\(.isCrossRepository) \(.headRefOid) \(.baseRefName)"')
directory=target/ci-debug/$head
if [ -z "$head" ]; then echo "Pull request $pull_request not found"; false
elif [ "$fork" = true ]; then echo "Pull request $pull_request comes from a fork"; false
elif ! run=$(gh run list --commit "$head" --workflow CI --event pull_request --limit 1 --json databaseId --jq '.[0].databaseId') || [ -z "$run" ]; then echo "No CI run for $head"; false
elif ! rm -rf "$directory" || ! gh run download "$run" --name "knave-debug-$head" --dir "$directory"; then echo "Run $run has no debug knave for $head. Run status: $(gh run view "$run" --json status --jq .status)"; false
elif ! chmod +x "$directory/knave" || ! "$directory/knave" --version > /dev/null; then echo "The debug knave does not start on this machine"; false
elif ! git fetch --quiet origin "$base"; then echo "Cannot fetch $base from origin"; false
else
  git merge-base --is-ancestor FETCH_HEAD "$(cat "$directory/base")" || echo "Warning: the debug knave lacks commits that $base gained since the CI run"
  realpath "$directory/knave"
fi
```

**NEVER download the debug `knave` of a pull request from a fork.** A fork's run can upload any file under the artifact's name. The block refuses a pull request from a fork.

**Run each probe with the path that the block prints.**

**Run `knave run` and `knave build` on a copy of the program under `target/scratch/`.** Each command writes a `target/` directory beside the program.

**If the block warns that the binary lacks base commits, check whether a probe needs one.** If a probe does, build the compiler with `cargo build --bin knave`.

**If the `ci.yml` of a run's merge commit lacks the upload step, the run uploads no debug `knave`.** Check the merge commit of the pull request with `git fetch origin refs/pull/<number>/merge && git grep --quiet knave-debug FETCH_HEAD -- .github/workflows/ci.yml`.

**If the block reports no debug `knave` for an unfinished run and that check passes, wait for the run.** Run `gh pr checks <number> --watch --interval 60`, then rerun the block once.

**Otherwise, if the block or its rerun exits nonzero, build the compiler with `cargo build --bin knave`.** Probe `target/debug/knave`.

## Callgrind profiles

**The `front-end instruction counts` job uploads the merged pull request's profiles as the `callgrind-profiles` artifact.** GitHub keeps the artifact for seven days. The artifact holds no profiles of the base.

**If you need a ready pull request's profiles, NEVER run callgrind locally.** Download the profiles:

```sh
run=$(gh run list --branch <branch> --workflow CI --event pull_request --limit 1 --json databaseId --jq '.[0].databaseId')
gh run download "$run" --name callgrind-profiles --dir target/scratch/profiles
```

**Read a downloaded profile with `callgrind_annotate <profile>`.** The profiles of `knave lint` are in the `lint` directory of the artifact.

**If `gh run download` finds no artifact, run `gh pr checks <number> --watch --interval 60`, then rerun the block.** If the second run finds no artifact, stop and report the pull request to the project owner.

## Agent job slots

**The `Heavy tests`, `CRAP forecast` and `Pull request mutants` workflows together run at most 10 jobs at once.** GitHub runs at most 20 jobs at once for the account. These three workflows leave the other 10 to every other workflow, such as `CI` and `Release`. Every job of the three workflows counts, and each mutant shard is one job.

**A run can wait for the cap.** GitHub shows its waiting job as `pending`. The run starts by itself when its slot frees. NEVER cancel a waiting run or dispatch it again because it waits.

**The cap is 10 concurrency groups, `agent-job-slot-0` to `agent-job-slot-9`, that the three workflows share.** Each group runs one job at a time. The last digit of the run number picks the group of a job. The shards of one mutants run take consecutive groups. A job waits for its own group, even when another group is free.

**At most 100 jobs can wait in one group.** GitHub cancels a job that joins a full group. If GitHub cancels a run that no newer run replaced, dispatch the run again once. If GitHub cancels that run too, report the branch to the project owner.

**A run follows the workflow file of the branch it runs on.** If the branch's workflow file names no `agent-job-slot` group, merge `origin/main` before you dispatch.

**The tests in `xtask/src/agent_job_slots.rs` fail when a job of the three workflows breaks the cap.**

## CRAP forecast

**The CRAP forecast predicts which of the branch's changed functions fail CI's CRAP gate.** The `CRAP forecast` workflow runs the forecast on GitHub's runners. NEVER run the forecast locally.

**If a pull request changes no `.rs` file, it needs no CRAP forecast before `gh pr ready`.** Check with `git diff --name-only origin/main...HEAD`.

**If a pull request changes a `.rs` file, dispatch the workflow at these times:**

- once before `gh pr ready`
- after each push that holds a commit that adds or changes a function
- after each push that answers a verdict that named a function

**NEVER dispatch the workflow on any other push.**

**The workflow forecasts the head of the branch on GitHub, so push before you dispatch.** A newer run on the same branch cancels the older run.

**To get the forecast, follow these steps:**

1. Dispatch the workflow on the branch:

   ```sh
   gh workflow run crap-forecast.yml --ref "$(git branch --show-current)"
   ```

   If a test outside the forecast's selection covers a changed function, add `-f also='<cargo test arguments>'`, such as `-f also='--test stages emit_fixtures'`. For several sets of arguments, put one set per line, such as `-f also="$(printf '%s\n' '--test stages emit_fixtures' '--lib emit::')"`.

2. Read the run's ID from the end of the run URL that `gh workflow run` prints.
3. Run `gh run watch <run id> --interval 60 --exit-status` as a background shell command. The command exits when the run ends. It exits nonzero when the forecast fails or stops, and steps 4 to 6 still apply.
4. Download the forecast with `gh run download <run id> --name crap-forecast --dir target/scratch/crap-forecast-<run id>`.
5. Read `verdict.txt` in that directory. If `verdict.txt` is missing, the forecast stopped before its verdict. `output.txt` beside it names the commit the forecast judged and each test run it ran, then holds the forecast's output. The run's summary page shows both files.
6. If the verdict names a function, do what its line says.

**Make no other GitHub call until `gh run watch` exits:** the watch spends the budget of one call a minute.

**If `gh workflow run` fails with an HTTP 404 or 422 naming the workflow, merge `origin/main`, push, and dispatch again.**

**If `gh workflow run` prints no run URL, find the run's ID with `gh run list --workflow crap-forecast.yml --branch <branch> --limit 1 --json databaseId --jq '.[0].databaseId'`.** If the command prints nothing, rerun it after 60 seconds, at most six times. If the sixth run prints nothing, report the branch to the project owner.

**If `gh run watch` reports the run cancelled, a newer run on the branch replaced it.** Find the newer run with `gh run list --workflow crap-forecast.yml --branch <branch> --limit 1 --json databaseId --jq '.[0].databaseId'`, then watch it from step 3. If the newest run is the cancelled run, follow the Agent job slots section.

**If the forecast stopped before its verdict, read why at the end of `output.txt`.** If `output.txt` does not say why, read the failure with `gh run view <run id> --log-failed`. The forecast stops in each of these cases:

- A selected test failed, or the coverage tool failed.
- The forecast ran longer than its 40-minute limit.

**If the download finds no `crap-forecast` artifact, read the failure with `gh run view <run id> --log-failed`.**

**If the workflow refused the default branch, dispatch it on the pull request's head branch.**

## Heavy tests

**The `Heavy tests` workflow runs a heavy test run on GitHub's runners.** `AGENTS.md` defines a heavy test run. The workflow runs on a draft pull request and a ready one.

**The workflow tests the head of the branch on GitHub, so push before you dispatch.** A newer run with the same branch, target, filter and glob cancels the older run.

**Dispatch one run per filter.** NEVER build filters in a shell loop.

### When to request a heavy test run

**CI on a ready pull request runs every heavy test, on the head merged with the base branch.** This table names the CI job that gives the answer of each heavy test run:

| Heavy test run | CI job |
| --- | --- |
| `filter=check_fixtures` | `coverage (check)` |
| `filter=run_fixtures` | `coverage (run)` |
| `filter=emit_fixtures` | `coverage (emit)` |
| `filter=each_explanation_` | `coverage (stages)` |
| `target=cli` | `coverage (rest)` |
| any other filter, or none | each `coverage` job that runs a test that the filter selects |

**On a ready pull request, read the CI job and NEVER dispatch the heavy test run.** The one exception is a run whose new snapshots you will commit. For that run, follow the steps of the section "Snapshots from a run". If you can name the fixtures whose snapshots change, update their snapshots locally instead.

**If a ready pull request conflicts with its base branch, GitHub starts no CI run.** Merge `origin/main` and push. NEVER dispatch heavy tests in place of CI.

**If the pull request is a draft or does not exist yet, dispatch a heavy test run when both of these conditions hold:**

- The test table of `AGENTS.md` names the run for your change, or you need the run's new snapshots.
- You know of no other edit or merge to push before you read the result.

**After a later push to that branch, dispatch a filter again only in these cases:**

- The filter's last run failed on more than new snapshots that you accepted.
- The section "Snapshots from a run" tells you to dispatch again.
- The test table of `AGENTS.md` names the filter for an edit in that push.

**A merge of `origin/main` that needs no conflict resolution is no reason to dispatch a filter again.** CI tests the merged code when the pull request is ready.

### Run a heavy test run

**A run's title is `Heavy tests target=<target> filter=<filter> glob=<glob> on <branch>`.** An input you leave out stays empty in the title, such as `filter= glob=`.

**To run a heavy test run, follow these steps:**

1. Dispatch the workflow on the branch with the test's filter:

   ```sh
   gh workflow run heavy-tests.yml --ref "$(git branch --show-current)" -f filter=<filter>
   ```

   To run every test of `tests/cli/`, dispatch `-f target=cli` with no filter. To narrow the fixtures, add `-f glob='<INSTA_GLOB_FILTER>'`, such as `-f glob='**/vector_*.knv'`.

2. Read the run's ID from the end of the run URL that `gh workflow run` prints.
3. Run `gh run watch <run id> --interval 60 --exit-status` as a background shell command. The command exits when the run ends. It exits nonzero when a test fails, and steps 4 to 6 still apply.
4. Download the results with `gh run download <run id> --name heavy-tests --dir target/scratch/heavy-tests-<run id>`.
5. Read `output.txt` in that directory. Its first lines name the commit, the test command and the glob. The rest holds the test output, with a diff for each snapshot that changed.
6. If `pending.txt` lists a snapshot, take the snapshots back as the next section says.

**Make no other GitHub call until `gh run watch` exits:** the watch spends the budget of one call a minute.

**A run fails when its filter selects no test, or when its glob keeps no fixture of a stage the filter selects.** `output.txt` says which. With a glob, `output.txt` says how many fixtures the glob kept in each stage. Fix the filter or the glob, and dispatch again.

**If `gh workflow run` fails with an HTTP 404 or 422 naming the workflow, merge `origin/main`, push, and dispatch again.**

**To find a run by its inputs, run `gh run list --workflow heavy-tests.yml --branch <branch> --limit 20 --json databaseId,displayTitle --jq '[.[] | select(.displayTitle == "<title>")][0].databaseId'`.** Write the run's title in place of `<title>`.

**If `gh workflow run` prints no run URL, find the run by its inputs.** If the command prints nothing, rerun it after 60 seconds, at most six times. If the sixth run prints nothing, report the branch to the project owner.

**If `gh run watch` reports the run cancelled, a newer run with the same target, filter and glob replaced it.** Find the newer run by its inputs, then watch it from step 3. If the newest run is the cancelled run, follow the Agent job slots section.

**If the download finds no `heavy-tests` artifact, read the failure with `gh run view <run id> --log-failed`.**

### Snapshots from a run

**A run writes a `.snap.new` file for each snapshot that changed or is new.** The artifact holds each file at its repository path under `tests/`, and `pending.txt` lists them.

1. Check that the `commit:` line of `output.txt` names the commit that `git rev-parse HEAD` prints. If it names another commit, push and dispatch again.
2. Read each `.snap.new` file whole, and its diff in `output.txt`.
3. If a snapshot is wrong, fix the cause, push, and dispatch again.
4. Delete every pending snapshot already in `tests/` with `find tests -name '*.snap.new' -delete`.
5. Copy the run's snapshots into the repository with `cp -r target/scratch/heavy-tests-<run id>/tests/. tests/`.
6. Run `cargo insta accept`.
7. Commit the accepted snapshots.

## Mutants

**Run the hand-written mutants of a pull request with the `Pull request mutants` workflow.** The workflow tests each mutant on GitHub's runners and reports a verdict for each.

### Which mutants to write

**If the pull request adds more than 20 new conditions and match arms, pick 20 in this order:**

1. those that decide whether the compiler accepts or refuses a program
2. those that decide what Rust the compiler emits
3. those that decide what a diagnostic says
4. every other one

**Within one group of that order, take one from each function before you take a second from any function.**

**After the first run, NEVER swap a mutant that you picked for another.** If a fix adds conditions or match arms, add their mutants in the same order until the pull request has 20. Write no mutant for the others. Test each of the others as the Tests section of `AGENTS.md` says.

**A mutant counts once, even if you rewrite it or dispatch it again.** If a fix deletes the condition or the match arm of a mutant, that mutant needs no further verdict. Leave it out of later manifests. It still counts toward the 20.

### When to test the mutants

**Dispatch the pull request's whole manifest once, on the head that is otherwise ready to merge.** A head is otherwise ready to merge when all of these conditions hold:

- The pull request is ready and does not conflict with its base branch.
- Every CI check passes.
- The last CRAP forecast that this file requires passes.
- Every finding of each finished review is fixed or answered. If no review has finished, this condition holds.
- You know of no other edit to push.

**If the pull request adds no condition and no match arm, it has no mutants and needs no run.**

**NEVER dispatch the manifest before those conditions hold.** NEVER merge a pull request before each of its mutants has a verdict from a run after the last fix that changed the mutant, and you have acted on that verdict.

**After that run, dispatch a manifest that holds only the mutants in this list:**

- each mutant that a fix changes
- each mutant that the verdict table says to rewrite or dispatch again
- each mutant that has no verdict

**A fix changes a mutant in each of these cases:**

- The fix adds the condition or the match arm that the mutant tests.
- The fix edits the function that holds the mutant's `old` text.
- The fix adds a test to catch the mutant.
- The fix edits or deletes a test that caught the mutant.

**Before you dispatch that manifest, wait until the head is otherwise ready to merge.**

**A merge of `origin/main` or a rebase changes a mutant only where you resolve a conflict in the mutant's function or its tests.** Treat that resolution as a fix. The `Nightly mutants` workflow tests the mutants of the merged code.

**If you push a fix while a mutants run is unfinished, leave the run going.** Its verdicts hold for every mutant that the fix does not change.

### Run a manifest

**A manifest is a JSON array with one object per mutant.** Each object has these fields:

| Field | Value |
| --- | --- |
| `name` | A name that tells the mutant apart in the results, with no tab or newline |
| `file` | The path of a tracked file outside `.github/`, written from the repository root with no `./` or `..` |
| `old` | Text that occurs exactly once in `file` at the tested commit |
| `new` | The text that replaces `old` |
| `tests` | A list of test sets, each a non-empty list of `cargo test` arguments with no tab or newline |

**The workflow runs the test sets of a mutant in order and stops at the first set that fails.** Leading `NAME=value` items of a test set become environment variables, such as `INSTA_GLOB_FILTER=**/<fixture file name>`.

```json
[{"name": "a hidden definition is a candidate", "file": "src/lint/definition_reach.rs", "old": "!item.hidden && ", "new": "", "tests": [["--test", "stages", "lint_fixtures"], ["--lib", "lint::"]]}]
```

**Dispatch the workflow on the pull request's head branch, NEVER on `main`.** `main`'s jobs restore the build cache of a run on `main`. The `plan` job refuses any other branch. If the head branch was cut before the workflow reached `main`, rebase the branch onto `main` first.

**To run a manifest, follow these steps:**

1. Dispatch the workflow on the pull request's head commit with a tag that no other run uses:

   ```sh
   branch=$(gh pr view <number> --json headRefName --jq .headRefName)
   commit=$(gh pr view <number> --json headRefOid --jq .headRefOid)
   tag=mutants-$(date +%s)
   gh workflow run pr-mutants.yml --ref "$branch" -f pull_request=<number> -f commit="$commit" -f tag="$tag" -f mutants="$(gzip -c <manifest> | base64 -w0)"
   ```

2. Find the run's ID with `gh run list --workflow pr-mutants.yml --limit 20 --json databaseId,displayTitle --jq ".[] | select(.displayTitle | endswith(\" $tag\")) | .databaseId"`. If the command prints nothing, rerun it after 60 seconds, at most six times. If the sixth run prints nothing, report the tag to the project owner.
3. Run `gh run watch <run id> --interval 60 --exit-status` as a background shell command. The command exits when the run ends.
4. Download the results with `gh run download <run id> --name mutant-results --dir target/scratch/mutants-<run id>`.
5. Read `summary.md` in that directory. It names each mutant's verdict and log file.

**If `gh workflow run` refuses the manifest as too large, split the manifest and dispatch each part with its own tag.**

**If the download finds no `mutant-results` artifact, read the failure with `gh run view <run id> --log-failed`.** The `plan` job fails in each of these cases:

- The run is on the default branch, or the workflow cannot tell the default branch.
- The pull request's head branch is the default branch.
- The run is on any ref but the pull request's head branch.
- The commit is not a full SHA of a commit of the pull request.
- The pull request comes from a fork.
- `test-seconds` is less than 1.
- The manifest is not a gzip compressed, base64 encoded JSON array.
- The manifest is empty, or an entry breaks the manifest format.
- The manifest holds more than 20 mutants.

**If GitHub cancelled the run or a shard, follow the Agent job slots section.**

**The run fails when a mutant is missed, unapplied or invalid, or when a shard does not finish.** Act on each verdict:

| Verdict | Meaning | Action |
| --- | --- | --- |
| `caught` | A test set failed | None |
| `missed` | Every test set passed | Add a test that fails on the mutant, or show that the mutant does not change behavior |
| `timeout` | A test set ran longer than `test-seconds`, 300 by default, or its build ran longer than 25 minutes | Read the log. If the tests hang on the mutant, count the mutant as caught. Otherwise, dispatch the mutant again with a larger `test-seconds`. |
| `unviable` | The code does not compile with the mutant | Rewrite the mutant so that it compiles |
| `invalid` | A test set fails without the mutant, or `cargo test` refused it without a compile error | Fix the test set and dispatch the mutant again |
| `unapplied` | The entry cannot become a change to its file | Fix the entry as its verdict says and dispatch it again |

## Nightly mutants backfill

**The `Nightly mutants` workflow tests the mutants of one range of `main` per run.** A scheduled run starts at the last tested commit that the `Nightly mutants` issue records. It moves that record when every shard finishes. If a shard does not finish, the run still writes its findings. It lists that shard's untested mutants as not finished. If a scheduled run's range is over the shard budget, the run tests only the oldest commits that fit. It then moves the record to the last of them, and the next run tests the rest. If the range's first commit alone is over the budget, the plan fails and names that commit.

**A backfill slice is a run with an explicit range.** It leaves the `Nightly mutants` issue alone. It adds one comment to the `Mutants backfill` issue, with these parts:

- its range
- its verdict counts
- each mutant that no test caught

**To test a slice, dispatch the workflow on `main` with the slice's first and last commits:**

```sh
gh workflow run mutation.yml --ref main -f base=<commit before the slice> -f head=<last commit of the slice>
```

**To check a plan without testing it, add `-f plan_only=true` to the dispatch.** The run plans the range and its shards, then stops. Without a base, it plans the nightly range up to the head of the ref.

**Dispatch one slice at a time, and dispatch the next after the run ends.** The workflow runs one range at a time, and a newer pending run replaces an older pending one. The scheduled run at 03:00 UTC waits in the same queue. Whichever of a pending slice and the night's run joins the queue later cancels the other.

**Size each slice as about one day of commits on `main`.** A larger slice can hold more mutants than the shards finish.

**The `Nightly mutants` issue lists each day that a scheduled run skipped.** Each item gives the command that tests its day as a slice. Check a day's box once its slice has run.

**If the planner refuses a slice as over budget, split the slice in two at a middle commit.** Dispatch each half as its own slice. A refused slice of one commit cannot be split, so it stays untested.

**If a slice's comment says some shards did not finish, dispatch the slice again.** Then check every box of the earlier comment of that slice: the rerun's comment supersedes it.
