# Lost borrows

## Calls and stores that do not show what they lend

The loans of no value show a borrow that one of these takes:

- a call whose result ties a parameter through a type variable alone, as that of `(type snd (where (a b) (fn ((pair a b)) b)))` does
- a call of a trait method, of a function held by a local or of a closure that returns what it captures
- a call that stores one argument in another, such as `(push! v (second p))`, and a `set!` that does not replace a whole local
- a closure that changes a place it captures, when that place can hold a borrow
- a call that passes a borrow to such a closure, or beside one, as `(add (second p))` does for `(local add (fn (item) (push! v item)))`

An argument is not lost when the callee's signature, written or inferred, leaves it out of the result. The result holds no borrow of `b` after a call of `(type shown (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'a str))))`, nor of the key after `(get m key)`.

## Where a borrow is lost

The borrow is then lost in the call's result, in the place stored into or in the captured place, and in every value that takes from one of them through a branch, a `loop`, a built value or another call.

## What such a value lends

A value that may hold a lost borrow keeps the loans of the whole of each value it takes from, not of one part, for each place whose loan was lost: with `(local r (if c (first p) (snd p)))`, `r` lends both halves of `p`.

A function whose signature ties its result to one part of an argument still lends only that part: when `sec` has the type `(where ('a 'b) (fn ((pair (ref 'a str) (ref 'b str))) (ref 'b str)))`, `(local r (if c (sec p) (snd p)))` lends only the second half of `p`.

A lost borrow that meets no loan of the same place stays unreported, so `(local r (snd p))` alone lends nothing, and rustc checks it.

## Replaced fields

A field that `assoc` or `update` replaces, or that a `new _` lists, ends the loans of its old value, and the fields that stay keep theirs.
