# RFC 0097: A template states that a method borrows its receiver

**Status:** Accepted
**Date:** 2026-12-22

## Problem

A method call on an indexed element emits a borrow that Rust adds by itself:

```lisp
(as-str (at (:tags p) 0))
```

```rust
(&p.tags[0]).as_str()
```

Clippy's `needless_borrow` rejects it, and hand-written Rust leaves it out. No emit fixture holds the shape, so CI's lint of emitted Rust passes only because the fixtures avoid it.

Dropping the `&` from every such receiver is unsound. This template type checks, because its argument is a borrow:

```lisp
(def count-items
  (rust "{0}.into_iter().count()"
    (fn ((ref (vec i64))) usize)))
```

`(&rows[0]).into_iter()` iterates the borrow. `rows[0].into_iter()` picks the by-value method of `Vec` and fails rustc with `E0508`. The two templates have the same shape and the same `(ref ...)` parameter, so the emitter cannot tell them apart from the text or from the type. The fixture `by_value_template_on_indexed_element` pins the second one.

The emitter needs a source that says which methods borrow their receiver.

## Options

### A receiver marker in the template

`{&0}` already means "Rust borrows this argument by itself, so no `&` is written". The comparison operators use it, as in `"{&0} < {&1}"`. A method that takes `&self` borrows its receiver in the same way, so its template writes the same marker.

```lisp
(def as-str
  (rust "{&0}.as_str()"
    (fn ((ref string)) (ref str))))
```

```rust
p.tags[0].as_str()
```

A template that writes `{0}` before a method claims nothing, and its indexed element keeps the `&`. A trait method needs no marker, because its signature already states `self`, `(ref self)` or `(mut self)`.

### A receiver kind that the prelude states

The `rust` form gains a clause that names the receiver's kind.

```lisp
(def as-str
  (rust "{0}.as_str()"
    (fn ((ref string)) (ref str))
    (receiver ref)))
```

```rust
p.tags[0].as_str()
```

### Accept the borrow

The emitter keeps `(&p.tags[0]).as_str()`, and `xtask/src/emitted_lints.rs` allows `clippy::needless_borrow`.

```rust
(&p.tags[0]).as_str()
```

## Recommendation

Use the receiver marker, for three reasons:

- It adds no syntax and no rule. The language already defines `{&0}`, and `main` already accepts `"{&0}.as_str()"` and emits `p.tags[0].as_str()` for it.
- A user template can state it as well as the prelude can.
- The default is safe. A template without the marker emits what it emits today.

The build marks each prelude template whose method takes `&self`, and the templates in `src/types/synthetic_template.rs` that read a map or a vector. It gives a marked receiver its own `ArgumentRole`, so that a receiver that names a static still emits `ADA.as_str()` and not `(*ADA).as_str()`. It chooses the same role for a trait method from the method's `ReceiverKind`.

### Probes

Each probe ran on `main` at `47c45fd50` and on the prototype. "Lints" counts the `needless_borrow` warnings.

| Probe | `main` | Prototype | Lints |
| --- | --- | --- | --- |
| `(as-str (at (:tags p) 0))` | `(&p.tags[0]).as_str()` | `p.tags[0].as_str()` | 1 to 0 |
| `by_value_template_on_indexed_element`, the user template `"{0}.into_iter().count()"` on `(at rows 0)` | `(&rows[0]).into_iter().count()`, prints 3 | the same | 0 to 0 |
| the trait method `(size (at crates 0))` with a `(ref self)` receiver | `(&crates[0]).size()` | `crates[0].size()` | 2 to 0 |
| 12 prelude calls on an indexed element | `(&rows[0]).trim()` | `rows[0].trim()` | 12 to 1 |
| `(clone (at items 0))` in a generic function, called with `(ref string)`, `int` and `string` elements | `(&items[0]).clone()` | `items[0].clone()`, the same output | 1 to 0 |
| the user template `"{0}.len()"` with no marker | `(&names[0]).len()` | the same | 1 to 1 |

### Limits

- **A wrong marker fails in rustc.** `"{&0}.into_iter().count()"` on `(at rows 0)` fails with `E0508`, as it does on `main` today. The marker is a claim by the template's author, as the template's type is.
- **`split` keeps its borrow.** A clause must borrow each argument as its template does (`L0247`). The template of `split` passes `{0}` to a function and its clauses call a method on `{0}`, so `(split (at rows 0) "d")` still emits `(&rows[0]).split("d")`.
- **A user template with no marker keeps the lint.** Its author adds the marker to remove the borrow.
- **A by-value template on a field or a local is a separate bug.** `(count-items (:items s))` emits `s.items.into_iter().count()` and fails with `E0507`, on `main` and on the prototype. The marker makes a fix possible, because a receiver without it could keep its `&` there too.

## Decision

The project owner chose the receiver marker on 2026-12-22 (decision rm-7893, option `receiver-marker`). Prelude templates whose method borrows its receiver write `{&0}` before the method. A trait method needs no marker, because its signature states the receiver. A template that writes `{0}` keeps the `&`.

The project owner added an exception for trait methods on 2026-12-25 (decision rm-01b1, option `path-for-built-in-types`). Without the `&`, Rust can pick a method of its own that has the trait method's name. With a trait method `round` on `float`, `xs[0].round()` runs Rust's `f64::round` and prints 7, where the trait method gives 107.4. A `(ref self)` trait method on an indexed element therefore names its trait when the element has a type from Rust, as in `Shaped::round(&xs[0])`. On a struct or an enum of the program it stays `crates[0].size()`.

The same holds when the element's type is a type parameter. Rust gives every type an `into`, and a bound such as `Ord` adds methods such as `max`, so `items[0].into()` can run Rust's method. The call emits `Doubled::into(&items[0])`.

The project owner extended the exception to the program's own types on 2026-12-26 (decision rm-9e70, option `path-on-shared-name`). A call on a struct or an enum names the trait when the method has the name of a method of a trait that Rust's prelude brings into every file, such as `Into`, `Ord` or `Iterator`. With a trait method `into` that doubles a copy struct of weight 21, `crates[0].into()` runs Rust's `Into::into` and gives 21, where `Doubled::into(&crates[0])` gives 42. The name alone decides, so a struct that does not implement the Rust trait gets the longer form too. The compiler holds the list of names, and a test compares the list with the installed Rust. The rejected list below is a different one: it would say which of Rust's methods borrow, for every type and crate.

The same fault exists between two traits of the program, so the exception covers them too (ruling rm-24d9, which extends decision rm-9e70). With a trait `graded` whose `grade` takes `self` and a trait `shaped` whose `grade` takes `(ref self)`, both in scope in one emitted Rust module, `crates[0].grade()` runs `Graded::grade`, because Rust tries the by-value receiver first. A call on a struct or an enum therefore names its trait when another trait in scope in that module has a method with a receiver and the same Rust name, as in `Shaped::grade(&crates[0])`. A trait is in scope in the module that defines it and in each module where the emitter writes a `use` of it. The names alone decide here too. In a module where no other such trait is in scope, the call stays `crates[0].grade()`.

A call that names its trait does not dereference its argument as a method call does. The emitter therefore writes the dereferences, through every `ref` and `mut` layer of the element and through the `box` of a boxed trait, so that the trait gets one borrow of the value that implements it. A `(ref (mut string))` element emits `Shaped::size(&**xs[0])`. The type beneath the layers decides whether the call names its trait.

A type parameter can have the Rust name of the trait, and inside its function the bare name then means the parameter. In `fn f<Item>(names: &[String])`, rustc refuses `Item::size(&names[0])`. The call then writes `self::Item::size(&names[0])`, which reaches a trait that the module defines and one that it imports with `use` (ruling rm-252a). Where no type parameter has the name, the path stays short.

A `(mut self)` trait method takes no path, because `Showing::extend(&mut xs, xs.len())` borrows `xs` before the argument reads it, and rustc refuses the read. The project owner chose a new name for such a method instead (decision rm-0471, option `rename`). `(extend! xs (len xs))` emits `xs.showing_extend(crate::rt::length(xs.len()))`, and the trait holds the method under that name. [Names of methods that change their receiver](../docs/language/traits.md#names-of-methods-that-change-their-receiver) states when a method takes one.

A marked receiver takes its type as an unmarked one does, so `(clone (ref r))` is a `string` for `r : (ref string)` with a `"{&0}.clone()"` template as with a `"{0}.clone()"` one.

## Rejected options and why

- **A receiver kind that the prelude states:** it says what `{&0}` already says, in a second place and with a new clause that every template author must learn.
- **Accept the borrow:** the emitted Rust stays unlike hand-written Rust, and each user who runs Clippy on it sees the warning.
- **Drop the `&` from every indexed receiver:** `by_value_template_on_indexed_element` fails with `E0508`.
- **Read the receiver from the template's `(ref ...)` parameter:** `count-items` has that parameter and calls a by-value method.
- **List Rust's borrowing methods in the compiler:** the list restates in Rust what the prelude knows, and it cannot cover a user's crate.

## Rule

[docs/language/arguments.md: Call sites](../docs/language/arguments.md#call-sites)
