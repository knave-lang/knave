# RFC 0089: Call sites borrow owned values for read-only parameters

**Status:** Proposed
**Date:** 2026-12-21

This RFC states the call-site rule that [RFC 0078](0078-one-text-type.md) decision 14 adopts for issue #590, with the example calls and the emitted Rust that RFC 0078 leaves out. It changes no decision of RFC 0078. Every "today" output below comes from `knave emit` or `knave check` built from `main` at `59561cea0`.

## Problem

Issue #590 asks that a call which passes an owned value to a `(ref a)` parameter insert the borrow, so that a caller never writes `(ref x)` or `as-str` for a parameter that only reads. Moves and mutable borrows stay as they are, and the compiler inserts no clone and no conversion.

**Every type but text has this rule today.** The "Call sites" bullet of `docs/language.md: Ownership` says: "An argument is borrowed automatically when the parameter is a reference." With a struct that is not Copy:

```lisp
(defstruct order :id int :lines (vec int))
(defn total (o) (sum (:lines o)))
(defn main ()
  (let (o (->order :id 7 :lines (vec 3 4)))
    (println (total o))))
```

```rust
fn total(o: &Order) -> i64 {
    crate::prelude::iterator::sum(o.lines.iter().copied())
}
...
    println!("{}", total(&o))
```

**Owned text is the exception.** An owned text value at a view parameter is `L0401` today:

```lisp
(defn shout (s) (upper-case s))
(defn main ()
  (let (owned (str "bo"))
    (println (shout owned))))
```

```text
error[L0401]: mismatched types
 --> text.knv:4:21
  |
4 |     (println (shout owned))))
  |                     ^^^^^ expected `str`, found `(own str)`
```

The caller must write `(shout (as-str owned))`, which emits `shout(owned.as_str())`, and a written `(ref owned)` is `L0401` as well. The cause is the "Adjustment" bullet of `docs/language.md: Ownership`, whose first sentence ends: "or shrinks a borrow's referent from a vector to its slice, or a shared borrow's referent from `string` to `str`." The `str` adjustment shrinks a borrow that already exists. It never adds the borrow, because the checker sees `(own str)` and `str` as two types and rejects the call before any adjustment runs.

## Options

### A. One rule for every type, text included (recommended)

A call inserts a shared borrow of an argument exactly when all three conditions hold:

1. The argument's value is owned: its type at the call is not a reference. A local, a field read that yields an owned value, a call's result and a constructor are all owned values; a parameter that the function itself takes by reference is not.
2. The argument is not written `(ref x)`, `(mut x)` or `(deref x)`. A written borrow meets the parameter as written, by today's rule.
3. The parameter's mode at this call is a shared reference: a written `(ref a)`, or an inferred parameter whose body only reads it. For text, a view slot is this mode: RFC 0078 section 1 makes a read-only text parameter a view, `&str`, and its flow table says that owned text meeting a view slot is "a borrow of the value's place, `&owned`, which the loan rule tracks."

The inserted borrow is written `&x` in the emitted Rust. The one exception is text at a non-receiver `(ref str)` position of a `rust` form, where RFC 0078 decision 20 writes the view node `x.as_str()` because Rust may make that position generic. A receiver takes no node, as Rust borrows it.

After RFC 0078, the text program above checks and emits:

```lisp
(defn shout (s) (upper-case s))
(defn main ()
  (let (owned (str "bo"))
    (println (shout owned))))
```

```rust
fn shout(s: &str) -> String {
    s.to_uppercase()
}

fn main() {
    let owned = "bo".to_string();
    println!("{}", shout(&owned))
}
```

Rust's deref coercion makes `&String` meet `&str`, so the call writes no `.as_str()`. An owned temporary is borrowed the same way, as a struct constructor is today: `(shout (str "b" 1))` emits `shout(&format!("b{}", 1_i64))`, and `(total (->order :id 8 :lines (vec 1)))` emits `total(&Order { id: 8, lines: vec![1_i64] })` today.

A parameter that shares its type variable with another argument follows the same rule. Today, with `(type heavier (where ((a partial-eq)) (fn ((ref a) (ref a)) bool)))`, `(heavier o (ref p))` emits `heavier(&o, &p)`. Text at such a position takes no view node under RFC 0078 decision 20, so `&owned` passes as `&String`, and decision 19's table decides the parameter.

**An owned parameter is unchanged.** The argument moves. Today and after this RFC:

```lisp
(defn archive (o) (vec o))
(defn main ()
  (let (o (->order :id 7 :lines (vec 3 4)))
    (println (count (archive o)))))
```

```rust
fn archive(o: Order) -> Vec<Order> {
    vec![o]
}
...
    println!("{}", crate::rt::count(archive(o).iter()))
```

The same holds for text: `(defn keep (s) (vec s))` takes `s: String`, and `(keep owned)` emits `keep(owned)`, a move with no clone. A later use of `owned` is `L0501`.

**A mutable borrow is unchanged.** Today and after this RFC:

```lisp
(defn add-line! (o price) (push! (:lines o) price))
(defn main ()
  (let (o (->order :id 7 :lines (vec 3 4)))
    (add-line! (mut o) 5)))
```

```rust
fn add_line(o: &mut Order, price: i64) {
    o.lines.push(price)
}
...
    let mut o = Order {
        id: 7,
        lines: vec![3_i64, 4_i64],
    };
    add_line(&mut o, 5)
```

The rule inserts only shared borrows, so it never changes a `mut` parameter or a written `(mut x)`.

### B. Keep text out

Owned text at a view parameter stays `L0401` with the `as-str` help, and every other type keeps today's rule. RFC 0078 decision 5 removes `as-str`, so under this option a caller would have no spelling for the call at all, or would need `(ref owned)` to become valid for text alone. Either way text keeps an exception to a rule every other type follows.

### C. Insert a clone or a conversion when the argument cannot be borrowed

The compiler would write `owned.clone()` or `owned.to_string()` where a borrow does not fit. "NEVER emit a clone or an allocation that the source does not write" forbids it, and issue #590 rules it out.

## Recommendation

Option A. It is RFC 0078 decision 14(a) stated as one call-site rule: text stops being the exception, and no rule is added for text alone.

### The loan rule

An inserted borrow is a loan, exactly as a written `(ref x)` is. The ownership stage marks the argument `Borrow::Shared`, and `Passing::of` (`src/ownership/loans/argument_passing.rs:43-57`) lends its place for the call. The loan ends with the call unless the call's result holds it, which the loan rule already decides from the callee's regions. A result that keeps the loan makes a later move of the place `L0519` and a later change `L0518`. Today, with `archive` as above:

```lisp
(defn lines-of (o) (:lines o))
(defn main ()
  (let (o (->order :id 7 :lines (vec 3 4)))
    (local ls (lines-of o))
    (println (count (archive o)))
    (println (len ls))))
```

```text
error[L0519]: `o` moves while `ls` still borrows it
6 |     (local ls (lines-of o))
  |                         - `ls` borrows `o` here
7 |     (println (count (archive o)))
  |                              ^ `o` moves here
```

After RFC 0078, text meets the same check with no new code: `(local w (trim owned))` lends `owned` to `w`, and `(set! owned (str "x"))` before the last use of `w` is `L0518`. RFC 0078 section 3 requires that `TextRewrite` run before `LoanFacts`, so the loan walk sees the inserted `Shared` borrow, and it adds a `--print-loans` test of an owned local lent to a view parameter.

**The borrow of a temporary.** A borrowed temporary whose borrow a function returns reaches rustc today. With `(defn fresh-lines () (lines-of (->order :id 7 :lines (vec 3 4))))`, `knave check` exits 0 and rustc reports `E0515`. RFC 0078 decision 10 orders its text rewrite after the pull requests that close this class, because auto-borrowing owned text makes it easier to reach for text.

### The one text type

The rule needs RFC 0078's one text type and adds nothing to it. The checker sees one type, `str`, so a call that passes owned text to a view parameter type-checks. The ownership stage decides each slot's representation. Where an owned value meets a view slot, that stage inserts the borrow by this rule. Where it meets an owned slot, the value moves. Where a view that is not `'static`, or a lent value, meets an owned slot, the value is `L0503` with the help `(str x)`. The compiler never writes `.to_string()` for it.

### The trade-off of issue #590

A callee's body decides an inferred parameter's mode, so an edit that makes the callee store its parameter turns its callers' borrows into moves, and a later use in a caller becomes `L0501`. RFC 0078 decision 14(a) gives `L0501` a note at such a move, for every type: the note names the callee's parameter and the use in its body that made the parameter owned. RFC 0078's PR 3 builds the note. Today the note is absent: `(archive o)` before `(total o)` reports only the move and the `(clone o)` help.

### What changes in `docs/language.md`

The sentence that changes is the first sentence of the "Adjustment" bullet in `docs/language.md: Ownership`:

> Wherever a value meets an expected type, the compiler adds one borrow, removes extra borrows, copies a Copy value of 16 bytes or less out of a borrow, or shrinks a borrow's referent from a vector to its slice, or a shared borrow's referent from `string` to `str`.

Its last clause becomes: "or shrinks a borrow's referent from a vector to its slice. Owned text that meets a view takes one shared borrow, so `(shout owned)` emits `shout(&owned)`." The "Call sites" bullet's first sentence, "An argument is borrowed automatically when the parameter is a reference," then holds for text with no change. RFC 0078's PR 5 makes the edit, in the commit that removes `as-str`, together with the bullet's sentences on `as-str` at a closure result and at a shared type variable.

## Decision

<The project owner's decision, recorded after the decision.>

## Rejected options and why

- **B, keep text out:** text keeps an exception that no other type has, and RFC 0078 removes the only spelling it would leave.
- **C, insert a clone or a conversion:** it emits an allocation that the source does not write.

## Rule

[docs/language.md: Ownership](../docs/language.md#ownership), [8.1 References at call sites](../docs/language.md#81-references-at-call-sites)
