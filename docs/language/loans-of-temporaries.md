# Loans of temporaries

The check of returned borrows, `L0510`, follows a loan of a temporary too, through a local, a branch or a closure that captures the result: with `(defn larger (a b) (if (> a b) a b))`, returning `(larger (:make c) (str "Bolt"))` is the error at `(str "Bolt")`, because the call borrows both arguments.

The same call is an `L0520` where the statement, the block, the branch or the loop turn that builds the temporary ends while something outside it still holds the loan: a local, a `loop` binder, a place that `set!` writes, a vector that `push!` or `extend!` changes, or the result of the block, the branch or the loop.

A closure over such a call holds the loan too, so a vector, a map, an option, a pair or a struct field that keeps the closure keeps the loan.

So `(push! makes (larger (:make c) (str "Bolt")))` with a later read of `makes` is the error, and so is `(println (let (best (larger (:make c) (str "Bolt"))) best))`, whose block ends before `println` reads its result.

A loan of a `local` follows the same rule at the end of the block that declares the `local`, and a loan that a later `set!` of the whole holder replaces before any read is no error.

A function that calls itself in tail position is a loop, so its parameters are `loop` binders that such a call writes: `(repeat c (- n 1) (larger (:make c) (str "Q")))` in the body of `repeat` is the error at `(str "Q")`, and so is a borrow of a `let` of the body.

A `ref` of a created value that `recur` or such a call passes, as `(repeat c (- n 1) (ref (str "Q")))` does, is the error too.

It is an `L0520` too where the loan is stored into a parameter or a capture, and where a closure bound by `let` or `local` stores a borrowed argument outside itself, because the borrow lasts only for the call.

A closure may store a value that borrows through one of its own locals, when that local holds a borrow itself, as `(let (text name) (push! lengths (fn () (len text))))` does for a borrowed `name`: the store follows the rule of the end of a block.

A `set!` may give a field another borrow of a call when a call already lent the field its borrow, as `(set! (:t b) (max (:make d) (:make d)))` does after `(local b (->box :t (max (:make c) (:make d))))`.

A written `ref` or a created text for such a field is an `L0401`.

A vector that `extend!` changes holds only the loans that the items of an iterator can hold, so with `(extend! kept (filter (iter numbers) (fn (number) (> number limit))))`, `kept` holds no loan of `limit`.

The call runs where its result is used only inside its statement, and where `let`, `local` or a `match` with one arm that takes every value binds the result and no value outside its block keeps it.

It also runs where a `local` holds a block whose owners are declared before that `local`, as in `(local best (let (other (str "Bolt")) (larger (:make c) other)))`.

Where the call borrows only fields, or a field and an owner that lives long enough, its result may still reach a value that Rust gives no type, and then each borrowed field argument is an `L0503`, whose help makes owned text or a clone.

This holds for each of these values:

- a returned closure whose result is the call, as `(fn () (larger (:make c) (:make d)))`
- a returned field read out of a generic struct over the call, as `(:in (->box :in (larger (:make c) (:make d))))`
- a closure over the call inside a returned vector, map, option or pair
- two such closures in one vector or in the branches of an `if`
- such a closure in a `loop` binder
- a returned vector that `push!` or `extend!` gives a call over a parameter whose lifetime the result does not name, as `(push! found (larger (:make c) (:make d)))` does
- a returned `collect` of a closure whose result is the call when the function borrows from more than one parameter
