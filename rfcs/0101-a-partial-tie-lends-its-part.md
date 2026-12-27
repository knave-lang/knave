# RFC 0101: A result tied to part of a parameter lends that part

**Status:** Accepted
**Date:** 2026-12-22

Every "today" output below comes from `knave` built from `main` at `b3fbb4686`. Every "proposed" output comes from a prototype on that commit.

## Problem

A signature can tie a result to one part of a parameter:

```lisp
(type second
  (where ('a 'b)
    (fn ((pair (ref 'a str) (ref 'b str)))
      (ref 'b str))))
(defn second (p) (let-match ((pair a b) p) b))
```

```rust
fn second<'b>(p: (&str, &'b str)) -> &'b str
```

The loan check and the temporary check know that a result borrows an argument. They do not know which part of the argument. If a result ties only part of a parameter, `TiedParts` in `src/ownership/tied_parts.rs` drops the tie, and both checks treat the result as borrowing nothing. `knave check` then accepts these programs, and rustc rejects them:

| The program | rustc |
| --- | --- |
| changes `y` while `(second (pair (as-str x) (as-str y)))` is still used | `E0506` |
| keeps `(greeter (second (pair (as-str s) (as-str (str "zz")))))`, where `greeter` returns a closure over its argument | `E0716` |
| returns `(second (pair s (as-str y)))` for a local `y` | `E0515` |

Decision rm-d936 says that rustc rejecting the emitted Rust is always a bug.

**The same gap also rejects programs that rustc accepts.** The filter applies to a `defn`, not to a `rust` template or a pattern. Each of these is `L0518` today when `x` changes while `r` is used, although `r` borrows only `y`:

- `(local r (second (pair (as-str x) (as-str y))))`, when `second` is the template `(rust "{0}.1" ...)` of the same type
- `(let-match ((pair _ r) p) ...)`, for `p` bound to `(pair (as-str x) (as-str y))`

## Options

### A. Give each loan a slot in the type (recommended)

**A slot is a position in a type where a borrow can be.** It is a path of two kinds of step: into the referent of a reference, and into a type argument. `(pair (ref 'a str) (ref 'b str))` has two slots, "argument 0" and "argument 1". `(ref (vec (ref str)))` has two, the outer reference and "referent, argument 0".

The loan check already records how many references deep a value holds each loan, as `LoanDepth`. A slot replaces that depth and also says which type argument holds the loan.

**One rule moves loans through a call.** Each lifetime or type variable that a parameter's type and the result's type both name links a slot of the parameter to a slot of the result. A loan in the first slot of the argument moves to the second slot of the result. A loan in a slot that nothing links stays out of the result, with one exception: Rust lets no reference outlive what its referent holds. When a call links a reference to a reference of the result, the loans beneath the first also move to the slot of the second. The same holds inside a type variable: for each reference in the type of a value that a call or a `try` returns or that a call hands to a function, or that a `loop` binds, the loans beneath the reference also move to its slot.

For `(second (pair (as-str x) (as-str y)))`:

1. `pair` has type `(fn (a b) (pair a b))`. `a` moves the loan of `x` to argument 0, and `b` moves the loan of `y` to argument 1.
2. `second` names `'b` at argument 1 of its parameter and at the top of its result. The loan of `y` moves to the result. The loan of `x` does not.

The same rule reads the declared types of an enum variant and of a struct field, in both directions. Building a value moves loans in. A pattern or a field read moves them out. A `local` keeps the slots of its value, so binding the pair to a name first changes nothing.

**The loan check.** This program is `L0518`:

```lisp
(defn main ()
  (local x (str "a"))
  (local y (str "b"))
  (local r (second (pair (as-str x) (as-str y))))
  (set! y (str "d"))
  (println r))
```

```text
error[L0518]: `y` changes while `r` still borrows it
  |
  |   (local r (second (pair (as-str x) (as-str y))))
  |                                             - `r` borrows `y` here
  |   (set! y (str "d"))
  |         ^ `y` changes here
  |   (println r))
  |            - `r` is used here, after the change
```

With `(set! x (str "d"))` in place of the change to `y`, the program runs, as today.

The escape check reads the same loans, so `(defn pick (s) (let (y (str "b")) (second (pair s (as-str y)))))` becomes `L0510`.

**The temporary check.** This check walks from a kept result back to the values it borrows. It uses the same links in the other direction: it starts with the slots that the result keeps and follows only the arguments whose slots reach them. This program is `L0520`:

```lisp
(defn greeter (name) (fn () (println (str "hi " name))))
(defn main ()
  (local s (str "a"))
  (let (g (greeter (second (pair (as-str s) (as-str (str "zz"))))))
    (g)))
```

```text
error[L0520]: the result of `greeter` keeps a borrow of a temporary
  |
  | (defn greeter (name) (fn () (println (str "hi " name))))
  |                ---- the returned closure keeps this borrow of `name`
  |   (let (g (greeter (second (pair (as-str s) (as-str (str "zz"))))))
  |                                                     ^^^^^^^^^^ this temporary is dropped at the end of the statement
```

With the two halves swapped, the temporary is in the half that `second` does not return, and the program runs, as today.

No diagnostic is new and no wording changes.

**The emitted Rust changes in two places.** `(clone (ref (ref w)))` now clones `w`, where it copied the inner reference. A borrowed field of a built struct inside another value is borrowed once, where it was borrowed twice.

### B. Lend the whole parameter

Remove the filter, so that a partial tie lends every part. The change is small. It rejects programs that compile today: the `(set! x ...)` program and the swapped `greeter` program above. The run fixture `returned_closure_takes_the_part_a_written_signature_returns.knv` pins that the swapped `greeter` program works.

### C. Find the part in the argument's text

When the argument is written as `(pair ...)`, check only the expression in the tied half. `BuiltParts` already finds that expression for patterns. This option misses the tie once the pair is in a `local`, comes out of an `if` or a `loop`, or passes through another function. Those programs still reach rustc.

## Recommendation

Option A. It is the only option that reports each program of the table and keeps each program that compiles. It follows rustc, which gives each lifetime of a local's type its own region, so it also fits the accepted decision rm-2b76. It removes a special case, `TiedParts`, and removes the two false errors above.

### Evidence

The prototype replaced `LoanDepth` with a slot, and changed both checks to use the links. It did not map struct fields or patterns inside patterns: there it recorded the slot as unknown, and an unknown slot counts as every slot.

- **Probes.** 68 small programs, each checked and then run or compiled:

  | On `main` | Programs | With the prototype |
  | --- | --- | --- |
  | accepted, then rejected by rustc | 25 | 19 report `L0518`, `L0520` or `L0510`; 6 still reach rustc |
  | accepted and run | 26 | 24 accepted, 2 rejected |
  | `L0518` | 15 | 13 unchanged, 2 false errors gone |
  | `L0404`, a mistake in the probe | 2 | unchanged |

- **The 2 newly rejected programs** are the unmapped cases: a pair inside `(some (some p))`, and a pair in a field of a struct with written lifetimes. The build must map both before it merges.
- **The 13 unchanged `L0518`** include 4 more false errors, by compiling the emitted Rust with the change added. 3 are the unmapped struct fields and nested patterns, which the build maps. The fourth passes a pair through an iterator. Decision rm-53e3 adds that case to the build.
- **The 6 that still reach rustc** are 1 pair in a field of a generic struct, which the build must map, and the 5 that "What stays out" lists.
- **Fixtures.** `knave emit` printed the same text for all 1497 top-level fixtures of `run`, `emit` and `corpus`. `knave check` printed the same text for 3080 of the 3081 of `check`, `loans`, `run`, `emit`, `text`, `lint`, `agree` and `corpus`. The other is `helper_result_keeps_part_of_its_argument.knv`: its error on `y` now names `part`, which borrows `y` and is used first after the change, and no longer `whole`.
- **Tests.** The 317 unit tests under `ownership::` pass, and `cargo xtask agree` exits 0 on seeds 0 to 19. The heavy fixture tests did not run.
- **Cost.** `knave check` in a debug build ran 0.10% to 1.18% more instructions on 7 corpus entries, by callgrind. A first version that found links for untied arguments too cost up to 4.41%, so the build must find links only for tied arguments. The build must measure this again in a release build.

### What the build does

1. Replace `LoanDepth` with a slot type, and have `HeldValue` and `Holdings` move loans between slots.
2. Add one object that links the slots of two types, and make both checks read it. Remove `TiedParts`.
3. Keep the declared type of each inline `rust` template, because `(vec ...)` expands to one. Keep it apart from `InlineTemplates::scheme`, whose absence other passes rely on: filling it changed the emitted Rust of 13 fixtures in the prototype.
4. Map every variant payload, struct field and nested pattern. Give a struct with written lifetimes one slot per lifetime. What a closure, an iterator or a trait object itself keeps has an unknown slot, because its type does not show what it holds. The items of an iterator have slots, because its type names the item.
5. Add loans fixtures for each program that reports, with its accepted twin in which the other half changes. Cover the pair written in the call, in a `local`, from an `if`, from a `loop`, inside an `option`, behind a `ref`, in a `vec`, and through a second function that swaps the halves. Add the same twins for the template, for the pattern, and for `L0520` and `L0510`.
6. Follow the parts through a function that a call takes, such as the closure of `map`. The callee's declared type, `(fn ((iterator a) (fn-mut (a) b)) (iterator b))`, says that an item goes through the closure. The closure's body, or the signature of a named function, says where each part of the item goes. The build joins the two, and names no prelude function. A borrow that the closure takes from a capture and returns lends the captured place. A function that does not show its parts counts as linking every part to every part of what it returns.

The project owner added step 6 on 2026-12-23 (decision rm-53e3, option `follow-map`). Without it, `(second-of (at (collect (map ps (fn (p) p))) 0))` lent both halves, so the check refused a change to the other half, which `main` accepts.

Build item rm-43b8 covers this work.

### What the build changes in `docs/language.md`

Both sentences are in Ownership.

- **"Loans".** The build removes "A result that ties only part of a parameter, such as one lifetime of a `(pair (ref 'a str) (ref 'b str))`, lends nothing for now, and rustc checks that argument." The rule of option A replaces it: such a result lends that part of the argument. The build also says when a value lends whole, and when a function passed to a call keeps the parts apart.
- **"Modes".** The build removes "Likewise, an argument is not checked when the callee's signature ties the result to only part of the parameter's type, as a result of `(ref 'b str)` does for a parameter of type `(pair (ref 'a str) (ref 'b str))`." The words "for now" are not in this sentence. In its place, the build says that only the tied part of the argument is checked.

### What stays out

- **A tie through a type variable alone.** For `(type snd (where (a b) (fn ((pair a b)) b)))`, a `defn` lends nothing today, for the whole parameter or a part. Item rm-34af decides that tie. Slots then say which part it lends. 2 of the 6 programs are this case.
- **A value stored by `set!` or `push!`.** Item rm-34af designs stores, and rm-3713 changes how `set!` of a whole local gives it loans. 2 of the 6 programs are this case.
- **A temporary inside a branch.** In `(second (if c (pair (as-str (str "zz")) (as-str s)) ...))`, the temporary is dropped at the end of its branch, before the call. That is `E0716` whichever half is kept. 1 of the 6 programs is this case.
- **A function with no written type.** For `(defn second (p) ...)` alone, the compiler emits `fn second<'a>(p: (&'a str, &'a str)) -> &'a str`. That signature ties both halves, so `L0518` on a change to `x` is right for the Rust it emits. Writing two lifetimes there is a separate design.

## Decision

The project owner chose option A on 2026-12-22 (decision rm-a098, option `slots-now`). Item rm-43b8 builds the slots before rm-3713 and rm-34af, and rm-34af starts from them. rm-43b8 and rm-3713 touch the same files, so the two must not build at the same time.

## Rejected options and why

- **Lend the whole parameter:** it rejects programs that compile today, and the user could fix them only by restructuring the code.
- **Find the part in the argument's text:** it covers only a pair written inside the call, so the same program with a `local` still reaches rustc.

## Rule

[docs/language/loans.md](../docs/language/loans.md) and [docs/language/parameter-modes.md](../docs/language/parameter-modes.md)
