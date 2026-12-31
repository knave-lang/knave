# Loans of generic results

## Arguments whose loans the result keeps

A call can make a function generic over its result, as `(first-of 1 2)` does for `(defn first-of (f g) f)`.

The result of a call to such a function keeps the loans of an argument when the result's type names every type parameter through which the argument holds a loan, so the result of `(first-of f g)` keeps the loans of `f` and no loan of `g`.

The argument may be a closure, an iterator, a reference or a value that holds one, such as an `option`, and the function may take the value out of a `mut` parameter, as `(pop! values)` does.

The result keeps no such loan in three cases, and rustc checks the argument:

- The parameter's own type is an iterator or a function type, as `f` is in `(defn made (f) (f))`.
- The result has another part that a later use could read as a borrow, such as a `pair` of two closures, a `pair` of a text and a `string`, or a struct of two fields. A `copy` value that borrows nothing, such as a number, is no such part.
- The argument is or holds a written `ref` of an indexed item, as in `(same (ref (at items 0)))`, or of a field copied out of a call's borrowed result, as in `(same (ref (:size (at notes 0))))`. For these, Rust borrows less than the types say. A `ref` of a local, or of a field of a local, keeps its loan.

## Closures over copied locals

Such a result also keeps no loan that a closure takes on a captured local whose own type holds a shared borrow, such as a text, an `option` of a text or a struct with a `ref` field. Rust may capture only what the local refers to, so rustc checks the local:

- With `(local show (first-of (fn () (len label)) 1))`, a `set!` of the text `label` runs while `show` is still used.
- With `(fn () (str label "!"))` as the closure, rustc refuses that `set!` with E0506.
- When a `set!` replaces `label`, rustc also checks a change of the text that `label` borrowed before.

When a closure returns another closure, alone or in an `option`, a `pair` or an iterator, and passes through such a function before or after its call, what the call gives back keeps no such loan on a captured local of a `copy` type. The returned closure usually holds a copy of the local:

- With `(local g ((same (fn () (fn () n)))))`, a `set!` of the number `n` runs while `g` is still used. A closure that is not called yet, as in `(local make (same (fn () (fn () n))))`, keeps its loan of `n`.
- A returned closure that changes `n`, or that also captures a local of a type that is not `copy`, borrows `n` instead, and rustc checks a later `set!` of `n`.

## Parts, replacements and loops

A `pair` of a borrow and a number, or an enum case with such payloads, keeps the loan in the part that borrows. With `(local kept (both-of (as-str base) 7))`, the arm `((pair _ n) (do (set! base (str "b")) (println n)))` can change `base`, and an arm that still uses the text after the change is `L0518`.

A `set!` of a whole local ends and starts these loans too. After `(set! kept "z")`, the text that `(local kept (first-of (as-str one) 1))` lent can change, and after `(set! kept (first-of (as-str two) 1))`, `two` cannot. A path that skips the `set!` keeps the old loan, and so does another name that still holds it, as `k` does after `(local k kept)`.

[loans.md](loans.md) lists the cases in which a `set!` keeps an old loan. Only the last applies to these loans: the one where a call or a built value waits with an earlier borrow.

A name of a `loop` keeps such a loan through each `recur` that passes it on, unchanged, through a call or in one branch. A `recur` that gives it another value ends the loan. A name that nothing reads, except a `recur` that passes it on unchanged, holds no such loan.

A name that the body of a `loop` binds gives up these loans at the end of each turn, so a source that a `match` arm lent in one turn can change in the next.
