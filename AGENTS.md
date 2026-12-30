# knave agent guide

This file and the reference files it names are the living reference for working in this repository. If a change makes a statement in any of them false, update the statement in the same commit.

## Terms

| Term | Meaning |
| --- | --- |
| Project owner | The person you work for in this repository |
| Kernel form | A form the compiler knows, listed by `KernelForm` in `expand/src/core/kernel.rs` |
| Prelude | The language's library under `prelude/`, written in the language and embedded in the compiler |
| Stage | One step of the compiler, such as reading, expansion or emission |
| Front end | Every stage before rustc |
| Fixture | A source file under `tests/fixtures/` whose output an insta snapshot records |
| Corpus entry | A top-level fixture under `tests/fixtures/corpus/`, sized to measure the compiler's performance |
| Working commands | The two commands at the top of the Commands section |

## Principles

**If no rule covers a case, choose what these principles favor.** If two principles conflict, the earlier principle wins.

### User experience first

- The end user's experience wins every trade-off against an easier implementation.
- Knave code reads and is written as if the language had a garbage collector.
- The compiler decides lifetimes and borrows statically wherever static analysis can, within Rust's performance and model below.
- Expose borrowing to the user only where no static analysis can make the program safe.
- NEVER make the user restructure code to satisfy a lifetime that the compiler could have decided.
- User experience covers the emitted Rust, diagnostics, run output, compile speed and the predictability of the language's rules.
- NEVER accept worse output because it is easier to build, such as a confusing page or a doubled diagnostic.
- A language exception costs the user too: PREFER a uniform rule that gives the better output OVER a special case.
- If work can run once when `knave` is built, run it there, as in the prelude state.
- Do work in a user's command only when it depends on the user's program or the user's machine.
- NEVER write a cache of the compiler's own work on a user's machine. `knave` MUST stay fast with no such cache.
- The shared Cargo target and the git store hold the user's builds and checkouts, not the compiler's own work.

### Few rules, no exceptions

- The reader treats only `(`, `)`, `"`, `;` and whitespace specially.
- NEVER add a character that the reader treats specially without the project owner's approval.
- If a feature needs an exception to a rule of the syntax, redesign the feature or leave it out.
- Before 1.0, a breaking change carries no migration aid.
- NEVER add a help, a note, a label, an alias, a deprecation period or doc text whose only purpose is to point at an old spelling or ease a change for existing code.

### Small compiler, big prelude

- Before you add a feature to the compiler, write the feature as a prelude macro or a prelude function.
- If the prelude can express a feature, NEVER add a kernel form for it.
- If you add a kernel form, record why the prelude cannot express it in `docs/language/kernel-forms.md`.
- The compiler reads, checks, reports and emits. Every other feature belongs in the prelude.
- NEVER make the compiler depend on how the prelude implements a form. To learn what a macro does, expand it.
- NEVER restate in Rust a name or a fact that the prelude states, such as a trait's name. Read it from the prelude's bindings.

### Rust's performance and model

- NEVER emit a clone or an allocation that the source does not write, except the `Box` that a recursive enum position requires, because no program can build that type without it.
- Keep the emitted Rust readable as hand-written Rust.

### Let the code speak

- NEVER write prose that restates what the code shows, such as a file listing or the steps a function takes.
- If a name, a type, or a test can carry an intent, carry the intent there instead of in prose.
- If an automated check can enforce a rule, enforce the rule there instead of in prose.

## Ground rules

### Functions

- Keep each function small. Make each function do one thing at one level of abstraction.
- Place each caller above the functions it calls.
- NEVER write a flag argument.
- NEVER write a side effect that the function's name does not announce.
- Return a failure as a `Result`. Return absence as an `Option`.
- State each piece of knowledge once.

### Comments

**A comment is a failure to express intent in code.** A doc comment is a comment and follows the same rules.

For each comment:

1. Improve the code until the comment is unnecessary: rename, extract a function, introduce a type, or restructure.
2. If the comment does not fall under an exception below, delete the comment.
3. Otherwise, justify the comment to the project owner before you commit.

The exceptions are:

- a legal header
- non-obvious intent that structure cannot encode
- a warning of a real consequence
- a TODO that references a tracked issue

### Object-oriented Rust

- Put behavior in `impl` blocks. Inject dependencies through constructors.
- Borrow a field of `TypeChecker` or `TypingSession` for another object only in a factory method in `semantics/src/types/checker.rs` or in an impl of `TypingSession` under `semantics/src/types/checker/typing_session/`. Code that one of these places hands a borrow to MAY build an object from it.
- If a new method would bring a type near a limit in `xtask/src/design.rs`, extract an object first.
- A type that carries behavior keeps its fields private.
- A type of the core IR, the typed IR, or another plain data structure MAY expose public fields.
- Put each concept in its own file.
- A helper type that no other file names MAY stay in the file of the type it serves.
- NEVER write a free function except `main` and `#[test]` functions: Rust requires those to be free.
- Make each test helper a method of a fixture struct. The stage fixtures share `Fixture` in `tests/support/mod.rs`.

### Names

- Name a type with a noun. Name a method that acts with a verb.
- NEVER put an abbreviation or a noise word in a name.
- Unless a number gives each name's position in a sequence, NEVER tell two names apart by a number.
- If a value's meaning is not obvious, make the value a named constant.
- In Rust code, take the language's name and file extension from `Language` in `expand/src/language.rs`.

### Stages

- A stage depends only on earlier stages. NEVER make a stage depend on a later one.
- `DesignRules::STAGE_ORDER` in `xtask/src/design.rs` lists the stages from first to last.
- A stage reports problems as `Diagnostic` values. NEVER print from a stage.
- Only `src/cli/` prints, except the directives that `build.rs` gives cargo.
- Only `src/cli/`, `src/build/`, `ModuleSources` and the `LocalRoot` and `LocalFiles` it builds, `build.rs`, which writes only to `OUT_DIR`, and `xtask/` touch the file system or run processes.
- The only `build.rs` builds the prelude state. NEVER add another build script or give this one another job.
- Write the wording of every diagnostic that a compiler stage reports in one of the stage's problems types, such as `ExpandProblems` or `TypeProblems`.
- A prelude `fail` writes its message, help and labels in the prelude.

### Tests

- If a change adds a behavior or a diagnostic, add a fixture under `tests/fixtures/<stage>/`.
- If a change alters a CLI command's arguments, exit codes or written files, add a test to the command's module under `tests/cli/`.
- A regression test is a test that fails without the fix it covers.
- If a change fixes a bug, add a regression test.
- A regression test MAY be a fixture, a `tests/cli/` test, or a unit test.
- Before you commit a fix, revert the fix alone and run its regression test. If the test passes, change the test until it fails without the fix.
- You MAY run `gh workflow run new-tests.yml -f pull_request=<number>` to learn which of a pull request's tests fail on its merge base. `gh run view <run id>` shows the result.
- That workflow does not replace the revert: a test that pins existing behavior passes on the merge base, and the workflow skips unit tests.
- A test MUST reach every condition and match arm that a change adds.
- Before you merge, test the pull request's mutants on GitHub's runners:
  1. Write a manifest with one mutant per new condition, negated, and one per new match arm, emptied. A pull request has at most 20 mutants, counted over all its runs. If it adds more than 20 new conditions and match arms, pick 20 as the Mutants section of `docs/pull-requests.md` says.
  2. When the Mutants section of `docs/pull-requests.md` says to, dispatch and watch the run.
  3. Act on each verdict, per that section's verdict table. The run fails on a `missed`, `unapplied` or `invalid` verdict. For each `missed` mutant, add a test that fails on it, or show that the mutant does not change behavior.
- A slow input is an input that runs longer than one second in a debug build.
- If a bug shows only on a slow input, unit-test the structure that caused the bug.
- If a fixture imports a module, put the module in a subdirectory: each top-level fixture file is an entry.
- Give fixtures fake data only.
- A run fixture MAY carry a `<fixture>.arguments` sidecar with one argument per line.
- The harness runs the compiled fixture with those arguments in the fixture's directory.
- A run fixture MAY carry a `<fixture>.stdin` sidecar. The harness writes the sidecar to the compiled fixture's standard input, which is empty otherwise.
- If a fixture writes to standard error or exits nonzero, its snapshot appends the standard error and the exit code.
- The standard error and the exit code follow the standard output in the snapshot.
- The test `interpreted_run_fixtures` compares each run fixture that `knave interpret` runs with its compiled run.
- `tests/interpreted-run-fixtures.txt` names run fixtures that the interpreter MUST run. The test fails if the interpreter refuses a named fixture.
- If a change lets the interpreter run more run fixtures, add their names to that file.
- NEVER remove a name from that file while its fixture exists.
- Create or update snapshots with `INSTA_UPDATE=always`.
- If a test runs on the `Heavy tests` workflow, take its new snapshots from the run's artifact, as `docs/pull-requests.md` says.
- NEVER commit a snapshot that you have not read.
- If a change adds or grows a corpus entry, build the compiler with `cargo build --profile local`.
- Then time the entry's emission with `bash -c 'time cargo run --profile local --quiet -- emit <entry> > /dev/null'`.
- If that emission takes more than one second, shrink the entry.
- A quality limit is a numeric constant in the non-test code of `xtask/src/` whose name starts with `MAXIMUM_` or `MINIMUM_`. `MAXIMUM_PRODUCTION_LINES`, `MAXIMUM_TEST_LINES` and the limits of `LanguageRulesCensus` are quality limits.
- You MAY move a quality limit to another file of `xtask/src/` at the same value.
- NEVER raise a maximum, lower a minimum, or remove or rename a quality limit without the project owner's approval. `cargo xtask prepush` and CI refuse the change unless a commit carries a `Limit-Raised: <constant name>` trailer.
- NEVER define a quality limit more than once. `cargo xtask prepush` and CI refuse the repeat, and no trailer accepts it.
- NEVER add a `Limit-Raised:` trailer. Only the project owner adds one.
- NEVER add a `Rise-Accepted:` trailer without the project owner's approval.
- NEVER hide code from `cargo xtask coverage`, such as by moving branches into a macro: the gate cannot see inside a macro.

### Dev shell

**Build, test and run every tool inside the dev shell.** The host `PATH` can carry other versions of `cargo` and `rustc`.

- If `direnv allow` has run in this repository, `.envrc` loads the dev shell through nix-direnv.
- Stage each new file by path with `git add` before any `nix` command: flake commands ignore files outside the git index.
- The dev shell runs at most two compiling `cargo` commands at once across every worktree. Set `KNAVE_BUILD_SLOTS` to change the limit.
- To stop a compiling `cargo` that runs too long, set `KNAVE_BUILD_TIME_LIMIT` to a positive whole number of seconds. The limit counts from when the command takes a slot, not from when the command starts to wait for one.
- `knave` runs `cargo` from `PATH` and knows nothing of build slots. In the dev shell, a project build through Cargo takes a slot.
- A `knave` under `cargo test` or `cargo run` inherits `KNAVE_BUILD_SLOT_HELD`. Its `cargo` then takes no second slot and no time limit of its own.
- If a local test runs past five minutes, rerun the same command with `cargo nextest run` in place of `cargo test`. `.config/nextest.toml` ends each test after five minutes.
- Give `cargo nextest run` the same test target and test name that the `cargo test` command takes.
- Outside CI, the dev shell stops the sccache server after 120 idle seconds. Set `SCCACHE_IDLE_TIMEOUT` to change the timeout.

### Commits

- Make each commit one logical change.
- Each commit MUST build. The `commit builds` job in CI checks each commit of a ready pull request, as `docs/pull-requests.md` says.
- Commit only the paths of that change: name the paths in `git commit`, because the index can hold other staged files.

## Commands

**Run the working commands while you work.**

```sh
cargo fmt --all --check
cargo test <narrowest test>
```

**Before every push, run `cargo xtask prepush` and do what its message says for each item it names.**

**Get the CRAP forecast from the `CRAP forecast` workflow on GitHub Actions, as `docs/pull-requests.md` says.**

**A heavy test is a test of `tests/stages.rs` whose name ends in `check_fixtures`, `run_fixtures` or `emit_fixtures`, or starts with `each_explanation_`.**

**A stage test is a run of `cargo test --test stages`. A filter is a test name argument of the run.** A `--skip` argument is no filter. A filter selects a test if the filter is part of the test's name. Under `--exact`, a filter selects a test only if the two are equal.

**A stage test is heavy in each of these cases, unless all of the conditions after them hold:**

- The stage test has no filter.
- The stage test has several filters and no `--exact`.
- A filter selects a heavy test, such as `check`, `run` or `fixtures`.

**These three conditions together keep a stage test light:**

- `INSTA_GLOB_FILTER` names fixtures. Each of its globs compiles and holds none of `*`, `?`, `[` and `{` outside a leading `**/`.
- The stage test has one filter, or several filters and `--exact`.
- No filter selects a test whose name starts with `each_explanation_`.

**With a glob, give a filter that selects only one stage's fixture tests, such as `check_fixtures` and not `check`.** A glob that keeps no fixture of a selected test fails that test. Locally, also end the command with `-- --exact`.

**Every stage test that is not heavy is light.** `StageRun` in `tests/support/stage_run.rs` holds this rule and the heavy test lists. Every test of `tests/stages.rs` whose name ends in `_fixtures` or starts with `each_explanation_` enforces it.

**A CLI run is a run of `cargo test --test cli`. A heavy test run is a heavy stage test, or a CLI run that names no test with `--exact`.**

**If the pull request is a draft or does not exist yet, run each heavy test run on the `Heavy tests` workflow, as `docs/pull-requests.md` says.** If the pull request is ready, read the result from CI, with the one exception that file names. Run every light stage test and every CLI test named with `--exact` locally. NEVER loop over test filters in the shell: dispatch one run per filter.

**Off GitHub Actions, the test harness fails each heavy test before the test runs any fixture.**

**NEVER set `KNAVE_OWNER_LOCAL_OVERRIDE` or `GITHUB_ACTIONS`:** either variable lets a heavy test run run locally. The override is the project owner's alone.

**If `IN_NIX_SHELL` is set, run every command as written.**

**If `IN_NIX_SHELL` is not set, prefix every command that runs a dev shell tool, such as `cargo`, with `direnv exec .`.** If direnv is missing or refuses, stop and ask the project owner.

**NEVER prefix a command with `nix develop -c`.** In a dirty worktree, the prefix evaluates the flake again and copies the tracked files into `/nix/store`.

**Replace `<narrowest test>` with the narrowest row of this table that covers the change.** If the pull request is ready, replace a row that names the `Heavy tests` workflow with the CI job that gives its answer, per `docs/pull-requests.md`.

| The change touches | `<narrowest test>` |
| --- | --- |
| a unit test in `src/` | `--lib <module::path>` |
| a unit test in `expand/src/` | `-p knave-expand --lib <module::path>` |
| a unit test in `semantics/src/` | `-p knave-semantics --lib <module::path>` |
| the fixtures of `check`, `run` or `emit` | the `Heavy tests` workflow with `filter=<stage>_fixtures` |
| named fixtures of `check`, `run` or `emit` | `--test stages <stage>_fixtures -- --exact`, with `INSTA_GLOB_FILTER` naming the fixtures |
| the fixtures of every other stage | `--test stages <test>`, naming the stage's fixture test, such as `reader_fixtures` for `tests/fixtures/read/` |
| a diagnostic's explanation or its examples | the `Heavy tests` workflow with `filter=each_explanation_` |
| the interpreter of `semantics/src/run/` | `--test stages interpret_fixtures` and `--test stages interpreted_run_fixtures -- --exact`, with `INSTA_GLOB_FILTER` naming run fixtures |
| the project file's reader | `--test stages project_fixtures` |
| a corpus entry | `--test stages corpus_fixtures` |
| the harness of RFC 0065, or a known shape under `tests/fixtures/agree/` | `-p knave-agree`, then `--test stages agree_fixtures` |
| the program generator or `cargo xtask agree` | `-p knave-agree`, then `cargo build --bin knave` and `cargo xtask agree`, which runs seeds 0 to 19 and compares their findings with the recorded list |
| a CLI command | `--test cli <full test name> -- --exact`, with the test's modules in the name, such as `run::program::run_prints_the_program_output` |
| every test of `tests/cli/` | the `Heavy tests` workflow with `target=cli` |
| a diagnostic code | `--test diagnostic_codes --test diagnostic_snapshots` |
| `docs/language.md`, a file of `docs/language/`, a page of `docs/reference/`, or their checks | `--test stages reference_` |
| the agent skill under `skills/` or its checks | `--test stages skill_` |
| `xtask/` | `-p xtask` |
| `.github/ci/choose-commits.sh` or its tests | `bash .github/ci/test.sh` in place of `cargo test <narrowest test>` |
| `.github/macos/` | `bash .github/macos/test.sh` in place of `cargo test <narrowest test>` |
| `.github/release/` | `bash .github/release/test.sh` in place of `cargo test <narrowest test>` |
| the issue reports of `.github/mutation/` | `bash .github/mutation/test.sh` in place of `cargo test <narrowest test>` |
| `.github/issues/` or `.github/testing/` | `bash .github/ci/test.sh`, `bash .github/macos/test.sh`, `bash .github/mutation/test.sh`, then `bash .github/release/test.sh`, in place of `cargo test <narrowest test>` |

- To run named fixtures of a stage locally, prefix the stage's command with `INSTA_GLOB_FILTER='**/<fixture file name>'` and end it with `-- --exact`.

**If a change touches a Rust file, run `cargo xtask file-sizes` and `cargo xtask design-rules`.** If a change touches `docs/language.md` or a file of `docs/language/`, run `cargo xtask file-sizes`. If either command fails, do what its message says for each item it names.

**If a change alters what the generator writes or what a backend reports, update `xtask/agree/pull-request-findings.txt` from `target/agree/findings.txt` after `cargo xtask agree --seeds 0..200`, and read each changed line.** CI's `agreement` job fails when the findings of seeds 0 to 199 differ from that file.

**CI posts the front end's instruction counts on each ready pull request and uploads its callgrind profiles.** If a ready pull request carries the change, read them from CI as `docs/pull-requests.md` says, and NEVER run `cargo xtask bench measure`. Otherwise, you MAY measure them on Linux with `cargo xtask bench measure`. To compare two checkouts, measure each with `--workspace <checkout> --save <file>`, then run `cargo xtask bench compare <before> <after>`.

**NEVER run these commands locally:** CI does the same work.

- `cargo test` without a test target
- `cargo test --test cli` without `--exact` and a test name
- `cargo nextest run` without a test target, or with `--test cli` and no full test name: nextest passes `--exact` to each test, so the heavy-run guard admits every test it runs
- `cargo clippy --workspace`
- `cargo build --release` or `cargo build --profile local` to probe a pull request's unedited code: download the binaries, as `docs/pull-requests.md` says
- `git rebase -x` with a build command, or another loop that builds each commit
- `cargo xtask coverage`
- `cargo xtask test-shards`
- `cargo xtask crap-forecast`
- a heavy test run
- `nix flake check`
- `nix build`, except the command below

**If a change touches what a small flake check checks, build that check alone with `nix build --no-link .#checks.<system>.<name>`.** Every flake check is small except `default` and the `installed-tools`, `lint-clean` and `source-format` checks, which build `default`.

**The `source-format` flake check fails on any `.knv` file that `knave fmt --check` would change.** It checks each file under a `check` directory of `xtask/source-format-paths.txt`, except a file under a `skip` directory.

**The `lint-clean` flake check fails when `knave lint` prints anything or exits nonzero on a `.knv` file under `prelude/tests/` or `examples/`.** `the_prelude_lints_clean` holds the same rule for the prelude itself. It passes over each lint that `tests/fixtures/lint/prelude/project.knv` allows.

**A change is done when CI passes on its pull request.** CI runs no check on macOS. The `macOS checks` workflow runs the macOS checks once a day on the head of `main`, on demand, and before each release, as `docs/pull-requests.md` says.

## Reference files

**Each reference file holds rules that apply only to one kind of task. Before you start that task, read the file.** A reference file binds as fully as this file does.

| Reference file | Read the file before you |
| --- | --- |
| `docs/language.md` | change the language or the Rust it emits. Then read each file whose row in that index covers the change |
| `docs/diagnostics.md` | add or change an error or a warning |
| `docs/reference/README.md` | add a page to the language reference |
| `docs/reference/bindings.md` | change `let`, `set!` or `def`, or what they print |
| `skills/writing-knave/SKILL.md` | change a form, a rule or a command that the skill shows |
| `docs/pull-requests.md` | open a pull request, push to one, review one, or fix a CI failure |
| `rfcs/README.md` | write a design, or change a rule that an RFC or decision records |
