# RFC 0089: `infer` shows a named definition's inferred borrows

**Status:** Accepted
**Date:** 2026-12-21

## Problem

[RFC 0054](0054-infer.md) decision 5 says an `infer` text shows written and inferred references, not passing modes, because "pasting it into a signature changes the program". A user report on knave 0.23.0 shows the opposite for a named definition:

```lisp
(defstruct card :colors (vec color))

(defenum color white)

(defn color? (card (c color))
  (contains? (:colors card) c))
```

`(infer color?)` printed `"(fn (card color) bool)"`, while the emitted Rust takes `card: &Card`. A bare `card` in a written signature takes ownership, so pasting the text back as `(type color? (fn (card color) bool))` made each call move its argument, and a second call reported `L0501`. `knave doc --types` already printed `(type color? (fn ((ref card) color) bool))` for the same definition, so the two disagreed.

## Options

### Show the borrows of a named definition

A text whose operand names a definition wraps each parameter that ownership borrows in `ref` or `mut`, as the emitted Rust takes it. The parameter keeps its checked type, so a parameter that the emitted Rust shrinks to a slice prints as `(ref (vec a))`, which emits `&[A]` again when pasted.

```lisp
(infer color?)
=> "(fn ((ref card) color) bool)"
```

```rust
fn is_color(card: &Card, c: Color) -> bool
```

### Show the mode on every text

Every text shows passing modes, also a parameter's own text, so `(infer v)` in a function that borrows `v` prints `(ref (vec int))`.

### Keep decision 5 and document the omission

`knave doc infer` says the text leaves inferred borrows out. Pasting the text still turns a borrow into a move.

## Recommendation

Show the borrows of a named definition. The text claims to be the signature, and only the text with the borrow pastes back without changing the program, with three exceptions. Text prints as `str` in every representation, and a signature writes owned text as `(own str)` ([RFC 0078](0078-one-text-type.md)). A bound on a trait that the prelude does not export, such as `contains`, prints by its name, which a signature cannot name. A signature that writes `(ref t)` or `(mut t)` makes the parameter a reference in the body, so under the pasted signature any whole use of a borrowed parameter can be `L0401`. A body that reads a `copy` parameter whole writes `(deref n)`, and one that writes `(ref x)` writes `x`. A body that passes the whole parameter to a function whose parameter mode is inferred gives that function its own printed signature, such as `(type bump! (fn ((mut counter)) unit))`. A whole read of a value that is not `copy`, as `(iter v)`, has no `(deref v)` form, so it moves into a function whose signature takes `(ref t)`.

## Decision

The project owner chose to show the borrows of a named definition on 2026-12-21 (decision rm-bfe9). This RFC replaces RFC 0054 decision 5 for a text whose operand names a definition. A text for any other operand keeps decision 5: a parameter's own text, as `(infer v)` in its function, and a function value that names no definition show no passing mode.

## Rejected options and why

- **Keep decision 5 and document the omission:** pasting the text back still changes the program, and `infer` and `knave doc --types` keep disagreeing on one definition.
- **Show the mode on a parameter's own text:** `(infer v)` is the type a signature writes for `v`, and `(ref (vec int))` there would change the program when pasted.

## Rule

[docs/language.md: Type texts](../docs/language.md#type-texts)
