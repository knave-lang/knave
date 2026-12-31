# RFC 0115: The logic of the workflows is Rust

**Status:** Proposed
**Date:** 2026-12-31

## Problem

`.github/` holds 42 shell scripts of 2,311 lines, and 1,153 of those lines test the others. Three more scripts of 117 lines stand in for `gh`, `nix` and `curl` in the tests. The workflow files hold 28 more `run` blocks of two lines or more. These scripts choose the commit to release, decide which checks CI skips and judge mutants. They have no types, no coverage and no complexity limit. The scripts of `bench/`, `install/` and `mutation/`, and `ci/repeated-checks.sh`, have no test at all.

The logic must become Rust without a longer wait for a pull request's checks. Nine jobs that run a script or a longer block build no Rust today and take 3 to 12 seconds: `push scope`, `release check`, `report`, `request retry` and `retry` of the macOS checks, `plan` and `report` of the mutants, `comment` of the fresh seeds, and `github-release`.

## Measurements

### What a build costs

Three runs on GitHub's `ubuntu-latest` runners timed the build of `xtask` and of a prototype crate `workflow`. The prototype depends on `clap` and `serde_json` alone and holds the decision of `repeated-checks.sh` with four tests.

| Where | `xtask` | `workflow` |
| --- | --- | --- |
| A job with the dev shell and a build cache | 24 to 39 s | 5 to 10 s |
| A job with the dev shell and no build cache | 75, 105 and 113 s | 27, 35 and 37 s |
| A job with the runner's own Rust and no Nix, dependencies unoptimized | 18, 36 and 51 s | 7, 19 and 26 s |
| The binary restored from the Actions cache | not measured | 1 and 2 s |

- The first row leaves out the first run, where the prototype used a feature of `clap` that no build cache holds. That took 9 to 14 s, so the crate must use the features that `xtask` uses.
- The second row builds the dependencies at `opt-level = 2`, as the `dev` profile does.
- The third row builds `xtask` after `workflow` in the same job, so its first use of the toolchain is already paid for.
- The dev shell itself takes 28 to 71 s with a build cache, and 26 to 35 s without one.
- `xtask` is slow because it compiles `knave-expand`, `knave-agree` and `syn`.
- The real crate will hold more code than the prototype. Expect a few seconds more for a build, and the same time for a restore.

The runs are [52963878686](https://github.com/knave-lang/knave/actions/runs/52963878686), [52965480807](https://github.com/knave-lang/knave/actions/runs/52965480807) and [52967374862](https://github.com/knave-lang/knave/actions/runs/52967374862). The commits `499127b61`, `4779f2829` and `cdf2dd60b` hold the prototype and the workflow that timed it. The table of the last row has two samples, because the third job still waited for a runner.

### Which jobs a pull request waits for

In 12 successful CI runs of pull requests, `cargo (ubuntu-latest)` ended last in 10 and `front-end instruction counts` in 2. The table gives how long before `cargo (ubuntu-latest)` each other job that runs a script ended.

| Job | Median time | Ended before the gate by, at least |
| --- | --- | --- |
| `commit builds` | 130 s | 572 s |
| `packaged install` | 336 s | 261 s |
| `agreement` | 304 s | 115 s |
| `flake` | 389 s | 322 s |
| `front-end base counts`, then `front-end instruction counts` | 76 s, then 464 s | ended 68 s after the gate in one run |

So no second may be added to the two instruction count jobs, to `coverage (rest)`, which the gate waits for, or to the gate.

## Options

### Everything in the `xtask` crate

Each script becomes a `cargo xtask` command. A job that builds no Rust today builds `xtask` first.

```yaml
- uses: ./.github/actions/dev-shell
  with:
    build-cache: check
- run: nix develop .#ci -c cargo xtask repeated-checks
```

- One crate and one command.
- Each of the nine short jobs takes about a minute longer, or 18 to 51 s longer with the runner's own Rust.
- The `Pull request mutants` workflow pays it in `plan` and again in `report`, while an agent waits.

### A small crate `workflow`, which `xtask` also uses

A crate `workflow` holds the decisions. It depends on `clap` and `serde_json` alone. Its library has one `WorkflowCommand`, with two ways in:

- **`cargo xtask workflow <command>`** in a job that builds `xtask` anyway, and on a developer's machine.
- **The `workflow` binary** in every other job. The action `.github/actions/workflow` restores the binary, or builds it with the runner's own Rust, and puts it on `PATH`.

```yaml
- uses: ./.github/actions/workflow
- run: workflow repeated-checks
```

- A short job takes 1 to 2 s longer, or 7 to 26 s longer in the first run after the crate changes.
- The release job no longer builds `xtask`, which saves more than a minute.
- The workspace has one more crate, and a command has two ways in.

### Keep the shell, and add tests and `shellcheck`

- No job changes.
- The logic stays outside the coverage gate and the design rules.
- The stand-ins for `gh`, `nix` and `curl` grow with each script.

## Recommendation

**Take the small crate `workflow`.** It is the only option that gives the logic types and tests and keeps the short jobs short.

### The rule

**A workflow step starts programs, and Rust decides.** Three questions, in this order, settle each script and each `run` block:

1. **Delete it** if nothing uses it, or if a workflow expression gives the same answer.
2. **Keep it** if it is a plain list of commands. A plain list has no condition, loop, function, pipe or arithmetic, and it runs none of `jq`, `sed`, `awk`, `grep`, `perl` and `curl`.
3. **Move it** otherwise.

No script passes question 2, so `.github/` ends with no `.sh` file.

**A moved decision goes to `cargo xtask bench` if it reads or writes instruction counts. Every other one goes to the crate `workflow`.**

### Each script

| Script in `.github/` | Verdict | Replacement |
| --- | --- | --- |
| `bench/push-notes.sh` | moves | `cargo xtask bench push-notes` |
| `bench/recall-base-counts.sh` | moves | `cargo xtask bench base-counts` |
| `bot/configure-identity.sh` | deleted | `BotIdentity` gives the name and the email to each `git` command that commits |
| `ci/choose-commits.sh` | moves | `workflow choose-commits` |
| `ci/repeated-checks.sh` | moves | `workflow repeated-checks` |
| `ci/test.sh` | deleted | unit tests of `CommitChoice` |
| `install/packaged-install.sh` | moves | `workflow packaged-install` |
| `issues/issue.sh` | moves | the type `TrackingIssue` |
| `macos/attempt.sh` | moves | the type `MacosAttempt` |
| `macos/report.sh` | moves | `workflow macos report` |
| `macos/request-retry.sh` | moves | `workflow macos request-retry` |
| `macos/retry.sh` | moves | `workflow macos retry` |
| `macos/start-command.sh` | moves | a constant of `MacosAttempt` |
| `macos/test.sh` | deleted | unit tests of the macOS types |
| `mutation/plan-manifest.sh` | moves | `workflow mutants plan` |
| `mutation/test-patches.sh`, `mutation/test-runs.sh` | move | `workflow mutants test` |
| `mutation/report-patches.sh` | moves | `workflow mutants report` |
| `release/choose-commit.sh` | moves | `workflow release choose-commit` |
| `release/passing-runs.sh`, `release/unpublished-changes.sh` | move | the types `RequiredChecks` and `VersionTree` |
| `release/crates-io.sh`, `release/require-known-crates.sh` | move | `workflow release require-crates` |
| `release/cut-release.sh`, `release/version-tree.sh` | move | `workflow release cut` |
| `release/list-pull-requests.sh` | moves | `workflow release collect-pull-requests` |
| `release/push-release.sh` | moves | `workflow release push` |
| `release/refuse.sh` | deleted | `WorkflowFailure` |
| `release/release-subject.sh` | moves | the type `ReleaseSubject` |
| `release/report-release.sh` | deleted | a workflow expression, below |
| `release/test.sh`, `release/testing/repository.sh`, `release/testing/run-part.sh`, the 7 files of `release/tests/` | deleted | unit tests of the release types |
| `testing/expectations.sh`, `testing/sandbox.sh`, and the stand-ins `testing/curl`, `testing/gh`, `testing/nix` | deleted | the recorded types, below |

**A workflow expression replaces `report-release.sh` and the whole `release check` job.** Its two readers take this value, the first as a job output and the second in its `if`:

```yaml
release: ${{ startsWith(github.event.head_commit.message, 'Release v') && github.event.head_commit.author.name == 'github-actions[bot]' }}
```

Every commit whose subject starts with `Release v` in the repository's fetched history, 205 of them, is a release by that author.

### Each `run` block of two lines or more

| Workflow and job | Step | Lines | Verdict | Replacement |
| --- | --- | --- | --- | --- |
| `agree-fresh`, `fresh-seeds` | Read the findings already reported | 3 | moves | `cargo xtask workflow fresh-seeds reported` |
| `agree-fresh`, `fresh-seeds` | Run and reduce fresh seeds | 4 | moves | `cargo xtask agree --fresh-run <number>` |
| `agree-fresh`, `comment` | Post the reduced findings | 5 | moves | `workflow fresh-seeds comment` |
| `bench-history` | Fetch the history and the accepted baseline | 11 | moves | `cargo xtask bench fetch-history` |
| `bench-history` | Record the counts of this commit | 2 | stays | a plain list |
| `bench-history` | Recall the accepted baseline | 11 | moves | `cargo xtask bench accepted-baseline` |
| `bench-history` | Record the counts of the accepted baseline | 2 | stays | a plain list |
| `ci`, `agreement` | Record which base commit the compiler holds | 3 | moves | `cargo xtask workflow record-tested-code` |
| `ci`, `agreement` | Record which tree the run tests | 2 | moves | the same command |
| `ci`, `commit-builds` | Check each chosen commit | 5 | moves | `workflow check-commits` |
| `ci`, `bench` | Refuse a failed need | 2 | stays | a plain list |
| `ci`, `bench` | Fetch the history and the accepted baseline | 2 | moves | `cargo xtask bench fetch-history` |
| `ci`, `bench` | Recall the accepted baseline | 10 | moves | `cargo xtask bench accepted-baseline` |
| `ci`, `bench` | Read the programs whose rises are accepted | 7 | deleted | each `bench` command reads its trailers with `Git::trailers_since` |
| `ci`, `bench` | Compare | 34 | moves | `cargo xtask bench report` |
| `ci`, `bench` | Post the report on the pull request | 8 | moves | `cargo xtask bench post-report` |
| `ci`, `bench` | Check allocation growth, Check instruction growth | 2 each | stay, as one line each | the trailers no longer come as arguments |
| `heavy-tests` | Build the tests | 7 | moves | `workflow heavy-tests build` |
| `heavy-tests` | Run the tests | 6 | moves | `workflow heavy-tests run` |
| `heavy-tests` | Collect the new snapshots | 18 | moves | `workflow heavy-tests collect` |
| `new-tests` | both blocks | 8 and 21 | deleted | rm-0d18 removes the workflow |
| `release`, `release` | Find the latest version on crates.io | 19 | moves | `workflow release find-versions` |
| `release`, `release` | Commit and tag the release | 5 | moves | `workflow release cut` |
| `release`, `github-release` | Publish the GitHub release | 5 | moves | `workflow release publish-notes` |
| `release`, `crates` | Verify the crates before the token is issued | 10 | moves | `workflow release verify-crates` |
| `release`, `crates` | Publish the crates to crates.io | 16 | moves | `workflow release publish-crates` |

A block of one line that breaks question 2 moves with the block beside it. The one such line today is `Fetch the history` in `front-end base counts`.

### The types

| Type | What it holds |
| --- | --- |
| `GitHub`, a trait | reads every page of a GitHub answer as JSON, and writes issues, comments, runs and releases. `GhProgram` runs `gh` |
| `CratesIo`, a trait | tells whether crates.io knows a crate or a version. `CurlProgram` runs `curl` |
| `JobOutputs`, `StepSummary` | write to the files that GitHub names |
| `RepeatedChecks`, `CommitChoice`, `CommitBuilds`, `TestedCode` | the decisions of `ci.yml` |
| `PackagedInstall` | unpacks the crates, installs them and refuses a warning |
| `MacosAttempt`, `MacosReport`, `TrackingIssue` | the results of the Mac jobs, their report and the issue that keeps it |
| `MutantManifest`, `MutantPatch`, `MutantShard`, `MutantVerdict`, `MutantReport` | the plan, one mutant's change, one shard's run, its verdicts and the summary |
| `HeavyTestRun` | the output, the pending snapshots and the summary of a run |
| `ReleaseCandidates`, `RequiredChecks`, `VersionTree`, `ReleaseSubject`, `ReleasePush`, `PublishedCrates` | the choice of the commit, its checks, its files at another version, the push to a moving `main` and the crates in their order |
| `BaseCounts`, `AcceptedBaseline`, `FrontEndReport`, `NotesPush` | the decisions about counts, in `xtask/src/bench/` |

`xtask/src/release/` moves into the crate `workflow` whole, and so does `Git`. The commands `next-release`, `set-version` and `release-notes` then leave `cargo xtask`, because `release cut` and `release collect-pull-requests` call their types directly.

### How the tests change

| Today | After |
| --- | --- |
| `testing/gh` matches the text of a command and applies its `jq` filter | `RecordedGitHub` implements `GitHub`. It answers from JSON recorded from GitHub, keeps each write for the test to read, and can refuse a call |
| `testing/curl` | `RecordedCratesIo` implements `CratesIo` |
| `testing/nix` rewrites the version with `sed` | nothing: `VersionTree` calls `CrateVersion` in the same process |
| a repository made with `git` in a scratch folder | the same, with `TemporaryRepository` of `xtask`, a bare remote and real `git` |
| the flake checks `ci-scripts`, `macos-scripts` and `release-scripts` | unit tests in the coverage run, so the coverage floor and the complexity limit hold for them |

- The JSON files under `.github/*/fixtures/` move to the crate.
- Each shell test becomes a Rust test of the same name.
- Unit tests pin the arguments that `GhProgram` and `CurlProgram` pass. Nothing else in the tests runs them.
- The present shell tests take 1 s for `ci`, 0 to 1 s for `macos` and 11 to 14 s for `release` on a runner.

**The tests of the crate run in a coverage shard `workflow`, beside `expand emit stages`, and `rest` leaves them out.** `rest` is the longest shard. The shorter one ended at least 267 s before the gate.

### Time for each job

| Job | Today, median | Change |
| --- | --- | --- |
| `push scope`, on `main` only | 7 s | 1 to 2 s more |
| `release check` of the instruction history | 6 s and one runner | gone |
| `commit builds` | 130 s | 1 to 2 s more, at least 572 s before the gate |
| `packaged install` | 336 s | 1 to 2 s more, at least 261 s before the gate |
| `agreement` | 304 s | none: the job already builds `xtask` |
| `front-end base counts`, `front-end instruction counts` | 76 s and 464 s | none: both already build `xtask` |
| `flake` | 389 s | three checks fewer |
| `heavy tests` | 476 s | 1 to 2 s more |
| mutants: `plan`, one shard, `report` | 12, 174 and 6 s | 1 to 2 s more in each |
| macOS `report`, `request retry`, `retry` | 7, 8 and 7 s | 7 to 26 s more in each, after the night's checks |
| fresh seeds, `comment` | 3 s | about 10 to 30 s more, with its new checkout |
| `release` | 158 s | about a minute less: the 95 s of `Choose the commit to release` include a cold build of `xtask`, and the job no longer needs Nix |
| `github-release`, `crates` | 8 and 330 s | 7 to 26 s more in each, with a checkout in the first |

**The first run after a change to the crate or to `Cargo.lock` builds the binary, which takes 7 to 26 s.** On a pull request, only `commit builds` and `packaged install` can pay this, and neither is a job that the pull request waits for.

**The wait for a pull request's checks does not grow**, because no job that ends last gains a build. Two effects on such jobs are too small to have been measured alone: `xtask` compiles one more small library, in parallel with `knave-expand`, and clippy reads one more crate. The first build item measures both.

### The action

`.github/actions/workflow` does these steps:

1. Restore the binary from the Actions cache. The key holds the runner's system and a hash of `Cargo.toml`, `Cargo.lock` and the crate.
2. If the cache has no such binary, build it with `cargo build --locked --profile workflow --package workflow`. The new `workflow` profile leaves the dependencies unoptimized.
3. Put the binary in a folder of `RUNNER_TEMP`, and that folder on `PATH`.

- The binary is outside the checkout, so a job may then check out other commits, as `commit builds`, the mutants and `crates` do.
- The input `restore: false` skips the cache. **Each job that holds a write token, the deploy key or the right to publish sets it.**
- The runner's own Rust is not pinned. `rust-version` in `Cargo.toml` states the oldest one, and only this crate depends on it. `AGENTS.md` keeps its rule for the dev shell, which is about a developer's machine.

### Whose code runs, and with which token

| Job | Code | Right to write | After the move |
| --- | --- | --- | --- |
| `release` | `main`, by the job's `if` | `contents`, and the deploy key in one step | Builds the binary from the same checkout before any step has the key. `restore: false` |
| `github-release` | `main` | `contents` | Gains a checkout of `github.sha`, with no stored credentials. `restore: false` |
| `crates` | the release tag | a crates.io token, in the last step | Checks out `github.sha`, builds the binary, then checks out the tag. An old commit may lack the command. `restore: false` |
| instruction history | `main`, by its trigger | `contents`, stored in the checkout | Runs `cargo xtask` from `main`, as today |
| macOS `report` | the ref that the run started on, `main` for the nightly run | `issues` | Builds from that checkout. `restore: false` |
| macOS `request retry`, `retry` | the same ref, and `main` | `actions` | The same |
| fresh seeds, `comment` | `main`, through the job it needs | `issues` | Gains a checkout. It still runs none of the generated programs. `restore: false` |
| `front-end instruction counts` | the pull request merged into its base | `pull-requests` | The same trust as today: a branch of the repository can already edit the step, and GitHub gives a fork's run no write token. Only the posting step gets the token, and `xtask` is built before it |
| `commit builds`, `push scope`, `front-end base counts` | the pull request, or `main` for `push scope` | none | Only the step that reads GitHub gets the token |
| mutants: `plan`, shards, `report` | the tools of the branch that the run started on, beside the tested commit | none | The checkout `mutation-tools` stays, no longer sparse. The binary is built from it before a mutant changes a file, so a mutant cannot change its own judge |

**No job needs the code of `main` to judge a pull request today, and none does after the move.** The mutants workflow refuses `main` as its ref. A pull request can write only to its own part of the Actions cache, so it cannot put a binary in front of a job on `main`.

### The check

**A unit test of the crate `workflow` reads `.github/` and fails in two cases:**

- `.github/` holds a shell script: a file that ends in `.sh` or starts with a shell's `#!` line.
- A `run` text of a workflow or an action is no plain list of commands, as question 2 defines it, or a step sets a `shell` other than `bash`.

The test starts with a list of the scripts and steps that break the rule today. It fails on an entry that no longer breaks the rule, so each build item must shorten the list. The last item deletes it. The check does not see logic that a listed script gains in the meantime, or logic inside `bash -c` in quotes. A reviewer has to.

It is worth having: the rule is exact, the parser `yaml-rust2` is already a development dependency, and 28 blocks grew without it.

### The build items, in order

Each item deletes what it replaces, with its tests, its flake check, its row in the test table of `AGENTS.md` and its entries in the check's list. The first item waits for rm-6766, so that the crate starts at `crates/workflow`, and for rm-0d18.

1. **The crate `workflow`, its action and the check.** Adds `GitHub`, `JobOutputs`, the coverage shard and `repeated-checks`. Deletes `ci/repeated-checks.sh`, `release/report-release.sh` and the `release check` job. Shows from CI runs that the gate and `coverage (rest)` take no longer.
2. **The commits of a pull request.** `choose-commits` and `check-commits`. Deletes `ci/`, one block and the check `ci-scripts`.
3. **The macOS checks and the tracking issues.** Deletes `issues/`, `macos/` except `start-command.sh`, which a release script still reads, the blocks of `agree-fresh.yml` and the check `macos-scripts`.
4. **The packaged install and the tested code.** Deletes `install/` and the two blocks of `agreement`.
5. **The plan of the mutants.** Deletes `mutation/plan-manifest.sh`. `xtask/src/agent_job_slots.rs` then reads the number of slots from the crate.
6. **The run and the report of the mutants.** Deletes the rest of `mutation/`.
7. **The heavy tests.** Deletes three blocks.
8. **The base counts and the history.** `bench base-counts`, `fetch-history`, `accepted-baseline` and `push-notes`. Deletes `bench/` and five blocks of `ci.yml` and `bench-history.yml`.
9. **The report of the instruction counts.** `bench report` and `post-report`. Deletes three blocks of `ci.yml`.
10. **The crates of a release.** `require-crates`, `find-versions`, `verify-crates` and `publish-crates`, with `PublishedCrates`. Deletes `release/crates-io.sh`, `release/require-known-crates.sh`, their tests, `testing/curl` and three blocks. It takes over rm-5141, or follows it.
11. **The choice of the commit to release.** Moves `xtask/src/release/` and adds `choose-commit`. Deletes `release/choose-commit.sh`, `release/passing-runs.sh`, `release/unpublished-changes.sh`, `macos/start-command.sh` and their tests.
12. **The cut and the push of a release.** `collect-pull-requests`, `cut`, `push` and `publish-notes`. Deletes the rest of `release/`, `testing/` and `bot/`, two blocks, the check `release-scripts` and the check's list.

Items 2 to 9 need only item 1, and may run side by side, except that 6 follows 5 and 9 follows 8. Items 10 to 12 follow each other. Until item 12, the shell release tests keep running for the scripts that are left.

**No test can prove a release.** After each of the items 10, 11 and 12, the project owner cuts one release before the next item merges.

## Decision

Not decided yet. The project owner decides these points:

1. The small crate `workflow`, or everything in `xtask`.
2. The runner's own Rust for that crate, in jobs without Nix.
3. The rule and its check, which leave no shell script in `.github/`, also no short one that only calls `git` or `gh`.

## Rejected options and why

- **Everything in `xtask`:** each short job would take 18 to 51 s longer with the runner's own Rust, and about a minute longer in the dev shell.
- **Keep the shell:** its logic stays without types, coverage and complexity limits.
- **A binary that one job builds and passes on as an artifact:** each other job would wait for that job and its runner. The cache gives the binary without the wait.
- **A binary from Cachix:** a job would install Nix first, which takes 8 to 16 s in the release jobs, against 1 to 2 s for a restore.
- **Keep the short scripts that only call `git` or `gh`:** the check would need a list of exceptions, and each of them holds a loop or a condition, as `macos/retry.sh` does.
- **Rust that parses the output of `jq` filters:** the filters are logic too, so `GitHub` returns the whole JSON and the types read it.

## Rule

`docs/pull-requests.md` gains a section on workflows with the build of item 1. It states the three questions, the action and `restore: false`. The test table of `AGENTS.md` gains a row for the crate.
