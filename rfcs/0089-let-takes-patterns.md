# RFC 0089: `let` takes patterns

**Status:** Proposed
**Date:** 2026-12-21

## Problem

A program binds a value with one of three forms:

- `let` binds names: `(let (total (+ a b)) ...)`.
- `let-match` binds the parts of a value with patterns: `(let-match ((pair word count) entry) ...)`.
- `let-try` binds the value inside a `result` or an `option`, and returns the failure: `(let-try (n (parse text)) ...)`.

All three take the binding list of `let`, and all three emit Rust `let` statements. The user learns three names for one statement and picks among them by what the value holds, not by what the program does. A list that needs a pattern for one binding and a plain name for the next must still be a `let-match`, and a list where one value can fail and another cannot needs `let-try` around a `let`, or a `try` written by hand in a `let`.

`let-try` adds nothing that `try` does not already say. `(let-try (a (parse left)) ...)` is `(let (a (try (parse left))) ...)`, and the second spelling shows which value can fail.

`let-match` reports a pattern that some value fails in terms of a form the user did not write. Today `(let-match ((some x) (some 1)) (println x))` prints:

```text
error[L0433]: non-exhaustive `match`
 --> check/let_match_refutable.knv:2:3
  |
2 | /   (let-match ((some x) (some 1))
3 | |     (println x)))
  | |________________^ this `match` does not cover every value
  |
  = note: missing 1 pattern: `none`
  = help: add an arm for each missing pattern
  = note: run `knave doc L0433` for an explanation
```

The program holds no `match`, the label covers the whole form instead of the pattern, and the help asks for an arm that the form has no place for.

Roadmap item 495 (issue #592) folds the three forms into `let`: `let` takes a pattern wherever it takes a name, and `let-try` becomes `try` on the value. The emitted Rust stays the same. This RFC gives `let`'s pattern grammar, how a pattern that some value fails is reported, and the `try` spelling that replaces `let-try`.

## Options

### Where the pattern is bound

#### A. `let` expands each pattern to a one-arm `match`

`let` takes over `let-match`'s expansion. A pair whose binder is a name stays a `local`. A pair whose binder is a pattern becomes a one-arm `match` around the rest of the list and the body.

```lisp
(let ((pair word count) entry
      total (+ count 1))
  (println word total))
```

expands to

```lisp
(do (match entry
      ((pair word count)
       (local total (+ count 1))
       (println word total))))
```

The kernel does not change. A pattern that some value fails stays the `L0433` above, because the checker sees only a `match`.

#### B. `local` takes a pattern in its binder position

The kernel's `local` takes a pattern where it takes a name today: `(local (pair word count) entry)` binds `word` and `count` for the rest of the enclosing body. A bare name is the pattern that binds the whole value, so every `local` that compiles today means the same. `let` stays the macro it is, one `local` per pair inside a `do`, and passes each binder through.

```lisp
(let ((pair word count) entry
      total (+ count 1))
  (println word total))
```

expands to

```lisp
(do (local (pair word count) entry)
    (local total (+ count 1))
    (println word total))
```

The core IR's local binding holds a pattern. The checker checks it as it checks the pattern of a `match` arm, binds its names for the rest of the body, and runs the coverage check of `match` on the one pattern. The ownership and loan stages read the binders as `match` binders, so the rules that `docs/language.md` states for a `let-match` binder hold for each binder of a `let` pattern. The emitter writes `let <pattern> = <value>;`, the Rust that a sure one-arm `match` emits today.

This adds no kernel form. It widens the binder position of an existing one, as RFC 0087 widened `set-at!` to the empty path.

### The pattern grammar

#### A. A binder is a pattern of `match`, or a name with its type

Each binder in the list is one of:

- a bare name, which binds the value, unless it names a case with no payload of the value's type, as in a `match` arm;
- `_`, which binds nothing;
- a literal;
- a case pattern, `(case pattern...)` or `(case :field pattern...)`, short or qualified;
- a struct pattern, `(type-name pattern...)` or `(type-name :field pattern...)`;
- a name with its type, `(name type)`, as today.

Patterns nest as they do in a `match` arm, with the same labels and the same errors, `L0460` to `L0463`.

A two-item list whose head names a struct or a case is a pattern. Any other two-item list whose head is a name is a name with its type. This is the test that `let-match` makes today with the code built-in `pattern-head?`, and the expander can make it because it resolves every struct and case name before the checker runs. So `(count usize)` binds `count` as a `usize`, and `(meters 5)`, for a case `meters`, is a pattern.

The same test decides the binding list errors of `let`. A binder of two items whose second item is a literal, as `(a 1)`, is a name and its value in their own parentheses, `L0336`, only when its head names no struct or case. So `(let ((meters 5) length) ...)` is a pattern, and `(let ((a 1) (b 2)) ...)` keeps its `L0336`.

#### B. A pattern always sits in a marker, as `(match pattern)`

Each pattern binder is wrapped, as `(let ((match (pair word count)) entry) ...)`, so a binder reads without the struct and case test.

### How a pattern that some value fails is reported

#### A. Keep `L0433`

The report stays the non-exhaustive `match` shown under Problem.

#### B. A new code, labeled at the pattern

The checker reports a pattern that some value of the bound type fails with a new code of the type stage. The primary label falls on the pattern. A note lists the missing patterns, as `L0433` lists them. The help rewrites the binding as a `match` that handles each missing pattern, with `...` for the bodies the user must write. The title names no form, so the same report serves `let` and `local`:

```text
error[L04xx]: this pattern does not match every value
 --> src/main.knv:2:9
  |
2 |   (let ((some x) (lookup table key))
  |         ^^^^^^^^ `none` does not match this pattern
  |
  = note: a binding takes only a pattern that every value of its type matches
  = help: match the value and handle the missing pattern:
          (match (lookup table key)
            ((some x) ...)
            (none ...))
```

A literal pattern on a number or a string is never sure, so `(let (0 n) ...)` gets this report with `_` as the missing pattern.

#### C. Accept a pattern that some value fails, with an `else` body

`let` takes a body to run when the pattern fails, as Rust's `let ... else`. This is new syntax for a new feature, not a fold of the existing forms.

### The `try` spelling that replaces `let-try`

#### A. `try` on the value

Each value that can fail is written `(try value)`. `try` is a kernel form already, and `let-try` expands to exactly this.

#### B. `try` on the binder

`(let ((try n) (parse text)) ...)`: `try` becomes a pattern that unwraps the value and returns the failure.

#### C. Keep `let-try`

`let-try` stays beside a `let` that takes patterns.

### Before and after

`let-match`:

```lisp
;; before
(let-match ((pair word count) (pair "apples" 3)
            (point x _) p
            total (+ x count))
  (println word)
  (println total))

;; after
(let ((pair word count) (pair "apples" 3)
      (point x _) p
      total (+ x count))
  (println word)
  (println total))
```

Both emit the same Rust:

```rust
let (word, count) = ("apples", 3_i64);
let Point { x, .. } = p;
let total = x + count;
println!("{}", word);
println!("{}", total)
```

`let-try`:

```lisp
;; before
(type add-parsed
  (fn ((ref str) (ref str)) (result int (parse-error int))))

(defn add-parsed (left right)
  (let-try (a (parse left)
            b (parse right))
    (ok (+ a b))))

;; after
(defn add-parsed (left right)
  (let (a (try (parse left))
        b (try (parse right)))
    (ok (+ a b))))
```

Both emit the same Rust:

```rust
fn add_parsed(left: &str, right: &str) -> Result<i64, std::num::ParseIntError> {
    let a: i64 = left.parse::<i64>()?;
    let b: i64 = right.parse::<i64>()?;
    Ok(a + b)
}
```

A pattern and a `try` join in one list, which no old form could write. Here `split-pair` is a program function that returns a `result` of a pair, and the Rust is a sketch, not checked output:

```lisp
(let ((pair key value) (try (split-pair line))
      count (try (parse value)))
  (ok (pair key count)))
```

```rust
let (key, value) = split_pair(line)?;
let count: i64 = value.parse::<i64>()?;
Ok((key, count))
```

A pattern that some value fails:

```lisp
;; before
(let-match ((some x) (lookup table key))
  (println x))

;; after
(let ((some x) (lookup table key))
  (println x))
```

Before, the program gets the `L0433` under Problem. After, it gets the report of option B above, labeled at `(some x)`.

## Recommendation

Bind with option B, `local` takes a pattern. Take grammar A and report B. Replace `let-try` with spelling A, `try` on the value.

- **`local` takes the pattern** because only the checker knows whether a pattern is sure, and it can say so in the user's terms only if it sees a binding. A macro sees no types, so `let` cannot tell `(pair a b)`, which every value matches, from `(some x)`, which `none` fails. Under binding option A the checker sees a one-arm `match` and must either report a `match` the user did not write or recognize the `match` that the prelude's `let` builds, which `AGENTS.md` forbids. Binding option B adds no kernel form, and it gives `local` the same reach, so the steps of a function body destructure without nesting: `(local (pair a b) (split line))`.
- **Grammar A is the pattern grammar of `match`**, so the user learns one grammar for both forms. The struct and case test already separates a pattern from a typed name in `let-match`, so no program that uses `let` or `let-match` today changes meaning. The one name it takes from the user is a binder whose head names a struct or a case, which cannot carry a written type: such a binding writes `(the type value)` instead.
- **Report B labels the pattern the user wrote, names no form the user did not write, and gives a fix that compiles once the bodies are filled.** It replaces a report that names a `match` and asks for an arm.
- **Spelling A is already the language.** It adds no form and no rule, it marks the one value that can fail and not the whole list, and it joins a pattern in the same pair.
- **`loop` keeps names.** A `loop` binder is a parameter of the `fn` that `recur` calls, and `fn` parameters stay names. A pattern in a `loop` list stays `L0212`, expected a name, as `(loop ((pair a b) (pair 1 2)) a)` reports today. Patterns in parameters are a separate design.
- **`let-match` and `let-try` are deleted with no alias**, per decision rm-0527 and `AGENTS.md`. `try->` stays: it threads calls and binds no names.

The build lands in three pull requests, one per build criterion of item 495:

1. `local` takes a pattern, with report B, its explanation, and its fixtures. `let-match` expands to `let`, so its fixtures show report B and the emitted Rust does not change.
2. `let` documents patterns, every `let-match` moves to `let`, and `let-match` is deleted. That is 101 uses in 50 files, the prelude, the fixtures, the corpus entries, `docs/` and `skills/writing-knave/SKILL.md` among them.
3. Every `let-try` moves to `let` with `try` on each value, and `let-try` is deleted. That is 45 uses in 21 files.

Each pull request runs `knave fmt` over the paths it changes, because a `let` header is shorter than a `let-match` or `let-try` header, which moves lists across the width limits.

## Decision

<Recorded after the project owner decides.>

## Rejected options and why

- **Binding option A, a one-arm `match`:** the checker cannot report a pattern that some value fails in the user's terms without depending on how the prelude's `let` expands.
- **Grammar B, a marker around each pattern:** it adds a word to every pattern binding for a case the struct and case test already decides, and it makes the binder of `let` read unlike the pattern of a `match` arm.
- **Report A, `L0433` as it is:** it names a `match` the program does not hold, labels the whole form, and asks for an arm that `let` has no place for.
- **Report C, an `else` body:** it is a new feature, not a fold of the old forms. A later item can add it on top of report B, which it would turn into a help.
- **Spelling B, `try` on the binder:** it makes a pattern run control flow, and a `try` pattern nested in another pattern has no Rust that keeps `let <pattern> = <value>?;`.
- **Spelling C, keep `let-try`:** it keeps a second form for what `try` already says, against the item's one binding form.

## Rule

[docs/language.md: Bodies](../docs/language.md#bodies)
