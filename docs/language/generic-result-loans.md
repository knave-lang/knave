# Loans of generic results

## Which calls start a loan

A call can make a function generic over its result, as `(first-of 1 2)` does for `(defn first-of (f g) f)`.

The result of a call to such a function keeps the loans of an argument when both of these hold:

- The result is a closure, or a value whose type has a closure as a type argument, such as an `option`, a `pair`, a `vec` or a generic struct of a closure.
- The result's type names every type parameter through which the argument holds a loan.

So the result of `(first-of f g)` keeps the loans of the closure `f` and no loan of `g`. With `(local k (first-of (fn () n) 1))`, a `set!` of `n` before a use of `k` is `L0518`.

The function may take the closure out of a `mut` parameter, as `(pop! values)` does.

## Where these loans end

A value taken out of such a result keeps these loans only if its own type is a closure or has a closure as a type argument.

So what a call of the closure gives back keeps none of them, whether or not it borrows. With `(local held (same (vec (fn () (at words 0)))))`, `words` can change after `(local word (deref (run-ref (at held 0))))`, even while `word` is still used.

## Results that rustc checks

For these results `knave check` starts no loan, and a later change of the source can end in rustc E0502 or E0506:

- A result without a closure, such as a text, a reference, an iterator or a struct of a text. Item rm-0979 brings their loans.
- A closure deeper in the result, as in a `vec` of an `option` of a closure.
- A borrow that a call of the closure gives back, such as `(local word (run-ref (at held 0)))` without the `deref`, followed by a change of `words` while `word` is still used. Item rm-0979 brings these loans too.
- An iterator that a call of the closure gives back, as in `(same (fn () (map ns (fn (y) (+ y (len s))))))`.
- A reference to the closure, as in `(local read (at held 0))`, after the last use of `held`.
- A result that takes its closure from a parameter whose own type is an iterator or a function type, as `f` is in `(defn made (f) (f))`.
- A closure that the function itself builds over a parameter, as in `(defn reader (v) (fn () (len v)))`.

## Closures over copied locals

Such a result also keeps no loan that a closure takes on a captured local whose own type holds a shared borrow, such as a text, an `option` of a text or a struct with a `ref` field. Rust may capture only what the local refers to, so rustc checks the local:

- With `(local show (first-of (fn () (len label)) 1))`, a `set!` of the text `label` runs while `show` is still used.
- With `(fn () (str label "!"))` as the closure, rustc refuses that `set!` with E0506.
- When a `set!` replaces `label`, rustc also checks a change of the text that `label` borrowed before.

A closure that a call such as `vec` or `pair` takes where the closure is written, and that returns a borrow of such a local, does keep the loan, as in `(same (vec (fn () (at words 0))))`.

When a closure returns another closure, alone or in an `option`, a `pair` or an iterator, and passes through such a function before or after its call, what the call gives back keeps no such loan on a captured local of a `copy` type. The returned closure usually holds a copy of the local:

- With `(local g ((same (fn () (fn () n)))))`, a `set!` of the number `n` runs while `g` is still used. A closure that is not called yet, as in `(local make (same (fn () (fn () n))))`, keeps its loan of `n`.
- A returned closure that changes `n`, or that also captures a local of a type that is not `copy`, borrows `n` instead, and rustc checks a later `set!` of `n`.

## Replacements and stores

A `set!` of the whole local ends these loans and does not read the old value. With `(local k (same (vec (fn () n))))`, `n` can change both before and after `(set! k (vec))`. A path that skips the `set!` keeps the loan.

A template reads all its arguments before it changes one of them. So `(push! words (run-ref (at k 0)))` can store a text that the closure in `k` returns out of `words`, when nothing uses `k` later.

Where a call of a function emits a `&mut` borrow of a place, rustc makes that borrow before it reads the arguments after it:

- `(put! words (run-ref (at k 0)))` is `L0518`, with or without a `mut` written around `words`.
- An argument that reads `words` itself runs first, as [loans.md](loans.md) says.
- A `mut` parameter that is passed on is a reborrow, which rustc makes at the call. So `(add-count! items (len k))` runs, even if the closure in `k` reads `items`.

[loans.md](loans.md) has stricter rules for the loans that a result's type shows, and for a closure that no generic function returns.

## Values with a destructor

For a generic result, the drop of a value with a `destructor` is no use of what the value borrows. rustc counts the drop, at the end of the scope or at a whole `set!`, and refuses a change of the source before it with E0502 or E0506. The value can be:

- a struct with a destructor that holds the closure, alone or in an `option` or a `vec`
- a struct with a destructor that holds a `ref`
- a local with such a value that the closure captures
