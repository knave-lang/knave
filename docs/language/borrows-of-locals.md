# Borrows of locals

A returned borrow of a local value is an error, `L0510`, because the local is dropped when the function returns.

The check covers every function and closure.

A parameter that owns its value is a local, so `(let (first (fn (items) (at items 0))) ...)` is the error, where it would emit `|items: Vec<i64>| &items[0]`.

The result of a call, an `if`, a `match` or a block is a temporary that Rust drops when the function returns, so a borrow of it is a borrow of a local, even when every branch returns a parameter that the function borrows, because the borrow then points at the temporary reference.

A call that only passes such a result through, as `(at (do (println 1) years) 0)` does, borrows the parameter's referent and runs: a `match` arm `(none (at (vec 0) 0))` is the error, where it would emit `&vec![0_i64][0]`.

Rust promotes a borrow of a constant expression to `'static` instead, so a borrow of a template over constants runs: `(ref (+ 1 2))` emits `&(1_i64 + 2_i64)`, and `(ref (pair "Leaf" 2019))` emits `&("Leaf", 2019_i64)`.

A constant is a literal, a top-level `def` whose value is a constant and that emits as a Rust `const` or as its template, so not one that calls a function and not one that emits as a `LazyLock` static, such as `(def base (do 2019))`, a template over constants, a case or a struct of constants, or a block whose last form is a constant.

A block that only binds a literal and gives it back, such as `(the int 0)` or `(let (v 3) v)`, emits as the literal alone, so it is a literal as a divisor and as a part of a struct, an enum case or an `assoc`, while `(the int (+ 1 2))` emits a block with a local and is not a constant.

The check still reports a direct borrow of such a block, as `(ref (let (v 3) v))`, or of a template over one, as `(ref (pair 0 (the int 0)))`, although Rust promotes both.

A template is a constant unless its text calls a function, a method, a macro or a value, such as a closure written in parentheses, uses `&&` or `||`, which Rust runs as branches, or holds a block, an `if`, a `match`, a closure or an assignment.

So `(rust "if true {{ 1 }} else {{ 2 }}" i64)` and `(rust "{{ 1 }}" i64)` are the error when borrowed.

A template outside the part of Rust that the compiler reads in templates is never a constant either, so `(rust "loop {{ break 1 }}" i64)` is the error when borrowed.

That part is literals, paths, references, `&raw const` and `&raw mut` borrows, unary and binary operators, casts, calls, method calls, macros, closures, blocks, `let` statements, `if`, `match`, `unsafe` blocks, groups, tuples, arrays, fields, indexes and assignments.

A cast such as `"{0} as i64"`, a path such as `i64::MAX` and the constructors `Some`, `Ok` and `Err`, such as `Some({0})`, keep the template a constant, while a call of another name that starts with a capital letter does not.

So do the functions and the macros that Rust promotes, named by their path, such as `size_of`, `std::mem::size_of`, `core::mem::align_of`, `i64::max_value` and `stringify!`, whatever the macro's brackets hold, while a function of another path with the same name, such as `crate::rt::size_of`, is a call.

Rust promotes an operator only over numbers, booleans and characters, so `(ref (= "Leaf" "Ariya"))` is the error, and so is a template whose operator meets a value of another type or a value whose type its text does not show, such as `option_env!("X") == None`, a tuple, a field or a call.

A literal, an argument, a cast to a number type, a path such as `i64::MAX`, `size_of` and the macros `cfg!`, `line!` and `column!` keep the template a constant.

Rust promotes an integer `/` or `rem` only when the divisor, passed or written in the template, alone or in parentheses, is a literal, a negated literal or a `def` whose value `check` knows and is not `0`. When the divisor is `-1`, the dividend must also be a constant other than its type's minimum.

So a divisor written `0x0` or `(1 - 1)` is the error, and so are `2 * {0} / -1` and `-{0} / -1`, whose dividends Rust computes first, while a negated literal such as `-3` is a constant.

`check` knows the value of a `def` whose value is an integer literal, the negation, `+`, `-`, `*`, `/` or `rem` of such values, or another such `def`, and it computes the value as Rust does: a value that overflows its type, or that divides by zero, is unknown, as is the value of a `def` whose value is a template.

So `(def sum (+ 1 2))` divides, and `(def none-left (- 1 1))` and `(def zero (rust "0" i64))` leave the division a temporary.

It promotes a float `/` or `rem` whatever the divisor: a division is a float one when an operand is a float argument, a float literal or a cast to `f32` or `f64`, or, when neither operand shows its type, when the division is the whole template and the template's result is a float, so `(({0} + 1) / (1 - 1)) as f64` is the error.

A `def` whose value is a `rust` template emits the template at each use, so borrowing it borrows a temporary unless the template is a constant: with `(def unset (rust "option_env!(\"X\") == None" bool))`, `(ref unset)` is the error.

A call to a program function is never a constant.

A closure may return a borrow of a value that it captures.

The check follows the returned value through blocks, `if`, `match`, struct and enum constructions, and calls whose result borrows the argument.

It also follows each loan that reaches the result, as `check` tracks loans: a field read of a local, such as `(:age u)`, and a borrow that a template stores in its result, such as the default that `unwrap-or` returns, are the error when the borrowed value is a local or a parameter that owns its value.

A field that holds a reference, such as a `str` field, gives back that reference and borrows nothing of the struct, and a value bound by a `match` over a borrowed parameter borrows through it.

A program function's result borrows each argument whose parameter its result borrows, so with `(defn title-of (b) (:title b))`, returning `(title-of u)` for a local `u` is the error.

Returning a borrow of a temporary that a call takes is the error too: with `(defn lines-of (o) (:lines o))`, `(lines-of (->order :id 7 :lines (vec 3 4)))` is the error as the result itself, bound by a `let` that the body returns, or inside a value the body builds, such as `(some (lines-of ...))`.

The check reports a struct, an enum case, an `assoc` or a field of one that a call takes only when it can follow the borrow into the result.

So with `(defn same (x) x)`, a function whose result is `(same (id-of (->order :id n :lines (vec))))` runs, because `same` takes and returns a copy of the number that `id-of` borrows.

A closure can return nothing of its argument, so with `size` bound to `(fn ((o (ref order))) (if (> (:id o) 1) "late" "early"))`, returning `(size (->order :id n :lines (vec)))` runs, and rustc reports the same call of a closure that returns `o`.

The result of a call, an `if`, a `match` or a block that a closure call takes, such as `(size (order-of n))`, is still the error, whatever the closure returns.

The check reports a borrow of such a value only when it knows that Rust does not promote the value: a part reads a parameter or a local, calls a program function or a closure that a name or a field holds, runs a template that is not a constant, or is an `assoc` or a `try`.

A part in a form that the check does not read gives no report: a closure called where it is written, a `loop`, or an `if` or a `match` whose branches give constants.

So `(ref (some ((fn () 3))))` runs, because Rust promotes the block it emits, and rustc reports `(ref (some (if late 1 2)))`.

A result that holds a borrow the temporary only stored, as `(text-of (->view :text name))` does for a `str` field, borrows nothing of the temporary and runs.

A borrow of a temporary `(ref str)`, such as `(ref (first (pair s "b")))`, is not reported, because Rust can copy the `&str` out of the temporary where the type asks for one, and rustc reports it where it does not.

The check can miss a borrow read out of a generic struct that the program builds at more than one type, as `(second (:in (:in b)))` reads one with `(defstruct (box a) :in a)` and `b` bound to `(->box (->box (pair 1 text)))`.

The check reports no borrow of a temporary that reached the result through a copied reference, which Rust makes where a value has more references than its place takes: with `(defn tidy (x) (trim x))`, `(tidy (at (vec (as-str (str s))) 0))` is left to rustc, and `(tidy (at (vec s) 0))` runs.

A borrow of a local has no such exception, so with `v` bound to `(vec s)`, `(tidy (at v 0))` is the error.

In a function that nothing calls, the check reports a borrow of a temporary only when the type of the borrowed part is known and is not `Copy`, because the calls of the program settle whether any other read borrows or copies.

With `(defstruct (box a) :in a)` and `(defn in-of (b) (:in b))`, the uncalled function `(defn f ((s string)) (in-of (->box s)))` is the error, and `(defn f () (in-of (->box 3)))` passes.

The function `(defn f (s) (in-of (->box s)))`, whose part has an open type, passes on its own and with `(f 4)`, and is the error with `(f (str 4))`.

In a module with no `main`, each function without type parameters counts as called, because a library crate emits it.

So with `(defn boxed (s) (->box s))`, a library that holds `(defn count-of ((s (vec int))) (len (in-of (boxed s))))` and `(defn flag () (in-of (boxed true)))` is the error at `(boxed true)`, although each function runs in a program that calls only that one: in the library, `in-of` returns a borrow for both.

A `ref` that the program writes is an exception: the uncalled function `(defn f (s) (ref (:in (->box s))))` is the error whatever the type of the part, because no call can turn that borrow into a copy.

Another error that only a call of an uncalled function can cause is not reported beside such a borrow, and the borrow is not reported when a type error of that kind stops the check before it judges the borrow.

The check reports no borrow of a temporary where it cannot tell which part of a value holds the borrow, as when a callback reads one part of an item: `(collect (map (zip (split (as-str (str s)) ",") (split s ",")) (fn (p) (first p))))` holds a borrow of the created text, and rustc reports it.

When an iterator step reads an item out of a collection that a name binds, and a function returns a part of the item, the check reports the borrow, whichever part the callback reads.

So with `got` bound to `(vec (pair (as-str (str s)) "x"))`, returning `(collect (map got (fn (p) (second p))))` is `L0510`, while the same step over the `vec` itself, with no name between them, runs.

The step also runs when `got` is bound to a borrow of a temporary, such as `(ref (vec (pair (as-str (str s)) "x")))`, because the name then binds no collection.

rustc reports the lifetime errors the compiler does not see, mapped back to the source and the names the program wrote.
