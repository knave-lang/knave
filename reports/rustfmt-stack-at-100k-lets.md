# rustfmt's stack at 100,000 lets

Roadmap item rm-4121, from rslisp item 195 (issue #39).

## Question

At 100,000 sequential `let`s in one function, `rustfmt` overflows its stack on the emitted Rust, and the compiler writes the Rust unformatted with a note. Why does `rustfmt` overflow, and what change lets `knave build` write formatted Rust with no stack-overflow message?

## Recommendation

**Build this: spawn `rustfmt` with its soft stack limit raised to the hard limit, on Unix.** `Rustfmt::spawn` in `src/build/formatting.rs` sets `RLIMIT_STACK` in a `pre_exec` hook before `rustfmt` starts. The prototype below removes the note at 100,000 lets with an 8 MiB soft limit, and its output passes `rustfmt --check`.

Changing the emitted Rust, such as splitting a long body into nested blocks, would also avoid the overflow, but it makes the Rust read less like hand-written Rust. The cause is in `rustfmt`, not in the shape of the Rust.

## Cause

`FmtVisitor::walk_stmts` in `rustfmt`'s `src/visitor.rs` formats the first statement of a block, then calls itself on the rest. The call is not turned into a loop, so the stack grows by one frame for each statement of a block. The nesting of the code does not matter: a flat function of `let`s overflows.

The program of `let`s was emitted, then given to `rustfmt 1.9.0` (toolchain 1.95.0) with `ulimit -s` at each size. Each statement is `let xN: i64 = step(xN-1);`.

| Statements in one block | 8 MiB | 16 MiB | 32 MiB | 64 MiB |
| --- | --- | --- | --- | --- |
| 10,000 | formats | formats | formats | formats |
| 20,000 | overflows | formats | formats | formats |
| 25,000 | overflows | formats | formats | formats |
| 40,000 | overflows | overflows | formats | formats |
| 60,000 | overflows | overflows | formats | formats |
| 80,000 | overflows | overflows | overflows | formats |
| 100,000 | overflows | overflows | overflows | formats |

Each statement takes 420 to 560 bytes of `rustfmt`'s stack. The default 8 MiB stack of most Linux and macOS shells overflows between 10,000 and 20,000 statements, well before 100,000. `RUST_MIN_STACK` does not help, because `rustfmt` formats on its main thread, whose stack size comes from `RLIMIT_STACK` when the process starts.

No issue on `rust-lang/rustfmt` reports this recursion.

## What the user sees today

`knave emit` and `knave build` of the program print:

```text
note: rustfmt failed: thread 'main' (…) has overflowed its stack
fatal runtime error: stack overflow, aborting; writing unformatted Rust
```

The unformatted Rust is byte for byte what `rustfmt` writes with a 64 MiB stack, because the emitter already lays out this shape as `rustfmt` does. So the written Rust already passes `rustfmt --check` with a stack large enough to run the check. The defect the user sees is the note, and the time `rustfmt` spends before it crashes.

## Prototype

```rust
fn spawn() -> Result<Child, FormattingError> {
    let mut command = Command::new(Self::PROGRAM);
    #[cfg(unix)]
    unsafe {
        use std::os::unix::process::CommandExt;
        command.pre_exec(|| {
            let mut limit: libc::rlimit = std::mem::zeroed();
            libc::getrlimit(libc::RLIMIT_STACK, &mut limit);
            limit.rlim_cur = limit.rlim_max;
            libc::setrlimit(libc::RLIMIT_STACK, &limit);
            Ok(())
        });
    }
    command
        .args(Self::ARGUMENTS)
        // the rest as today
}
```

Results on Linux, with the compiler built with `--profile local`:

| Soft limit | Hard limit | `knave emit` of 100,000 lets |
| --- | --- | --- |
| 8 MiB | unlimited | no note, exit 0, output passes `rustfmt --check` |
| 8 MiB | 8 MiB | the note, as today |

`knave build` of the same program with an 8 MiB soft limit prints nothing, exits 0 after 28.5 seconds, and the binary prints `100000`.

`setrlimit` and `getrlimit` are thin system call wrappers that take no lock, so the hook may call them between `fork` and `exec`. The crate already depends on `libc` and calls `setrlimit` in `ProgramSignal`. A `pre_exec` hook makes the standard library spawn with `fork` and `exec` in place of `posix_spawn`, which costs little next to `rustfmt`'s own start.

## Choices for the build item

- **How far to raise the limit.** The prototype raises the soft limit to the hard limit, which is unlimited on most Linux systems. An unlimited stack limit makes Linux place `rustfmt`'s memory maps with the legacy layout, which does no harm to `rustfmt`. A cap such as 1 GiB, which covers about two million statements, avoids that layout. Either choice gives the same output.
- **A hard limit below the need.** When the hard limit is too small, the note stays, as it does today. The build item should keep that behavior: the note is true and the Rust is still written.
- **macOS.** macOS sets a main thread's stack from `RLIMIT_STACK` at `exec`, and its hard limit is usually 64 MiB, which covers about 120,000 statements. This was not measured: the build item should check it on the `cargo (macos-latest)` job.
- **Windows.** A Windows program's main thread stack size is written in its executable, so no limit set by the parent can raise it. The hook is Unix-only, and Windows keeps today's behavior.
- **Tests.** A test at 100,000 lets is a slow input. A `tests/cli.rs` test could lower `knave`'s soft stack limit in its own `pre_exec` hook, keep the hard limit, and emit about 30,000 lets, which overflows an 8 MiB stack and finishes in about a second with the `local` profile. A unit test could instead check that the spawned command raises the child's soft limit, through a fake `rustfmt` that prints `ulimit -s`.

## Other limits met on the way

The item's program does not reach `rustfmt` when written in the plainest way. These limits are separate from this item:

- `(defn main () (local x0 1) (local x1 (+ x0 1)) …)` with 100,000 `local`s stops with `L0326`: one `defn` expands to more than 131,072 forms.
- `(def main (fn () …))` with `(+ xN 1)` in each `local` stops with `L0363` at the 21,053rd `local`. Each `+` call's macro steps grow with the number of bindings in scope, so the total grows with the square of the number of `local`s.
- With `(def main (fn () …))` and a call of a plain function in each `local`, the program reaches `rustfmt`. That is the program measured here. Its front end alone takes 9.5 seconds with the `local` profile.
