# Loans

## Stored borrows

A parameter whose borrow the body stores into another parameter shares that parameter's lifetime, as a returned borrow shares the result's.

A call stores an argument when the argument's parameter type appears inside the referent of a `mut` parameter of the callee, as `a` does in `push!`'s `(fn ((mut (vec a)) a) unit)`, or when the callee's body stores it.

The stored parameter and every elided borrow inside the target's referent take the shared lifetime `'a`, and the target's own reference stays elided, so the caller can use the target again: `(defn add-car! (cars car) (push! cars car))` with a borrowed struct `car` emits `fn add_car<'a>(cars: &mut Vec<Car<'a>>, car: Car<'a>)`.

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

A call's `mut` borrow begins after its other arguments are read, so `(push! v (len v))` is allowed.

A closure that is not `move` and is kept in a value lends each place it uses and does not move, as `mut` when it changes the place, as Rust captures it: in `(local show (fn () base))`, `base` cannot change while `show` is still used, and a closure that reads `(:make c)` leaves `(:year c)` free to change.

The closure value keeps those loans wherever it goes, through a `local` alias, a branch of an `if` or a value that holds it, such as `(some (fn () base))`, and a call's result keeps them only when it can hold a closure, such as the iterator `filter` returns, `(defn same (f) f)` or `(defn wrap (f) (fn () (f)))`.

Such a call of a closure value also keeps the loans that the called closure holds on the places its returned closures capture, so `g` in `(local g (make 1))` keeps the loans of `make` on what the closure `make` returns captures, and not the loans `make` takes for the rest of its body.

When the function's own result type can hold a closure, the call's result keeps the loans of every argument whose parameter can hold a closure or is a type parameter. When a parameter is itself a closure or an iterator, the result also keeps the loans of every borrowed parameter.

The result keeps these loans whether the function returns the argument or not, as rustc ties an `impl` result to every `impl` parameter, every type parameter and, beside an `impl` parameter, every lifetime: the result of `(defn first-of (f g) f)` keeps the loans of `g` too.

This rule does not apply to a function that another call makes generic over its result, so with a call `(first-of 1 2)` in the program, the result of `first-of` keeps no loan of `g`.

A call whose result cannot hold a closure ends them, so `(collect (filter ...))` or `(max (filter ...))` leaves the captures free to change.

An iterator step whose items come from its callback, such as `map`, lends its source until the items are read, and each item holds what the callback returns of the source's item: `(collect (map colors name-of))` leaves `colors` free when `name-of` returns written text, and `(collect (map names (fn (x) (as-str x))))` keeps the loan of `names`.

Each item also holds what the callback returns of its captures, so `(collect (map order (fn (index) (at names (deref index)))))` keeps the loan of `names`.

The check follows the item through the closures that the callback calls.

A loan that an iterator holds and its item type cannot, such as the loan of `v` in `(copied v)` or of the separator in `(split s (as-str t))`, ends at the call that reads the items: `(collect (copied (vec (trim s))))` returns the views of `s`, and `(take (copied v) 1)` still holds `v`.

A lambda written in the call keeps the layers of its item apart, so `(collect (map v (fn (x) (deref x))))` leaves `v` free.

A closure that a `let` binds or a branch chooses takes one lifetime at every layer of a parameter that reaches its result, so a callback that is such a closure, or calls one, keeps every loan of the item.

A callback that names a function holds what the function's signature lends.

A callback that assigns, changes a value in place, passes a closure on or calls a closure that the check cannot see keeps every loan of a local that its items come from.

Such a callback keeps a loan that an earlier callback took from its captures only where the check sees the callback return it.

A value copied out through a borrow, such as `(:text v)` for a borrowed `v` that stores a `(ref str)`, holds what `v` stores and not the loan of `v`, even when a reference to a reference leads to `v`.

An update such as `(assoc v :text s)` holds the loans of the values that it writes and, of the loans of `v`, those that a field it does not replace can hold.

Where a function returns a borrow, or a struct or an enum stores one, the emitted Rust gives each reference of its type a lifetime, and a loan lies on every reference that shares the loan's lifetime and on no other.

A type that writes no lifetime gives all of its references one, so a value read through a stored borrow keeps every loan.

A type that writes lifetimes keeps two names apart, so `(ref 'a (ref 'b str))` separates the two loans and `(ref 'a (ref 'a str))` does not, whatever the other fields or parameters write.

A lifetime lives at least as long as each lifetime around it, so a loan under `'b` in `(ref 'a (ref 'b str))` also counts under `'a`.

In a struct or an enum that writes lifetimes, a reference without one and a type that itself holds borrows, such as `view` in `(ref 'b view)`, take the first lifetime that the declaration writes.

`check` decides loans in the functions of the program's own modules, not the prelude's.

A template's result lends what its ties say, and a function's result lends each argument whose parameter the result borrows, the parameters its emitted lifetime ties to the result, so `(local r (first-of v))` lends `v` while `r` is used.

A result that ties only part of a parameter, such as one lifetime of a `(pair (ref 'a str) (ref 'b str))`, lends nothing for now, and rustc checks that argument.

## rustc

Any lifetime or aliasing error that slips past these checks, such as one through a trait method's result, a closure's capture or a borrow that outlives its local, comes from rustc, mapped back to the source and the user's names.

## Borrows of temporaries

- A borrow of a value that a call or a constructor builds lives as long as the binding that holds it.

  When a `local`, or a temporary that a call or a template binds, holds a borrow of such a value, and Rust would drop the value at the end of the statement, the value goes into an `owner` binding.

  By default the `let` first declares `owner` and the value is assigned to it where it is written, as `{ owner = value; &owner }`, so every form runs where and as often as it is written: a value in a branch of an `if` or a `match`, the last form of a block or an argument of a template runs only when its code does.

  The value binds before the `let` instead, as `let owner = value;`, when two conditions hold on the way from the `let` to the value.

  Every operand written ahead of the value is a literal, so a local, a global or a closure ahead keeps the first form.

  Every callee on the way is a `defn` name, or a `rust` template with no block, closure, branch, loop or `;` that uses each placeholder once and runs nothing before the lent placeholder but placeholders of literals.

  So `(let (letter (first-letter (as-str (str name "-a")))) ...)` emits `let owner = format!("{}-a", name); let letter = first_letter(owner.as_str());`, and `(keep n (as-str (announced "x")))` with a local `n` assigns the value in place.

  A borrow of a field of such a value is a borrow of the value, through any number of written `ref`s, so `(:title (ref (ref (make-page name))))` binds `let owner = make_page(name);`.

  A borrow of a borrow binds the inner borrow, because the emitted Rust gives both borrows one lifetime: `(label-of (ref (ref page)))` emits `let owner = &page; label_of(&owner)`, and where the value is assigned in place, each borrow gets its own owner.

  When a `local`, or a temporary that a call or a template binds, holds a block whose value holds a borrow, the owner of each `local` written directly in the block is declared before that binding and assigned inside the block, as `owner = value;` where the short form would bind it, so a borrow that the block returns outlives the block.

  A `local` of the block that the block's value borrows, through a `ref`, a field read, a borrowed argument or another `local` of the block, is declared before that binding as well, with its `mut` and its written type, and assigned where it is written: `(do (local page (make-page name)) (title-of (ref page)))` emits `let page; let shown = { page = make_page(name); title_of(&page) };`.

  A block of one `local` that returns it is that `local`'s value.

  A `local` in any other block whose value holds a borrow, or in a `match` arm, is on the way to that value.

  Only the first form of a block binds before the `let`, because a later form can read the block's earlier locals, so the value of a named call that reorders its arguments, such as `(cut :size 2 :text (as-str (:title (make-page "ab"))))`, binds before the `let` that holds the call, and a value after another local of the block is assigned in place.

  A template that binds its arguments and whose result holds a borrow keeps each such argument value the same way, in an `owner` declared before the statement that holds the call, whether or not that statement binds a name, so `(println (longer (as-str (announced "aa")) (as-str (announced "b"))))` declares `owner` and `owner_2` before the `println!`.

  A template inside a closure, a block or a `match` arm keeps its values in that body's statement.

  A borrow that Rust extends to the binding, such as `(let (text (ref (str name "-d"))) ...)`, a `ref` in a struct field or a case payload, or `(let (title (:title (make-page))) ...)`, stays in place.

  A template that runs an argument inside a closure or a loop builds the argument's temporaries there, where no `owner` can keep them, so when the template's result holds a borrow and the template's signature ties that argument's parameter to the result, an argument that lends a temporary is an error, `L0521`, from the ownership stage.

  An argument whose parameter the result does not borrow, as `{1}` in `{0}.iter().find(|s| s.len() == {1}.len())` with a result that borrows only `{0}`, may lend a temporary, and the temporary lives until the closure returns.

  No `owner` is lifted out of an argument that a template runs inside a closure or a loop.

  A closure starts at a `|` that begins an expression, and a loop body is the block after `loop`, `while` or `for`, with a `while` condition counted as part of its loop.

  Its help binds the value with `let` before the call, which builds the value once, before the template runs.

## Borrows of locals

A returned borrow of a local value is an error, `L0510`, because the local is dropped when the function returns.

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

Returning a borrow of a temporary that a call takes is the error too: with `(defn lines-of (o) (:lines o))`, `(lines-of (->order :id 7 :lines (vec 3 4)))` is the error as the result itself, bound by a `let` that the body returns, or inside a value the body builds, such as `(some (lines-of ...))`.

A result that holds a borrow the temporary only stored, as `(text-of (->view :text name))` does for a `str` field, borrows nothing of the temporary and runs.

The check can miss a borrow read out of a generic struct that the program builds at more than one type, as `(second (:in (:in b)))` reads one with `(defstruct (box a) :in a)` and `b` bound to `(->box (->box (pair 1 text)))`.

The check reports no borrow of a temporary, and no borrow that a callback took from its captures, where it cannot tell which part of a value holds the borrow, as when a callback reads one part of an item: `(collect (map (zip (split (as-str (str s)) ",") (split s ",")) (fn (p) (first p))))` holds a borrow of the created text, and rustc reports it.

When an iterator step reads an item out of a collection that a name binds, and a function returns a part of the item, the check reports the borrow, whichever part the callback reads.

So with `got` bound to `(vec (pair (as-str (str s)) "x"))`, returning `(collect (map got (fn (p) (second p))))` is `L0510`, while the same step over the `vec` itself, with no name between them, runs.

The step also runs when `got` is bound to a borrow of a temporary, such as `(ref (vec (pair (as-str (str s)) "x")))`, because the name then binds no collection.

rustc reports the lifetime errors the compiler does not see, mapped back to the source and the names the program wrote.
