# RFC 0100: A number literal follows every use of its function

**Status:** Proposed
**Date:** 2026-12-23

Each output marked "before" comes from `bb44ae28f`, a head of pull request #1031, which has since merged. Each output marked "after" comes from a prototype on that commit, `reports/literals-follow-every-use.prototype.patch`. Each emitted Rust block is prototype output unless the text says otherwise.

## Problem

A plain function without a number literal works for each number type that its callers pass. A literal in its body removes that:

```lisp
(defn bar (x) (+ 1 2 3 x))
(defn foo (x) (bar x))
(defn main () (prn (foo 5)) (prn (bar 55.5)))
```

Before:

```text
error[L0401]: mismatched types
 --> bar.knv:3:39
  |
3 | (defn main () (prn (foo 5)) (prn (bar 55.5)))
  |                                       ^^^^ expected `int`, found a float
```

[docs/language.md: Literals](../docs/language.md#literals) states the cause: "Without a signature, a literal never makes a function generic". The user must write `(type bar (where ((a number)) (fn (a) a)))`, although the compiler already knows both types. The project owner rejected each help text for this error, because the error itself is the fault (decisions rm-1ce0 and rm-b5a2).

## The rule

**A number literal takes its type from the uses of its function. If the uses agree, the literal has that one type. If they disagree, the type becomes a type parameter of the function.**

1. **What counts.** The rule covers each open literal type that appears in the function's parameters or result, at any depth, so `(vec a)` counts. A use is a call or a function value. A use inside another function without a signature counts once for each type that its own callers pass, and not at all if nothing calls it, as #1031 traces it.
2. **Agree.** One type, or no use, gives what the function has today: that type, or the default `int` or `float`.
3. **Disagree.** Two or more types, or a type parameter that a written signature passes on, give a type parameter bounded by `number`, or by `floating` when the literal is a float. Every other bound comes from the body, as in a function without a literal.
4. **Each type decides alone.** In `(defn note (x) (println (+ x 1)) 0)`, two types for `x` leave the result `0` an `int` when its uses agree.
5. **Each literal must fit each type that the uses pass.** Otherwise it is `L0406`, and [Literals that do not fit](#literals-that-do-not-fit) says where the error points. The other types that `number` allows do not matter, because no use passes them.
6. **A bound around a nested literal type settles it.** If `(vec a)` needs a trait and `a` is an open literal type, `a` takes its default, as today. No bound on `a` alone could state that need.

A literal type that reaches neither a parameter nor the result still takes its default. A `def` and a closure bound by `let` have one type, with or without a literal, so two number types stay `L0401` there.

| Literal in | Program | Uses | After |
| --- | --- | --- | --- |
| arithmetic | `(defn bar (x) (+ 1 2 3 x))` | `int`, `float` | `11`, `61.5` |
| a comparison | `(defn big? (x) (> x 100))` | `int`, `float` | `false`, `false` |
| a result | `(defn port () 80)` | `u16`, `int` | `80`, `80` |
| a call to another function | `(defn twice (x) (inc (inc x)))` | `u8`, `float` | `3`, `4.5` |
| a closure in the body | `(defn next (x) (let (step (fn (y) (+ y 1))) (step x)))` | `int`, `float` | `2`, `2.5` |
| a closure over items | `(defn any-big? (xs) (any? (iter xs) (fn (x) (> x 3))))` | `(vec int)`, `(vec float)` | `true`, `false` |
| a pattern | `(defn name-of (x) (match x (0 "zero") (1 "one") (_ "many")))` | `int`, `u8` | `one`, `zero` |
| a recursive group | `ping` and `pong`, which call each other with `(- x 1)` | `int`, `float` | `0`, `-0.5` |

The prototype compiled and ran each row. Before, each row is `L0401`.

## Options

### One generic function

The function takes a type parameter, as a function without a literal does. The emitter already writes this for a written signature.

```lisp
(defn bar (x) (+ 1 2 3 x))
```

```rust
fn bar<A: crate::rt::Number>(x: A) -> A {
    A::from_literal(1) + A::from_literal(2) + A::from_literal(3) + x
}

fn foo(x: i64) -> i64 {
    bar(x)
}
```

`Number` requires `Copy`, so the function has no clone and no allocation. In release builds, arithmetic and loops compile to the same machine code as the hand-written copies below. A `match` on number patterns has a small cost. Debug builds are slower. Decision rm-fd9f records these results, from hand-written Rust.

Two places need new emission. Both fail in rustc today for a written signature too.

A number pattern on a type parameter becomes a guard, because Rust accepts no literal pattern there (`E0308`):

```rust
fn name_of<A: crate::rt::Number>(x: A) -> &'static str {
    match x {
        number if number == A::from_literal(0) => "zero",
        number if number == A::from_literal(1) => "one",
        _ => "many",
    }
}
```

A call writes the type argument when the parameter appears only in the result and nothing around the call fixes it (`E0283`), as `port::<i64>()` in `println!("{}", port::<i64>())`. The prototype writes it at every such call. The build writes it only where Rust needs it.

### One copy for each number type

Decision rm-9c26 chose this for field readers. This Rust is written by hand:

```rust
fn bar_int(x: i64) -> i64 {
    1 + 2 + 3 + x
}

fn bar_float(x: f64) -> f64 {
    1.0 + 2.0 + 3.0 + x
}
```

| | One generic function | One copy for each type |
| --- | --- | --- |
| Rust source for `n` types | one function | `n` functions, and `n` of each generic caller |
| Names at a call | `bar`, as the source writes | `bar_int`, a name the source never wrote |
| Literals | `A::from_literal(1)` | `1` |
| `(defn add (x y) (+ x y))` beside it | the same shape | another shape for the same kind of function |
| A written type parameter that passes its type on | works | needs copies of the written function too |
| Release build | the same machine code for arithmetic and loops, a small cost for a `match` on number patterns | the baseline |
| Debug build | slower | the baseline |

Field readers copy because Rust has no trait for a field whose type differs between structs. Number types already share `Number`, so that reason does not apply here.

### Keep the error

The user writes the `type` line. Decision rm-b5a2 already rejects this.

## Recommendation

**Emit one generic function.** The project owner accepted this in decision rm-fd9f. A function with a literal then has the same type and the same Rust shape as one without, which removes a rule in place of adding one.

### Literals that do not fit

**`L0406` points at the call that brings in the type, with a label on the literal.** This is the option `always-at-call`. The owner has not chosen it yet, and [Decision](#decision) lists the other two.

1. **One caller or many.** The place is the same for both, so a new call whose type fits never moves the error.
2. **The mark is on the argument that brings the type.** That is the first argument whose parameter holds the literal's type and that does not consist of number literals alone, as `5` and `(+ 1 2)` do. If no argument brings the type, it comes from the use of the result, and the mark is on the call.
3. **In a chain, the mark is at the first call that passes a concrete type.** One note for each step names the path.
4. **One error for each literal and type,** at the first bad call in source order. The entry file comes before the modules it imports.
5. **If no call brings the type, the mark is at the literal.** That holds for `(the u8 300)`, for a signature that says `u8`, for a body that fixes the type, and for a literal that does not fit its own default.

`(defn add-big (x) (+ x 300))`, called with `5` and with `(the u8 5)`:

```text
error[L0406]: the literal `300` does not fit in `u8`
 --> many.knv:2:55
  |
1 | (defn add-big (x) (+ x 300))
  |                        --- out of range for `u8`
2 | (defn main () (println (add-big 5)) (println (add-big (the u8 5))))
  |                                                       ^^^^^^^^^^ this argument is `u8`
```

Without the call with `5`, the page marks the same argument. Today it marks `300` alone.

When the result brings the type:

```text
error[L0406]: the literal `300` does not fit in `u8`
 --> result.knv:2:28
  |
1 | (defn port () 300)
  |               --- out of range for `u8`
2 | (defn main () (let ((p u8) (port)) (println p)))
  |                            ^^^^^^ this call of `port` gives `u8`
```

Through a chain:

```text
error[L0406]: the literal `300` does not fit in `u8`
 --> chain.knv:3:31
  |
1 | (defn add-big (x) (+ x 300))
  |                        --- out of range for `u8`
2 | (defn twice (x) (add-big (add-big x)))
3 | (defn main () (println (twice (the u8 5))))
  |                               ^^^^^^^^^^ this argument is `u8`
  |
  = note: `twice` passes `x` to `add-big`
```

The note reads `` `twice` calls `add-big` `` when the argument is not a plain parameter, as in `(add-big (+ x 1))`.

Other cases follow from the five points:

| Case | Mark |
| --- | --- |
| a local, `(let (n (the u8 5)) (add-big n))` | `n` in the call: "this argument is `u8`". It is the same when a later use fixes `n`. |
| a function value, `(run add-big)` where `run` takes `(fn (u8) u8)` | `add-big`: "this use of `add-big` takes `u8`" |
| a written type parameter, `(add-big x)` inside `go`, whose signature says `(a number)` | `x`: "this argument is `a`, which can be `i8`". The callers of `go` do not matter, because its signature promises every number type. |
| a number pattern, `(match x (300 "big") (_ "many"))` | the argument in the call, with the label on the pattern |
| a bare literal that takes its default, `(f 5)` where `f` holds `9999999999999999999` | the literal in `f`, because no call brings `int`. `(f (the int 5))` marks the argument. |

One case is less exact. When only the use of the result asks for the default type, as `(the int (f 5))` does, the mark is on the literal, because the typed program does not tell this from a default.

Today, a number pattern that does not fit passes the check, as in `(match (the u8 7) (300 "big") (_ "small"))`. The build refuses it, at the pattern when no call brings the type.

`(defn half (x) (+ x 1.5))`, called with `5.0` and with `(the int 5)`, stays `L0401` at the call, because a float literal never becomes an integer. The page keeps today's text:

```text
error[L0401]: mismatched types
 --> misfit3.knv:2:51
  |
2 | (defn main () (println (half 5.0)) (println (half (the int 5))))
  |                                                   ^^^^^^^^^^^ expected a float, found `int`
```

The build adds a note that names the cause, which the prototype does not print: `` `half` takes a float, because it uses `x` with the literal `1.5` ``.

**How the compiler knows the call.** Types alone do not say it: once every caller agrees on `u8`, the next check run sees only a `u8` in the body. The prototype therefore checks each literal on the run that finds the uses, before any type is fixed for the function.

- `InstantiationReport::collect_callee` in `src/types/pinning.rs` keeps the call and the argument that brings each literal type in `UseSite`.
- `UseResolution` in `src/types/function_uses/` visits callers first. It now keeps, for each literal type, the first place that brings each type and the path from there.
- A new check in `src/check.rs` compares each literal and number pattern with those places after each run. The range check in `Finalizer` stays for literals that no call reaches.

**Functions that read a field** need more. In `(defn later (x) (+ (:age x) 300))`, a call passes a struct, and the struct's field brings the `u8`. When only one struct has `:age`, the read itself fixes the type today, so no call is known and the mark is at the literal. A second struct would then move the error to the call. To keep one place, the build must follow the struct from the call in both cases. This is not in the prototype, because #1044 is not merged. RFC 0077 needs an amendment, which the build items list.

### The prompt

The prompt checks its buffer as a file, so the rule needs nothing new there. A line that runs one expression checks alone with the definitions, so `(bar 5)` and then `(bar 55.5)` already work today. The rule changes a definition that brings the second type:

```text
> (defn bar (x) (+ 1 2 3 x))
> (defn a () (println (bar 5)))
> (defn b () (println (bar 5.5)))
> (a)
11
> (b)
11.5
```

Before, `b` is rejected with `L0401`. After, `b` joins, `bar` becomes generic, and `a` prints the same value.

When a new definition brings a type that a literal does not fit, the prompt prints the error itself and refuses the definition:

```text
> (defn big (x) (+ x 300))
> (defn b () (println (big (the u8 5))))
error[L0406]: the literal `300` does not fit in `u8`
 --> <input 2>:1:26
  |
1 | (defn b () (println (big (the u8 5))))
  |                          ^^^^^^^^^^ this argument is `u8`
  |
 ::: <input 1>:1:20
  |
1 | (defn big (x) (+ x 300))
  |                    --- out of range for `u8`
```

When an edit of the literal breaks an earlier caller, the edit wins, as any edit does. The prompt warns at the edit, and a later call of the caller is `L0201` with the cause in a note:

```text
> (defn big (x) (+ x 3))
> (defn b () (println (big (the u8 5))))
> (defn big (x) (+ x 300))
warning[L0249]: set aside `b` after `<input 3>`
 --> <input 2>:1:26
  |
1 | (defn b () (println (big (the u8 5))))
  |                          ^^^^^^^^^^ this argument is `u8`
  |
 ::: <input 3>:1:20
  |
1 | (defn big (x) (+ x 300))
  |                    --- out of range for `u8`
  |
  = note: error[L0406]: the literal `300` does not fit in `u8`
  = help: enter `b` again to use it
> (b)
error[L0201]: cannot find `b` in this scope
 --> <input 4>:1:2
  |
1 | (b)
  |  ^ not found in this scope
  |
  = note: `<input 3>` set aside `b`: the literal `300` does not fit in `u8`
```

With the error at the literal, the first case is also an `L0201`, for `big`, because the error then lies in an earlier input.

### Errors, notes and helps

| Text | After |
| --- | --- |
| note `` `x` defaulted to `int`, because `bar` is called with `int` and with `float` `` | gone |
| note `` the result of `port` defaulted to `int`, because uses of `port` take its result as ... `` | gone |
| helps that say to give the function one parameter type or one result type (#1031) | gone |
| `L0401` at a second number type of a function | gone, except an integer that meets a float literal |
| `L0406` | when a call brings the type, marks the call side, with a label on the literal and a note for each step of a chain |

Over the 3,354 fixtures of `check`, `run`, `emit` and the corpus, 38 print one of the notes before and none after. So `LiteralDefault`, `LiteralDefaults`, `ResultLiteralDefault`, `LiteralUses` and their two problems types go. From #1031, the tracing of uses through callers and the pin of each parameter alone stay, because this rule reads them.

## Evidence

**No accepted program changes.** The rule acts only on a literal type that two uses dispute or that a written type parameter reaches. Before, that literal takes its default, so at least one of those uses is an error. The prototype agrees:

- **Kogworks (`95ecb2ea`) and rmap (`17383644`):** `knave emit src/main.knv` prints the same 58,263 and 72,554 lines, byte for byte.
- **Corpus:** all 11 entries emit the same Rust.
- **Fixtures:** 43 of 3,354 print something else, and each of them is an error before.
  - 36 now compile and run.
  - 4 push a text into a literal vector and now say `(vec _)` where they said `(vec int)`.
  - 2 keep an error that no literal causes.
  - 1, `literal_function_parameter_two_uses`, passes the check and then fails in rustc with `E0308`. The same program without a literal, `(defn build-with (constructor year) (constructor "Nissan" year))`, fails the same way before, so the fault is in passing a constructor of a struct that holds a borrow.

An earlier prototype had no clause 6. It broke one fixture whose uncalled function passes `(vec a)` to a trait that only `(vec int)` implements. Clause 6 fixes it.

**Instruction counts.** Callgrind on `knave check src/main.knv`, with the `local` profile. "Off" is the same prototype with the rule switched off.

| Program | Off | On | Change |
| --- | --- | --- | --- |
| Kogworks | 51.06 G | 51.17 G | +0.23% |
| rmap | 77.72 G | 77.87 G | +0.19% |

"Off" was counted on the build just before clause 6 was added. The two builds differ only in that clause.

The tracking for `always-at-call`, counted against the "On" build:

| Program | On | On, with the tracking | Change |
| --- | --- | --- | --- |
| Kogworks | 51.17 G | 51.25 G | +0.16% |
| rmap | 77.87 G | 78.00 G | +0.17% |

With the tracking, Kogworks and rmap still emit the same Rust, and all 3,354 fixtures print what they print without it. No fixture has a call that brings in a misfit, so the build must add them.

The rule adds no check run. It reads the uses that the last open run already collected.

**Not tested:** the heavy test suites, field readers together with this rule (#1044 is not merged), and a project with a library root.

## The three rules of rm-9857

rm-9857 asks later which code settles a function's types. This design does not answer it. Every part below the first row works the same under each answer.

| | Callers settle (today) | Each module settles its own | Each function settles its own |
| --- | --- | --- | --- |
| Uses that the rule reads | every use in the program | uses in the module | none |
| A literal type becomes a type parameter | when those uses disagree | when they disagree, and in the variant that rm-4345 recommends whenever the body allows it | whenever the body allows it |
| Emission, bounds, patterns, type arguments | kept | kept | kept |
| Fit of a literal | checked against the types passed | needs an answer for uses outside the module | needs an answer for every use |

- **The one place that changes** is `InstantiationReport`, which collects the uses.
- **The question that stays open for the last two rules** is `(+ x 300)` in a function whose callers are not known. The compiler can refuse the literal, as a signature with `(a number)` does today, or check it at each use. rm-9857 should compare both.
- **Libraries** already check alone (decision rm-cb47). For them, the uses are those inside the library, so a program never changes a library's type.

## Build items, in order

Pull request #1031, which these items build on, is merged.

1. **Emit a number pattern and a result-only type parameter that Rust accepts.** Covers the guard and the type argument at a call. Both fix a written signature that passes the check and fails in rustc today, so this item stands alone. It also checks the range of a number pattern (`L0406`).
2. **Keep a disputed literal type open.** Covers clauses 1 to 5 for parameters, results and function-typed parameters, the place of `L0406` that the owner chooses, and the removal of the default notes and their types. It rewrites the affected lines of Literals in `docs/language.md`.
3. **Cover a literal type nested in a parameter's type.** Covers clause 6. It also fixes `any-big?` called only with a `(vec u8)`, which is `L0401` today with a single caller.
4. **Name the float literal when an integer reaches it.** Adds the note to `L0401`.
5. **Amend RFC 0077 and give field readers the same rule, after #1044.**
   - A copied reader that calls a plain function with a literal, as `(defn next-age (x) (inc (:age x)))`, must pass each struct's number type on. The last sentence of amended Rule 2.12, "still takes one number type", stops being true.
   - If the owner chooses `always-at-call`, the amendment also replaces "`L0406` once at the literal, with a note that names the struct". The mark moves to the argument that brings the struct, also when only one struct has the field.
   - The build then changes the snapshot of `field_copies_literal_overflow`, which #1044 adds.

## Decision

**Settled by decision rm-fd9f, accepted on 2026-12-24:** a function that takes several number types becomes one generic function, bounded by `Number`. No copy is made for each type.

**Open: where does `L0406` point when a call brings in a type that a literal does not fit?**

1. **`always-at-call`** (recommended): at the call side, with a label on the literal, for one caller and for many. The mark is on the code that chose the type, a call that fits never moves it, and the prompt shows the error itself. It changes today's page for a function with one caller, and RFC 0077 needs an amendment.
2. **`at-literal`:** at the literal, with a label at the call. It is today's place and the place in RFC 0077. If the call is the mistake, the mark is on a line that works for the other callers, and the prompt shows an `L0201` with the cause in a note.
3. **`at-call`:** at the call only when another use fits, and at the literal otherwise. A new call elsewhere moves the error.

## Rejected options and why

- **One copy for each number type** (rm-fd9f)**:** the emitted Rust grows with each type and calls names that the source never wrote. A function with a written type parameter that calls it would need copies too.
- **Keep the error:** rm-b5a2 decided that the error should not exist.
- **Make every function with a literal generic:** `(defn inc (x) (+ x 1))` with only `int` callers would emit `A::from_literal(1)` in place of `1`. It would also decide rm-9857.
- **Decide for the whole function at once:** two types for `x` would turn an unrelated result `0` into a type parameter, and a call that drops the result would then need a type argument.
- **Require a literal to fit every type of `number`:** `(+ x 300)` with `int` and `float` callers would be an error because of a `u8` that nobody passes.

## Rule

[docs/language.md: Literals](../docs/language.md#literals)
