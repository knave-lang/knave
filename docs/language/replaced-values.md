# Replaced values

A `set!` of a whole local replaces its value, as Rust's assignment does. The local then holds the loans of the new value, and a loan that only the old value held ends.

So after `(set! x (vec (as-str y)))`, `y` cannot change while `x` is still used, and after `(set! x (vec "q"))` it can.

Three writes do not end the loans of the old value:

- a `set!` of a field or an element
- a `set!` through a parameter or a local that is itself a `mut` reference
- a `set!` in a closure that captures the local

A whole `set!` also keeps an old loan of `y` while the old value may still be used in a way that the check does not follow:

- when another local whose value has a destructor, or may have one, holds a loan of `y`
- when a closure captures a local that holds a loan of `y`
- when a value loses a borrow of `y` anywhere in the body, even after the `set!`, as a `push!` of the borrow into another local does; [lost-borrows.md](lost-borrows.md) lists each case
- while a call or a built value waits with a borrow of `y` from an earlier operand, as in `(longer (vec (as-str y)) (do (set! x (vec "q")) (push! y (char "b")) (vec "r")))`

An operand that reads a local keeps the loans of the value it read until the call or the built value takes it, even when a later operand replaces the local with `set!`, as in `(longer (clone x) (do (set! x (vec "q")) (vec "r")))`.

Inside the new value of a whole `set!`, a borrow that an operand takes also lives until the call or the built value takes it. So `(set! x (vec (as-str y) (do (push! y (char "b")) "r")))` is `L0518`.

The `mut` borrow of a call argument is the exception: it begins at the call, by the rule for `(push! v (len v))` in [loans.md](loans.md). So `(set! x (bump! (mut v) (len v)))` is allowed.

The check reads the written type of a Rust template and not its text, so a template whose text is done with a borrow before a later argument changes the place is still `L0518`. To correct it, bind the later argument to a `local` first: `(local added (do (push! a 2) 0))`, then `(set! x (size-plus a added))`.

A borrow waits only on paths that can still reach the call. So a change in a later operand is allowed on a path that a template such as `panic!()` ends. An operand whose value has a destructor, or may have one, still waits on such a path, because Rust drops the value there.

A value that one arm of an `if` or a `match` reads is live on that arm and not on the others. So in `(set! x (if long (do (push! y (char "c")) (vec "r")) (clone x)))`, `y` can change on the first arm.

A `set!` of a local whose value has a destructor, or may have one, also uses the old value, because Rust drops the old value there. The check counts this use even when the old value has moved out.

If a branch in doubt, as [loans.md](loans.md) defines it, lies between the loan and this drop, the drop is no use of the loan.
