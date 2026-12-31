# Temporaries that a one-arm match keeps

A `let-match`, or a `match` whose only arm always matches, gives an `owner` to a temporary that its value lends, so `(let-match ((pair t k) (pair (as-str (str name "!")) n)) (println t k))` emits `let owner = format!("{}!", name); let (t, k) = (owner.as_str(), n);`.

The temporary gets an `owner` only when all of these hold:

- A name of the pattern has a type that holds a borrow.
- The type of the temporary holds no borrow, unlike the `Some(&xs[0])` of `(some (at xs 0))`.
- Nothing written in the temporary may do something that a program can see when it drops, and nothing in it runs a `rust` template of the program. A type with a `destructor`, a function type, a trait object, a type parameter that is not `copy`, and a Rust type that is neither `copy` nor declared with `(drop none)` may do something.
- The temporary is certainly no constant: a function or a trait method computes it, a `try` gives it, or a part of it reads a local, a field of a local or an item of a local. Rust keeps a constant such as `(+ 2 3)` for the whole program.
- An `assoc` of a struct that writes every field counts only the values that it writes, whatever its base is, because Rust reads nothing from the base. Rust keeps the `One { x: 3, ..o }` of `(assoc o :x 3)` for the whole program when `x` is the only field. An `assoc` that leaves a field to its base counts the base too.
- Each value that a block, an `if` or a `match` can give is certainly no constant either. Rust keeps the `7` of `(match n (_ 7))` for the whole program, and so it does with the `7` of an `if` whose other branch never returns. An `and` or an `or` is such an `if`, because it can give the constant `false` or `true`, so `(and c true)` and `(or c (> n 7))` stay in place.
- A template with a [lent rendering](rust-templates.md#lent-rendering) builds it only from parts of which one is certainly no constant, because Rust keeps the `&[1, 2]` of `(leaves (vec 1 2))` for the whole program.
- It is not itself a place, such as an item that a template reads with `{0}[0]`, a field of a local, `(deref (ref (+ n 1)))` or `(not (not c))`, and no template builds it in a closure or a loop.
- Two negations of a `bool` cancel in the emitted Rust, also with an `identity` or a `(deref (ref ...))` between them, and what is left decides. So `(not (not c))` is the place `c` and stays in place, while `(not (not (not c)))` and `(not (not (> n 1)))` get an `owner`.
- It is not the value of a `loop`, and not the value of a prelude template whose text is a block, an `if` or a `match`.

Any other temporary stays in place, and Rust decides when it drops:

- A temporary that only a call reads drops at the end of the `let`, so `(let-match ((pair _ k) (pair (peek (lock-it c)) 1)) ...)` releases the lock before the body runs.
- A temporary that a `ref` outside any call borrows, whole or by a field, drops after the body, so `(let-match ((pair id k) (pair (ref (:id (opened n))) 1)) ...)` keeps the whole session of `&opened(n).id` while the body runs, and its `destructor` runs after the body.
