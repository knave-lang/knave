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

A `mut` loan also conflicts with itself when a loop makes it again while a value still holds it from an earlier pass. So a loop that runs `(local t (vec (mut a)))`, then `(println (len k))`, then `(set! k t)` is `L0518`.

A loan from an earlier pass does not conflict with the new one when the local it lends was declared, or got a new value, since the loan began. So a loop can walk down nested values with `(recur (next-of cur))`, where `cur` holds a `mut` reference.

This rule covers only the loans that a `set!` or a `recur` can end.

A pass that ends in `recur` never reaches the code after the loop, so a loan it makes lives there only if a later pass keeps it.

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

The `mut` borrow of a call argument is the exception: it begins at the call, by the rule for `(push! v (len v))` below. So `(set! x (bump! (mut v) (len v)))` is allowed.

The check reads the written type of a Rust template and not its text, so a template whose text is done with a borrow before a later argument changes the place is still `L0518`. To correct it, bind the later argument to a `local` first: `(local added (do (push! a 2) 0))`, then `(set! x (size-plus a added))`.

A change in a later operand is `L0518` even on a path that a template such as `panic!()` ends, because the check does not see that the path never returns. The same correction applies: compute the later operand in a `local` first.

A value that one arm of an `if` or a `match` reads is live on that arm and not on the others. So in `(set! x (if long (do (push! y (char "c")) (vec "r")) (clone x)))`, `y` can change on the first arm.

A `set!` of a local whose value has a destructor, or may have one, also uses the old value, because Rust drops the old value there. The check counts this use even when the old value has moved out.

A read by value never moves a parameter that is Copy by the rule for type parameters in `docs/language/closure-kinds.md`.

So `(defn clamp (low high) (local floor (fn () low)) (if (> low high) high (floor)))` accepts `(clamp 1 5)`.

A call's `mut` borrow of a place begins after its other arguments are read, so `(push! v (len v))` is allowed. A written `(mut v)` argument follows the same rule, except in two positions where Rust makes the borrow at the argument:

- at a parameter of a Rust template whose written type is not a `mut` reference, as in `(pair (mut v) 1)` or `(vec (mut v))`
- at a parameter of a trait method that is not its receiver

A written `(mut v)` also conflicts with a later argument that reads another value that holds a loan of `v`, such as `(len r)` after `(local r (vec (ref v)))`, unless the callee is a function and that argument or a later one also reads `v`. To correct `(bump! (mut v) (len r))`, read `r` into a `local` first: `(local n (len r))`, then `(bump! (mut v) n)`.

A closure that is not `move` and is kept in a value lends each place it uses and does not move, as `mut` when it changes the place, as Rust captures it: in `(local show (fn () base))`, `base` cannot change while `show` is still used, and a closure that reads `(:make c)` leaves `(:year c)` free to change.

The closure value keeps those loans wherever it goes, through a `local` alias, a branch of an `if` or a value that holds it, such as `(some (fn () base))`, and a call's result keeps them only when it can hold a closure, such as the iterator `filter` returns, `(defn same (f) f)` or `(defn wrap (f) (fn () (f)))`.

Such a call of a closure value also keeps the loans that the called closure holds on the places its returned closures capture, so `g` in `(local g (make 1))` keeps the loans of `make` on what the closure `make` returns captures, and not the loans `make` takes for the rest of its body.

When the function's own result type can hold a closure, the call's result keeps the loans of every argument whose parameter can hold a closure or is a type parameter. When a parameter is itself a closure or an iterator, the result also keeps the loans of every borrowed parameter.

The result keeps these loans whether the function returns the argument or not, as rustc ties an `impl` result to every `impl` parameter, every type parameter and, beside an `impl` parameter, every lifetime: the result of `(defn first-of (f g) f)` keeps the loans of `g` too.

This rule does not apply to a function that another call makes generic over its result, so with a call `(first-of 1 2)` in the program, the result of `first-of` keeps no loan of `g`.

A call whose result cannot hold a closure ends them, so `(collect (filter ...))` or `(max (filter ...))` leaves the captures free to change.

A borrow of a capture that the closure returns is not ended when it reaches the result: `(collect (map v (fn (e) (pair e (as-str z)))))` keeps lending `z`.

`check` decides loans in the functions of the program's own modules, not the prelude's.

A template's result lends what its ties say, and a function's result lends each argument whose parameter the result borrows, the parameters its emitted lifetime ties to the result, so `(local r (first-of v))` lends `v` while `r` is used.

A result that ties only part of a parameter, such as one lifetime of a `(pair (ref 'a str) (ref 'b str))`, lends that part of the argument, whether the argument is written in the call, held by a local or passed through another function ([RFC 0101](../../rfcs/0101-a-partial-tie-lends-its-part.md)).

A pattern or a field read that takes one part of a value takes only the loans of that part.

## Loans beneath a reference

[loans-beneath-references.md](loans-beneath-references.md) says which loans a borrow keeps from behind its reference.

## Parts through a passed function

A closure or a named function passed to a call shows where each part of its argument goes, so the parts stay apart through the call when the callee's type ties its result to what the function returns: in `(collect (map ps (fn (p) (pair (second p) (first p)))))`, each item lends the two halves of `p` swapped.

What the closure returns lends whole when it is itself a closure, an iterator or a trait object, when the closure changes a value that it returns, or when the closure is held by a local.

A call in the closure's body can take a borrow that its result does not show, as a call of a closure held by a local does. Each part of the closure's result that the call's result reaches then lends every part of the closure's arguments, even when another branch gives that part a borrow that the types show.

## Borrows that a call does not show

A call or a store can take a borrow that no value shows. [lost-borrows.md](lost-borrows.md) says which values may then hold it and what they lend.

## Values that lend whole

A closure, an iterator or a trait object that the value keeps lends whole, because its type does not show which part holds a loan.

So does a value that sits more than 12 steps deep in a type, where each type argument and each reference is one step, or that sits past the first 15 type arguments or lifetimes of one type.

## rustc

Any lifetime or aliasing error that slips past these checks, such as one through a trait method's result, a closure's capture or a borrow that outlives its local, comes from rustc, mapped back to the source and the user's names.

## Borrows of temporaries

- A borrow of a value that a call or a constructor builds lives as long as the binding that holds it, except where the rule for a name that is never mentioned ends it sooner.

  When a `local`, or a temporary that a call or a template binds, holds a borrow of such a value, and Rust would drop the value at the end of the statement, the value goes into an `owner` binding.

  A temporary has an effect when its drop can run code that the program can see, such as a `destructor` or the drop of a program's own `deftype`. A closure, a trait object, an iterator, a type parameter that is not `copy` and a prelude type whose `deftype` does not write `(drop none)` count too.

  If a definition never mentions the name of a `let` or a `local`, the statement goes into its own Rust block, so each `owner` drops before the body runs. `(let (p (pair (peek (lock-it c)) 1)) (println (free? c)))` emits `{ let owner = ...; let p = (peek(&owner), 1); }` ahead of the `println!`.

  The statement gets the block only when each of these conditions holds:

  - One of the temporaries that the statement keeps has an effect, and the drop of the name's own type has none.
  - The way from the statement to each `owner` passes only through calls, structs, cases, fields, written `ref`s, `try` and the branches of an `if`.
  - Each callee on the way is a definition, a trait method or a `rust` template, and not a local.
  - No `rust` template that the program writes is a callee on the way while its text, a type clause or its `lent` clause mentions a local of the definition. A local is each binding of the definition, such as a parameter, a name in a pattern or a name of an inner function, in scope or not.
  - No temporary holds a borrow, and no other argument or part on the way can store one.
  - Each field read and each written `ref` on the way is inside an argument of a call.
  - No Rust text of the definition mentions `owner`, because Rust text can read the temporary through its emitted name.

  An argument or a part can store the borrow when it is passed as `mut`, or when its type holds a reference, a function, a trait object or a Rust type without `(drop none)`.

  A template that mentions a local can store the borrow in it, as `(rust "{{ refs.push({0}); {0} }}" ...)` stores it in `refs`.

  A temporary holds a borrow when its type holds a reference, a function, a trait object, an iterator or a Rust type whose text names a reference or a lifetime other than `'static`.

  A Rust type that borrows from the program writes that lifetime in its text, as in `(deftype view (rust "std::slice::Iter<'_, i64>"))`. If the text leaves the lifetime out, rustc can refuse a program in which a template stores a borrow of the temporary.

  Rust text mentions a name when it holds the emitted name as a word, as `(rust "**xyz" i64)` mentions `xyz`. The word counts with or without the `r#` of a keyword and the number that shadowing adds, so `xyz_2` mentions each `xyz` of the definition.

  Rust text that the compiler cannot read whole mentions every name, `owner` included. The compiler reads a text whole only when each of these conditions holds:

  - The text is one Rust expression that the compiler can read, as `L0247` lists them, or one block from its first `{{` to its last `}}`. A further statement or item, as in `(rust "f({0}); let extra = 5" ...)`, leaves a binding behind.
  - Each macro that it calls is `print!`, `println!`, `eprint!`, `eprintln!`, `format!`, `vec!`, `write!` or `writeln!` of the standard library, because another one, such as `include!`, can write any name.
  - It holds no `macro_rules!`, no `extern` and no attribute. Each `use` in it imports from `std`, `core` or `alloc` and renames nothing except to `_`.
  - No placeholder touches a letter, a digit, `_`, `r#`, a backslash or another placeholder, because `**{0}een` can spell `seen`.
  - It holds no character outside ASCII, no `\u` or `\x` escape and no backslash at the end of a line.

  Rust text is each text of a `rust` template that the program writes in the definition, or that a `def` of the program names and the definition uses. The texts of a template are the template itself, each type clause and the `lent` clause.

  A template that a macro of the program writes counts, and so does a template of a program's own module under a `prelude/` directory. The templates of the prelude do not count, and a string literal is no Rust text.

  In every other case the temporaries live until the body ends. So `(let (x (push-view! v (peek (lock-it c)))) ...)` keeps the lock, and so does `(let (x (ref (lock-it c))) ...)`.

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

  A name that a `match` arm binds, and whose value a borrow leaves the arm with, is declared before the statement, as `docs/language/match-names.md` says.

  Only the first form of a block binds before the `let`, because a later form can read the block's earlier locals, so the value of a named call that reorders its arguments, such as `(cut :size 2 :text (as-str (:title (make-page "ab"))))`, binds before the `let` that holds the call, and a value after another local of the block is assigned in place.

  A template that binds its arguments and whose result holds a borrow keeps each such argument value the same way, in an `owner` declared before the statement that holds the call, whether or not that statement binds a name, so `(println (longer (as-str (announced "aa")) (as-str (announced "b"))))` declares `owner` and `owner_2` before the `println!`.

  A template inside a closure, a block or a `match` arm keeps its values in that body's statement.

  A borrow that Rust extends to the binding, such as `(let (text (ref (str name "-d"))) ...)`, a `ref` in a struct field or a case payload, or `(let (title (:title (make-page))) ...)`, stays in place.

  A template that runs an argument inside a closure or a loop builds the argument's temporaries there, where no `owner` can keep them, so when the template's result holds a borrow and the template's signature ties that argument's parameter to the result, an argument that lends a temporary is an error, `L0521`, from the ownership stage.

  An argument whose parameter the result does not borrow, as `{1}` in `{0}.iter().find(|s| s.len() == {1}.len())` with a result that borrows only `{0}`, may lend a temporary, and the temporary lives until the closure returns.

  No `owner` is lifted out of an argument that a template runs inside a closure or a loop.

  A closure starts at a `|` that begins an expression, and a loop body is the block after `loop`, `while` or `for`, with a `while` condition counted as part of its loop.

  Its help binds the value with `let` before the call, which builds the value once, before the template runs.
