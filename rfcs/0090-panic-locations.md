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

The project owner chose the innermost form on 2026-12-21 (decision rm-15ac). This RFC replaces the sentence "A panic while a global's value is computed names the global's definition" in RFC 0063's section on panic output. It is also the later design that decision 7 of RFC 0063 leaves open: a compiled program prints the source location in place of Rust's panic line. The rule holds for the interpreter and for compiled programs, and the span table has no special case for globals. When a global's value calls a function that panics, the location is the form in that function, as before.

## Rejected options and why

- **Name the global's definition:** it needs a special case in the span table and in the interpreter, and it points at a whole definition when one form in it failed.

## Rule

[docs/language.md: Panic locations](../docs/language.md#panic-locations)
