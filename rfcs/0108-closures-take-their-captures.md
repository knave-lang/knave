# RFC 0108: A closure that Rust cannot tie becomes a function that takes its captures

**Status:** Proposed
**Date:** 2026-12-27

Every "today" result comes from a `knave` built from `main` at `c7cea875b`. rustc is 1.95.0 with edition 2024. No compiler prototype exists. "Evidence" says how the proposed output was tested.

## Problem

A closure bound by `local` can return a borrow of its argument. `L0512` refuses some calls of such a closure, and its help tells the user to write the closure again as a `defn`. `AGENTS.md` forbids making the user restructure code for a lifetime that the compiler could have decided.

**The program that `docs/language.md` gave for `L0512` already runs.** Pull request 1040 fixed it:

```lisp
(defn main ()
  (let (years (vec 2019 2021)
        first (fn ((items (ref (vec int)))) (at items 0)))
    (println (first years))))
```

```rust
fn first_signature<F: for<'a> Fn(&'a [i64]) -> &'a i64>(closure: F) -> F {
    closure
}
let first = first_signature(|items| &items[0]);
println!("{}", first(&years))
```

**The same program with a captured fallback is still `L0512`.** It is the first example of `knave doc L0512`:

```lisp
(defn main ()
  (let (years (vec 2019 2021)
        fallback (vec 1999)
        first (fn ((items (ref (vec int))))
                (if (empty? items)
                  (at fallback 0)
                  (at items 0))))
    (println (first years))))
```

```text
error[L0512]: cannot pass a borrow of a local value to `first`
  = help: define `first` with `defn`, where its result can borrow from its argument
```

The bound of the helper promises a result for every `'a`, and the captured `fallback` does not live for every `'a`. The closure is valid. Only its Rust form is wrong.

**The help is also wrong for many programs.** `(println (do (f (as-str (str "Leaf")))))` is `L0512` with the same help. With `f` as a `defn`, `knave check` accepts the program and rustc reports `E0716`.

**Some calls are not reported at all.** When a callback passes its own local to such a closure, `knave check` accepts the program and rustc reports `E0597`:

```lisp
(defn main ()
  (local seen 0)
  (local base (str "b"))
  (local note
    (fn ((s (ref str)))
      (set! seen (+ seen 1))
      (if (empty? s) (as-str base) s)))
  (for-each (vec 1 2)
    (fn (n)
      (local own (str n))
      (println (note (as-str own))))))
```

## Options

### A. Emit the closure as a nested function that takes its captures (recommended)

**When a use needs a borrow of any length and the closure cannot go through the helper, the compiler emits the closure as a function beside its uses. Each capture becomes a parameter, and each call passes the captures.**

The compiler already emits a closure with an opaque result and no capture this way. This option extends that form to captures.

```rust
let years: Vec<i64> = vec![2019_i64, 2021_i64];
let fallback: Vec<i64> = vec![1999_i64];
fn first<'a>(items: &'a [i64], fallback: &'a [i64]) -> &'a i64 {
    if items.is_empty() {
        &fallback[0]
    } else {
        &items[0]
    }
}
println!("{}", first(&years, &fallback))
```

Rust chooses `'a` at each call, so a capture only has to outlive that call's result.

The rules:

- **How a capture is passed.** A capture that the body reads is passed by `&`, one that it changes by `&mut`, and one that it moves by value. A Copy capture that the body only reads is passed by value. These are the modes that a `defn` parameter without a written type gets today.
- **Lifetimes.** The signature gets its lifetimes by the rules of a `defn`, with the captures as parameters. RFC 0096 decides which of them share one.
- **Generics.** A nested function cannot use the generics of the function around it, so it declares the ones that it names again, as the helper does today.
- **Function parameters.** A function-typed parameter emits `impl Fn`, `impl FnMut` or `impl FnOnce`, not a borrowed trait object. Its result can then borrow from a local, so `(show (fn () (->car (ref name) 2019)))` runs with a `local` closure `show`.
- **A closure used as a value.** Without captures, the use names the function. With captures, the use becomes a closure literal that calls the function, as `names.iter().map(|n| shown(n, &fallback))`. The rules for a closure literal then apply to it.
- **Names.** If another local hides a capture's Rust name at a call, the emitter renames one of the two.
- **Loans do not change.** The closure holds its captures from its `local` form to its last use, whichever form it emits. A change to a capture between two calls stays `L0518`. The user then needs one rule and does not need to know the emitted form.

### B. Emit every closure that needs any length this way

This option removes the helper, which leaves one form in place of two: `fn first(items: &[i64]) -> &i64 { &items[0] }`. The output is shorter. It is not a safe replacement today. Of the 43 `run` and `emit` fixtures that use the helper, 40 print the same output when their closures become functions. `closure_gives_a_borrow_to_code_it_traces` fails only because the test script drops an inferred type. The other two get an error:

- `closure_receives_a_borrow_of_one_lifetime` gets `L0510`, because the rules of a `defn` do not see that an inner borrow is copied out.
- `closure_form_by_what_reaches_it` gets `L0507`, because a function that takes a borrow of any length does not match a parameter with a written lifetime.

### C. Give the helper one lifetime that Rust chooses

`fn first_signature<'a, F: Fn(&'a [i64]) -> &'a i64>(closure: F) -> F` accepts the example. All calls then share one `'a`, so every argument must live until the closure's last use. Two calls with a temporary each are `E0716`, and a call with a local of a loop's body is `E0597`. The user would see a second call break the first.

This form does accept something that A does not: with a free type `R` as the result, two closures that return the same iterator type can meet in an `if`.

### D. Tie the capture with an extra argument

`for<'a> Fn(&'a [i64], [&'a &'c (); 0]) -> &'a i64` tells Rust that the capture outlives `'a`, and rustc accepts it. Every call must pass an empty array. No one writes such Rust by hand, and `AGENTS.md` asks for readable output.

### E. Keep the refusal and correct the help

The help would name each capture to pass. The user would still restructure code that the compiler can accept.

## Recommendation

Option A. It does what the help asks the user to do, so the help is no longer needed. It reuses the signature rules of a `defn` and an emitted form that exists. Option B can follow once its two failures are fixed.

### Evidence

**The method.** A script rewrote each refused closure of the `L0512` check fixtures as a top-level `defn` with the captures as extra parameters, changed its calls, and ran the program with `knave`. This tests the signatures and the borrows of option A with the real emitter. It does not test the emission of a nested function. Hand-written Rust covers that: a nested function that captures a vector, changes a captured vector, takes a function, returns an iterator, or stands in a generic function.

**The result.** 237 fixture functions have an `L0512`.

| Result as a function | Functions |
| --- | --- |
| Compiles, and runs if it takes no parameter | 138 |
| Fails because a temporary or a local ends too early | 57 |
| Still `L0512`: the closure goes to a `defn` that calls it with its own local | 16 |
| Other | 26 |

- **The 57.** All are in `closure_lends_a_temporary_that_ends_early`. rustc refuses 56 of them and one is `L0510`, so today's help sends the user to a program that does not compile. With the closure as written and the temporary bound to a `local` first, 50 of the 57 run. In five of the other seven, the value belongs to a block or an arm that ends. In two, the result goes into a trait object.
- **The 16.** They contain a second error that is correct. It has another help, which stays.
- **The other 26.** The causes include iterators that meet a value of another type, trait objects that keep a borrow, code that needs the iterator's own type, a written lifetime that the script does not carry over, and programs that RFC 0096 fixes.
- **The callback above.** With `note` as a function that takes `seen` and `base`, the program runs.

## What the build does

1. Choose the form in `ClosureFormChoice`. A closure that is `refused` today takes the new form unless one of the cases under "What stays `L0512`" applies.
2. Add the captures and their modes to `TiedClosure`, and emit them in `TiedLet::function` and at each call.
3. Give the signature its lifetimes from the rules of a `defn`, not from `TiedSignatureBuilder`'s single tied lifetime.
4. Emit a value use as the function's name or as a closure literal.
5. Keep the closure's hold on its captures in the loan check, and tie each call's result to the captures that it can borrow.
6. Search the calls inside nested closures too, so that the callback above gets the new form.
7. Move each fixture that now runs to `tests/fixtures/run/`. Add run fixtures for a capture that is read, changed and moved, a generic function, a hidden name, a value use with a capture, and the callback above.

The build should follow the build of RFC 0096, item `rm-4850`. Without it, a closure whose `loop`, `push!` or `set!` can hold either borrow, as `through-loop` in `closure_lends_a_capture_or_parameter`, gets rustc's `E0621`. If the build comes first, those closures must stay `L0512`.

### The help that the build removes

**The build removes both `defn` helps of `L0512`:**

- "define `first` with `defn`, where its result can borrow from its argument", in `LentBorrowProblems::borrow`
- "define `show` with `defn`, where the closure's result can borrow from a captured value", in `ClosureArgumentProblems::defn_help`

The matching sections of `expand/src/diagnostic/explanations/L0512.md` go too: the first two examples, and each fix that says to use `defn`.

### What stays `L0512`

| Case | Help |
| --- | --- |
| A temporary ends before the last use of the result | bind the temporary to a `local` first |
| The borrowed value belongs to a block or an arm that ends | none, as today |
| The result, or the borrow in the body, goes into a trait object | none |
| An iterator that the closure returns meets a value of another type, or goes to code that needs the iterator's own type | return `(collect ...)` from the closure |
| Another form gives the closure, as in `(local f (identity (fn ...)))` | bind the `fn` form directly |
| The body gives a borrow to Rust that the program writes, and the compiler cannot tell where it goes | none |
| The closure goes to a function that calls it with its own local | return a value from the closure that borrows nothing it captures, as today |

The first case goes away when the compiler makes the temporary live long enough, which is item `rm-e9c1`. The check for a tail call of a function to itself must become more exact: all seven such fixture functions compile as a `defn`.

### What the build changes in `docs/language/`

- **`closure-results.md`, "The function beside its uses".** The section states the rule of option A, with `first` and `fallback` as its example.
- **`closure-results.md`, "When a closure gets neither form".** The list keeps only the cases of the table above. The entries for a capture, a function-typed parameter that takes a borrow, an opaque parameter and an opaque result that uses a capture go away.
- **`closure-results.md`, "The calls that `L0512` refuses".** The sentence "Its help suggests `defn`, whose result can borrow from its arguments" goes away.
- **`closure-parameters.md`.** The rule that such a parameter emits a borrowed trait object gets the exception for this form, and so does the sentence that starts "A call that passes such a closure a function whose car borrows a local".

## What stays out

- **Iterators that meet.** Option C's form with a free result type would accept them. It is a third form for three fixtures. A `defn` that returns an iterator has the same limit and gets rustc's `E0308`.
- **Temporaries.** Making a temporary live longer is the same work for a `defn` and a closure, in `rm-e9c1`.
- **A trait object that keeps a borrow.** Its emitted type is `'static` for a `defn` too.

## Decision

Waiting for the project owner. The question is: does a closure become a function that takes its captures only where the helper cannot serve it (option A), or wherever a use needs a borrow of any length (option B)?

## Rejected options and why

- **Give the helper one lifetime that Rust chooses:** a second call with a shorter argument breaks the first.
- **Tie the capture with an extra argument:** every call passes an argument that means nothing to a reader.
- **Keep the refusal and correct the help:** the user would still restructure code that the compiler can accept.

## Rule

[docs/language/closure-results.md: The function beside its uses](../docs/language/closure-results.md#the-function-beside-its-uses)
