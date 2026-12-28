# Loans

## Stored borrows

A parameter whose borrow the body stores into another parameter shares that parameter's lifetime, as a returned borrow shares the result's.

A call stores an argument when the argument's parameter type appears inside the referent of a `mut` parameter of the callee, as `a` does in `push!`'s `(fn ((mut (vec a)) a) unit)`, or when the callee's body stores it.

The stored parameter and every elided borrow inside the target's referent take the shared lifetime `'a`, and each reference that the write goes through stays elided, except a `mut` inside a generic struct, so the caller can use the target again: `(defn add-car! (cars car) (push! cars car))` with a borrowed struct `car` emits `fn add_car<'a>(cars: &mut Vec<Car<'a>>, car: Car<'a>)`.

A write below a `mut` element goes through two references, so `(set! (at (at lists 0) 0) name)` on a `(mut (vec (mut (vec (ref str)))))` parameter emits `lists: &mut [&mut Vec<&'a str>]`.

A map key that a `set!` looks up is not stored, so a key parameter keeps its own reference elided, and the borrows inside that reference share the lifetime of the map's keys. With `tag` holding `:name str`, `(set! (at counts key) 2)` on a `(mut (hash-map (ref tag) int))` and a `(ref tag)` emits `fn count<'a>(counts: &mut HashMap<&'a Tag<'a>, i64>, key: &Tag<'a>)`.

A `(ref str)` key holds no borrow inside its reference, so it shares nothing with the map.

A key that the body also returns, stores or passes to the next turn of a loop, or that a call computes from the parameter, shares its whole type.

A stored value that borrows from no parameter, such as a struct of literals, adds no lifetime.

A tail call or `recur` that passes one parameter's borrow as another parameter's next value stores it in that parameter, so both parameters take the shared lifetime in their whole types, because the loop assigns one to the other.

`(recur years spare label (- count 1))` on two `(mut (vec int))` parameters emits `fn fill<'a>(mut spare: &'a mut Vec<i64>, mut years: &'a mut Vec<i64>, label: &str, mut count: i64)`.

A swapped parameter that also stores a borrow keeps rustc's lifetime error, because one shared lifetime cannot type both its reference and its elements.

A parameter that the call passes unchanged, such as `label`, keeps its own lifetime.

## Loans

A borrow is a loan of a place: a local and the fields it reads.

A borrow of an element lends the whole collection, and two different fields of one value do not overlap.

A loan lives wherever a value that holds it is still used, and from the loan to every exit when the function returns it.

While it lives, its place cannot change or move, and cannot be borrowed as `mut`, `L0518` and `L0519`; a `mut` loan also stops every other borrow of its place.

A read by value never moves a parameter that is Copy by the rule for type parameters in `docs/language/closure-kinds.md`.

So `(defn clamp (low high) (local floor (fn () low)) (if (> low high) high (floor)))` accepts `(clamp 1 5)`.

A call's `mut` borrow begins after its other arguments are read, so `(push! v (len v))` is allowed.

A closure that is not `move` and is kept in a value lends each place it uses and does not move, as `mut` when it changes the place, as Rust captures it: in `(local show (fn () base))`, `base` cannot change while `show` is still used, and a closure that reads `(:make c)` leaves `(:year c)` free to change.

The closure value keeps those loans wherever it goes, through a `local` alias, a branch of an `if` or a value that holds it, such as `(some (fn () base))`, and a call's result keeps them only when it can hold a closure, such as the iterator `filter` returns, `(defn same (f) f)` or `(defn wrap (f) (fn () (f)))`.

Such a call of a closure value also keeps the loans that the called closure holds on the places its returned closures capture, so `g` in `(local g (make 1))` keeps the loans of `make` on what the closure `make` returns captures, and not the loans `make` takes for the rest of its body.

When the function's own result type can hold a closure, the call's result keeps the loans of every argument whose parameter can hold a closure or is a type parameter. When a parameter is itself a closure or an iterator, the result also keeps the loans of every borrowed parameter.

The result keeps these loans whether the function returns the argument or not, as rustc ties an `impl` result to every `impl` parameter, every type parameter and, beside an `impl` parameter, every lifetime: the result of `(defn first-of (f g) f)` keeps the loans of `g` too.

This rule does not apply to a function that another call makes generic over its result, so with a call `(first-of 1 2)` in the program, the result of `first-of` keeps no loan of `g`.

A call whose result cannot hold a closure ends them, so `(collect (filter ...))` or `(max (filter ...))` leaves the captures free to change.

`check` decides loans in the functions of the program's own modules, not the prelude's.

A template's result lends what its ties say, and a function's result lends each argument whose parameter the result borrows, the parameters its emitted lifetime ties to the result, so `(local r (first-of v))` lends `v` while `r` is used.

A result that ties only part of a parameter, such as one lifetime of a `(pair (ref 'a str) (ref 'b str))`, lends nothing for now, and rustc checks that argument.

## rustc

Any lifetime or aliasing error that slips past these checks, such as one through a trait method's result, a closure's capture or a borrow that outlives its local, comes from rustc, mapped back to the source and the user's names.

## Borrows of matched values

A name that a `match` arm binds, and whose value a borrow leaves the arm with, is declared before the statement that uses the borrow, whether or not that statement binds a name.

The arm assigns it where the pattern binds it, so `(println (match (str "tt") (y (as-str y))))` emits `let y; println!("{}", { y = "tt".to_string(); y.as_str() });`.

When the pattern binds the name inside a case or a struct, the pattern binds `y_2` and the arm starts with `y = y_2;`.

A statement that declares such a name and has forms after it goes into its own block, so the value drops at the end of the statement and not at the end of the function.

The block holds only such names.

An `owner` that the statement needs is declared before the block, as `let owner; { let v; out.push(...); }`, so it still drops at the end of the enclosing body. An `owner` whose drop does something is declared inside the block, so it drops at the end of the statement.

When the value of such an `owner` binds before the statement, each name that the value assigns is declared before that `owner`, outside the block.

A loop declares the name at the start of each turn.

A `match` whose value nothing uses declares no name further out, and neither does a `match` or a block in one of its arms whose value goes only into that value.

When the pattern is one name and the matched value may lend a temporary, as in `(match (pair (ref (vec 1)) (str "a")) (w ...))`, the name stays in its arm, where an `owner` keeps the temporary.

A part of the matched value whose type holds a borrow may lend one unless it is a name, a literal, a case, a struct or a pair of such parts, or a `ref` of a local, of its field, of a literal or of a `def` that emits no template.

A call therefore keeps the name in its arm, even `(vec "a")`, and so does a `def` that emits as its template, because the text of a template can borrow what it builds, as `&[{0}, {1}]` does.

In an `if`, a block or a `match` inside the matched value, the rule reads the value of each branch.

A name whose value may run a destructor stays in its arm, so the destructor still runs at the end of the arm.

A pattern on a reference binds references, so no name inside it is declared further out.

## Borrows of locals

A returned borrow of a local value is an error, `L0510`, because the local is dropped when the function returns.

A local of a nested block, such as a `let` local, a `local` inside a `loop` or a `match` binder, is labeled as dropped at the end of its block.

The check covers every function and closure.

A parameter that owns its value is a local, so `(let (first (fn (items) (at items 0))) ...)` is the error, where it would emit `|items: Vec<i64>| &items[0]`.

The result of a call, an `if`, a `match` or a block is a temporary that Rust drops when the function returns, so a borrow of it is a borrow of a local, even when every branch returns a parameter that the function borrows, because the borrow then points at the temporary reference.

A call that only passes such a result through, as `(at (do (println 1) years) 0)` does, borrows the parameter's referent and runs: a `match` arm `(none (at (vec 0) 0))` is the error, where it would emit `&vec![0_i64][0]`.

Rust promotes a borrow of a constant expression to `'static` instead, so a borrow of a template over constants runs: `(ref (+ 1 2))` emits `&(1_i64 + 2_i64)`, and `(ref (pair "Leaf" 2019))` emits `&("Leaf", 2019_i64)`.

A constant is a literal, a top-level `def` whose value is a constant and that emits as a Rust `const` or as its template, so not one that calls a function and not one that emits as a `LazyLock` static, such as `(def base (do 2019))`, a template over constants, a case or a struct of constants, or a block whose last form is a constant.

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

The check can miss a borrow read out of a generic struct that the program builds at more than one type, as `(second (:in (:in b)))` reads one with `(defstruct (box a) :in a)` and `b` bound to `(->box (->box (pair 1 text)))`. rustc reports the lifetime errors the compiler does not see, mapped back to the source and the names the program wrote.
