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
