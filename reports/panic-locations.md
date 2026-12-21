# Panic locations in Knave source

Roadmap item rm-6571, from rslisp item 467.

## Question

A compiled program's panic names a location in the emitted Rust, such as `thread 'main' panicked at main.rs:5:26:`. RFC 0063 gives the interpreter the line `thread 'main' panicked at <file>.knv:<line>:<column>:`, and its decision 7 B lets the agreement harness ignore the compiled program's first panic line until a panic hook prints the Knave location too. What table maps Rust locations to Knave spans, what does it cost in size and run time, what does the hook print about backtraces, and how do release builds behave?

## Recommendation

**Build a panic hook in the prelude runtime and a table of Knave spans in every compiled program.**

- The emitter writes the hook's installation as the first statement of `main`, and the table as a `static` at the end of `main.rs`.
- The hook prints `thread '<name>' panicked at <file>.knv:<line>:<column>:` and the message, as RFC 0063 specifies for the interpreter, with no thread id.
- The hook prints no backtrace hint. `RUST_BACKTRACE` keeps its Rust meaning.
- Release builds carry the same table and the same hook.
- Every prelude runtime function that panics carries `#[track_caller]`.

On `evaluator` the table holds 1,103 spans in 8,025 bytes, and the hook and table add 32,768 bytes to the stripped release binary. On `call_chain`, the largest table, they hold 5,996 spans in 47,589 bytes and add 65,536 bytes. Installing the hook costs 39 instructions per run in release and allocates nothing. Looking up a panic's location costs at most about 1.3M instructions, once, when the program panics.

## Method

A prototype behind an environment variable built the table after rustfmt from `EmittedCrate::span_map`, appended the hook and the table to `main.rs`, and inserted the installation into `main`. It is not part of this branch.

- **Accuracy.** The prototype ran the 8 run fixtures whose snapshots panic and 18 probe programs: arithmetic overflow, nested arithmetic, division by zero, `at` past the end, nested `at` failing inside and outside, `unwrap-ok`, a field read in an operator, a panic in a lambda that a prelude function calls, a panic in a callee, a panic in a function that a global's value calls, a panic in a global's own expression, a call that spans lines, a module in a subdirectory, non-ASCII text before the panic on the same line, and `assert`. Each probe's expected location is the innermost call in the user's module, as RFC 0063 defines it.
- **Size.** Each corpus entry was built with `knave build` and `knave build --release`, with no table, with the hook and an empty table, and with the hook and the table. Sizes are of the binaries after `strip`.
- **Run time.** Callgrind counted instructions of the compiled programs. The lookup was measured on a copy of `call_chain` whose last definition, `link-400`, divides by zero, so the lookup reads nearly the whole table.
- **Build time.** `cargo xtask bench measure` counted the front end on `emit` before and after, and rustc was timed on the emitted Rust, best of five runs.

Counts are local and come from commit `59561cea0`.

## The lookup rule

Rust's `Location` gives a line and a column in a file, never a range. A binary operator, an index and a function call report their first character, which is also where their left operand's span starts. A method call reports the method's name.

The hook maps a location in four steps:

1. If `Location::file()` differs from the hook's own `file!()`, it prints the Rust location unchanged. A panic inside a crate keeps its crate location.
2. If any span starts at the location, it names the widest such span.
3. Otherwise it names the narrowest span that contains the location.
4. Otherwise it prints the Rust location unchanged.

Step 2 is what makes operators right. Naming the narrowest containing span instead named the left operand of every binary operator probe, such as `10` in `(/ 10 zero)`. Step 3 covers method calls, whose location is inside the call's span but at no span's start.

Two details of the table matter:

- **Columns.** Rust counts a column in characters. The table converts each Rust offset to a character column, and prints the Knave column as diagnostics print it, from `TextPosition`, which counts bytes. On the probe with `"été"` before the division, the hook printed `3:22`, the column a diagnostic at that form would print.
- **Range starts.** rustfmt's token alignment widens a span's range back over the line's indentation. The table must start each range at its first non-whitespace character, or a statement's location falls to step 3 and names an operand.

## Accuracy

| Programs | Exact | Wrong |
| --- | --- | --- |
| Run fixtures that panic | 8 of 8, after `#[track_caller]` on the `assert` runtime functions | none |
| Probe programs | 16 of 18 | `inner_add`, and `global_direct` by RFC 0063's rule for globals |

`assert_in_main.knv` named `main.rs:303:9` until `check_true`, `check_true_with`, `check_equal`, `check_equal_with` and `fail_check` carried `#[track_caller]`. Today 14 runtime files have none, and these five are the ones that panic for the user's program. The build should add a check that each runtime function with a `panic!` carries the attribute.

A panic in a prelude function's closure that calls user code, as `for-each` does, names the user's form, because the panic happens in the user's lambda.

### Globals

RFC 0063 says a panic while a global's value is computed names the global's definition. A global's value is emitted as a `LazyLock` closure, so the table names the form inside the definition that panicked. `global_direct` is `(def ratio (/ 10 (zero)))`, and the hook named `(/ 10 (zero))` at `3:12` where RFC 0063 asks for the definition at `3:1`. When the global's value calls a user function that panics, both rules name the form in that function.

### Nested arithmetic

`inner_add` is `(+ (+ big big) 1)`, emitted as `big + big + 1`. Both additions start at `big`, so Rust reports both at the same column, and step 2 names the outer form where the interpreter names the inner one. Parentheses do not help: `(big + big) + 1` lowers the inner sum with the span of its parentheses, and both additions report the opening parenthesis.

The case needs a left-nested chain of operators whose inner operation panics: overflow of `+`, `-` and `*` in debug builds, and division or remainder by zero in both profiles. Nested `at` does not share a location, and both probes named the right form. The corpus has these Rust locations where two arithmetic forms start:

| Entry | Locations |
| --- | --- |
| `many_modules` | 120 |
| `matrix_geometry` | 8 |
| `deep_nesting` | 7 |
| the other eight entries | 0 |

Each is a location where an inner operation's panic would name the outer form. The outer form contains the inner form, so the line usually agrees.

## Size

The table records, for each span from a user's source, the Rust start and end and the Knave file, line and column. The prototype stored seven variable-length integers per span, with the Rust line as a difference from the previous span's line. No span came from a prelude source: a prelude template is inlined with the span of the user's call.

| Entry | Spans | Varint bytes | Printable characters |
| --- | ---: | ---: | ---: |
| `call_chain` | 5,996 | 47,589 | 50,859 |
| `macro_heavy` | 4,251 | 33,875 | |
| `many_modules` | 4,241 | 29,687 | 38,268 |
| `generic_types` | 4,221 | 33,057 | 40,362 |
| `literal_inference` | 4,149 | 32,926 | |
| `deep_nesting` | 2,904 | 27,672 | |
| `evaluator` | 1,103 | 8,025 | 10,104 |
| `matrix_geometry` | 1,003 | 7,187 | |
| `warehouse` | 865 | 6,102 | |
| `documented_defn` | 9 | 63 | |

A byte string written with `\x` escapes takes 3.2 to 4 characters per byte in `main.rs`. An encoding of 5 payload bits and 1 continuation bit per character, from 64 printable characters without `"` and `\`, takes the printable counts above: 7% to 29% more bytes in the binary, no escapes, and one line of `main.rs`.

Stripped binaries, in bytes:

| Entry | Profile | No hook | Hook, empty table | Hook and table |
| --- | --- | ---: | ---: | ---: |
| `evaluator` | release | 439,160 | 463,736 | 471,928 |
| `call_chain` | release | 398,136 | 418,616 | 463,672 |
| `many_modules` | release | 488,248 | 504,632 | 533,304 |
| `generic_types` | release | 545,592 | 574,264 | 607,032 |
| `warehouse` | release | 480,216 | 508,888 | 512,984 |
| `evaluator` | debug | 529,272 | 570,232 | 574,328 |
| `call_chain` | debug | 504,632 | 553,784 | 602,936 |
| `many_modules` | debug | 475,960 | 529,208 | 557,880 |
| `generic_types` | debug | 996,152 | 1,037,112 | 1,069,880 |
| `warehouse` | debug | 685,016 | 725,976 | 734,168 |

The linker rounds to 4,096-byte pages. The hook costs 16 to 29 KB in release, of which about 8 KB is `std::backtrace::Backtrace`: without it, the hook added 16,384 bytes to `evaluator` and 12,288 to `call_chain`. The table costs about its own size.

## Run time

- **Each run.** Installing the hook calls `std::panic::set_hook` with a function item, which boxes a zero-sized value and allocates nothing. It costs 92 instructions in a debug build and 39 in release, where the installation is inlined into `main`. `evaluator` runs 699,955 instructions in release, so the hook adds 0.006%. The table is static data that nothing reads until a panic.
- **Each panic.** The lookup decodes the table from the start until a span starts past the location. On the panicking `call_chain`, a whole run took 421,130 instructions without the hook and 1,512,748 to 1,680,193 with it in release, for two prototype lookups. The lookup costs about 175 instructions per span decoded. In a debug build, where the hook is unoptimized, the run grew from 1,370,898 to 7,268,962 instructions. A table sorted by Rust start with fixed-width records could binary-search instead, but it would take about three times the bytes in every binary to save under a millisecond in a program that is ending.

## Build time

- **rustc.** The table's literal added no time that the timing could separate from noise. The hook function added 21 to 28 ms at `opt-level=0` and 5 to 70 ms at `opt-level=3`, on rustc runs of 0.13 to 0.36 s.
- **The front end.** The prototype added 1.1% (`macro_heavy`) to 2.9% (`generic_types`) to `emit`'s instructions, 1.3% on `evaluator` and 2.0% on `call_chain`. On `call_chain` that was about 15M instructions: 7.4M in two sorts, 1.8M in Knave positions, and the rest in walking the Rust text and building the literal. The span map is already in order of each range's end, so the build can scan it without sorting, and the lookup does not need the table sorted if it reads every span. The build should stay under the 1% gate of `cargo xtask bench`, or carry an `Instructions-Accepted:` trailer that the project owner approves.

## The backtrace hint

Today a compiled panic ends with `note: run with \`RUST_BACKTRACE=1\` environment variable to display a backtrace`. The prototype's backtrace of `callee_chain`, a debug build, began:

```
stack backtrace:
   0: callee_chain::knave_panics::report
   ...
   7: core::panicking::panic_const::panic_const_div_by_zero
   8: callee_chain::half
   9: callee_chain::twice
  10: callee_chain::main
```

followed by 9 more frames of std and libc. `knave build` passes no `-g`, so no frame has a file or a line.

**Recommendation: the hook prints no hint.** The hint points the user at Rust frames of the emitted program, in a panic report that otherwise speaks Knave, and the interpreter would have to print a hint about a Rust variable. RFC 0063 already gives the interpreter's report as the first line and the message alone.

**`RUST_BACKTRACE` keeps working.** When it is set to anything but `0`, the hook prints `stack backtrace:` and std's backtrace after the message. That costs about 8 KB per release binary and helps diagnose a compiler bug. A Knave backtrace, with each frame mapped through the same table, needs debug information or frame addresses in the binary and its own measurements. It is separate work.

## Release builds

**A release build carries the same hook and table, and prints the same line.** The release build of every probe that panics in release printed the same location as the debug build: `#[track_caller]` locations and the constant locations of division and bounds checks survive inlining.

- Overflow wraps in release, as RFC 0065 decides, so overflow sites never panic there. The table still covers them, because it covers spans, not panic sites.
- Release cannot drop the table: division by zero, `at` past the end, `unwrap-ok`, `expect-ok` and `convert` still panic.
- The release cost is the size above and 39 instructions per run.

## Placement

- **The hook.** A prelude runtime function, so the compiler knows nothing of how it prints. It writes with `writeln!` to standard error and ignores the result, as std's default hook does, so a closed standard error cannot panic inside the hook. A payload that is neither `&str` nor `String` prints `Box<dyn Any>`, as Rust does.
- **The installation.** The emitter writes it as a fragment at the start of `main`, so the span map counts it. Today `restore_default_sigpipe` is emitted only into programs that print, so it cannot carry the installation. `prelude/test`'s `start_run` replaces the hook with a silent one, so test programs are unchanged.
- **The table.** A `static` at the end of `main.rs`, one line in the printable encoding, with the list of Knave file names as diagnostics print them. `knave emit` prints the same Rust that `knave build` compiles.
- **Libraries.** A Knave library compiles to its own crate, whose locations name its own file. Each library crate would carry its own table, and the hook would choose a table by `Location::file()`. Step 1 already leaves such locations unchanged, so libraries can follow in a later pull request.

## Decisions for the project owner

1. **The backtrace hint.** A: print no hint. B: keep Rust's hint. Recommendation: A.
2. **`RUST_BACKTRACE`.** A: print std's backtrace after the Knave line, at about 8 KB per binary. B: ignore it. Recommendation: A.
3. **Nested arithmetic.** A: accept the outer form's location when an inner operation of a left-nested chain panics, and let the agreement harness record such findings. B: emit each panicking left operand as a block, `{ big + big } + 1`, which gives each operation its own column at the cost of unidiomatic Rust. Recommendation: A, because B makes all emitted arithmetic chains less readable for a case the corpus reaches at most 120 times.
4. **The table in `knave emit`.** A: `emit` prints the table, so it prints what `build` compiles. B: only `build` and `run` append it, which keeps `emit` and its benchmark unchanged. Recommendation: A, for one rule.
5. **Panics in a global's expression.** A: amend RFC 0063 so that the interpreter names the innermost form in the global's definition, the rule every other panic follows. B: the table maps each span of a global's expression to the definition's span, as RFC 0063 says today. Recommendation: A, because it is one rule and names the form that failed.

## Pull requests to build

1. Add `#[track_caller]` to the five `assert` runtime functions, with a check that each runtime function with a `panic!` carries it.
2. Add the table, the hook and the installation. Update the 8 run fixture snapshots that panic. Change `PanicReport` in `xtask/agree` to compare the first panic line, which replaces RFC 0063 decision 7 B with 7 A.
3. Tables for library crates, once a library's panic can reach a program's test.
