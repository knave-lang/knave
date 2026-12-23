# RFC 0090: A panic names the innermost form that failed

**Status:** Accepted
**Date:** 2026-12-22

## Problem

[RFC 0063](0063-interpreter.md) gives a panic the location of the innermost call in a user's module, with one exception: a panic while a global's value is computed names the global's definition. A compiled program printed a location in the emitted Rust, so the exception cost nothing there. Compiled programs now print Knave locations too, and the exception makes both worse:

```lisp
(defn zero () 0)

(def ratio (/ 10 (zero)))
```

The panic would name `(def ratio ...)` at 3:1, although `(/ 10 (zero))` at 3:12 is the form that failed.

## Options

### Name the innermost form everywhere

A panic in a global's own expression follows the rule of every other panic.

```text
thread 'main' panicked at ratio.knv:3:12:
attempt to divide by zero
```

A global emits as a `LazyLock` whose closure holds the expression, so the location that Rust reports already belongs to the inner form:

```rust
static RATIO: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| 10 / zero());
```

### Name the global's definition

The compiled program's span table maps every span of a global's expression to the definition's span, as RFC 0063 says.

```text
thread 'main' panicked at ratio.knv:3:1:
attempt to divide by zero
```

## Recommendation

Name the innermost form everywhere. It is one rule for every panic, and the location points at the code to fix. A long global, such as a table built by several calls, gains the most.

## Decision

The project owner chose the innermost form on 2026-12-21 (decision rm-15ac). This RFC replaces the sentence "A panic while a global's value is computed names the global's definition" in RFC 0063's section on panic output. It is also the later design that decision 7 of RFC 0063 leaves open: a compiled program prints the source location in place of Rust's panic line. When a global's value calls a function that panics, the location is the form in that function, as before.

The first line of a panic is `thread '<name>' panicked at <file>.knv:<line>:<column>:`, and the message follows. The location is the innermost form in a user's module that failed, so a panic inside a native or a prelude function names the user's call that reached it. This rule holds for both ways to run a program:

- **A compiled program** maps the Rust location of the panic to a form through its span table. The table has no special case for globals.
- **The interpreter** names the form it was computing. It has no special case for globals either.

A compiled program differs from the rule in these places:

- A chain of `+`, `-`, `*`, `/` or `rem` that nests on the left names the outer form, because Rust gives the whole chain one location (decision rm-657d). The interpreter names the inner form.
- An index into an element of a slice, such as `(at (at rows 0) 9)`, names the inner form when the outer read fails, because Rust gives both reads one location.
- A `rust` template that panics with the message of a failed Rust operation or index, such as `attempt to divide by zero`, can name the form around it, because the hook tells these panics apart by their message.
- A panic whose Rust location is outside `main.rs`, such as one inside a crate, keeps that location (ruling rm-71dc).
- An overflow in `sum` names a line of `prelude/iterator.knv`. This is a limit to remove, not part of the rule (decision rm-6141).

The interpreter is not built yet, so compiled programs follow the rule first (decision rm-d8a9). The agreement harness of RFC 0065 keeps the first line of a compiled panic in the run's outcome. Once the interpreter runs programs, the harness compares that line too, where RFC 0063 and RFC 0065 say that it ignores the line.

## Rejected options and why

- **Name the global's definition:** it needs a special case in the span table and in the interpreter, and it points at a whole definition when one form in it failed.

## Rule

[docs/language.md: Panic locations](../docs/language.md#panic-locations)
