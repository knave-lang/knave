# Moves of a lent value

## What moves

The loan check reports `L0519` only where the emitted Rust moves the value.

A `match` arm moves only the parts that its pattern binds or compares with a nested text and that are not Copy, at any depth, and a struct update moves only the fields that it does not list and that are not Copy. So with `(local g (same (fn () (second p))))`, the arm `((pair a m) m)` can take the first part of `p`, while an arm that binds all of `p` is `L0519`.

The value of a block, an `if` or a `match` arm moves out of its place unless its type is Copy, and it moves before the locals of the block drop. So `name` as the last form of a block, while a `local` there holds a returned closure or iterator that borrows `name`, is `L0519`.

A `let` or a `loop` that binds a name moves the value, even if nothing reads the name.

A binding of `_` moves nothing out of a place, as in `(let (_ s) ...)`, because the emitted `let _ = s` leaves `s` where it is. `_` holds no other value either, so in `(local _ (same (fn () (len s))))` the closure drops at once and `s` is free after it. The rule is the same for each `_` of a scope.

## Tail calls

A tail call or `recur` changes each parameter that it gives a new value, unless the parameter is a borrow.

An argument that passes a parameter to itself moves nothing, because the emitted loop assigns only the other parameters. So after `(local f (same (fn () (len v))))`, the tail call `(go (- n 1) v)` is fine, while `(go (- n 1) b a)`, which swaps two parameters, is `L0518` and `L0519` for the one that `f` borrows.

The borrow that a tail call stores in a parameter lasts for the whole function. So a tail call that passes `y` to itself and a borrow of `y` to another parameter, as in `(go (ref y) y)`, is `L0519`, or `L0518` if `y` is a `mut` borrow. In `recur` the same arguments are fine, because a `loop` binds locals.

## Template operands

A template that writes an operand only as `{&0}` borrows it, so `(= s "abc")` and `(< s t)` move nothing.

A prelude template moves every other operand.

The text of a program's template decides for its operands:

- It borrows an operand of a comparison, under `&`, before an index, or as a whole argument of a macro that formats, such as `println!`.
- It borrows an operand that a `let` or a `match` binds with a `ref` pattern, such as `let ref z = {0}`.
- It leaves in place an operand that it does not write, that it writes only inside `stringify!`, or that it binds only to `_`, as in `let _ = {0}` and `match {0} {{ _ => 1 }}`.
- It moves an operand that it returns, binds by value, stores or passes to a function, a method or `vec!`.
- It moves an operand of every other operator, also inside a macro, so `println!("{:?}", {0}..={1})` moves both ends of the range.
- If the whole text is a path, the types of the signature's parameters decide: a parameter by value moves its argument, and a `ref` or a `mut` parameter borrows it.

A trait method is such a path: with `(deftrait feeder (feed (fn ((ref self) string) int)))`, the call `(feed c s)` borrows `c` and moves `s`.

In every other form, such as the receiver in `{0}.len()` or the place under a `&mut`, the text does not say whether Rust moves the operand.

The check then reports the move only if a later use still needs the loan. It passes over these loans, because Rust accepts a method such as `{0}.len()` beside them:

- the loan that a returned closure or iterator keeps until its block ends
- the loan of an argument that a program function kept in the closure or iterator it returned, as in `(defn sizer (s) (fn () (len s)))`
- the loan of a borrow that a closure captured, as `r` in `(fn () (len r))`
- the loans of a closure that the same call takes as another argument

A method that takes its receiver by value, as in `{0}.into_bytes()`, is an error of rustc beside such a loan. The check still reports the loan of a written closure, of the closure that `(same (fn () (len s)))` returns, of a `ref` and of an iterator.

A closure takes a capture by the same rules, so a closure that is not `move` and only compares `s` borrows `s`. When the text does not say whether an operand moves, the closure reports no move of the capture.
