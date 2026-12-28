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

While it lives, its place cannot change or move, and cannot be borrowed as `mut`, `L0518` and `L0519`; a `mut` loan also stops every other borrow of its place, and every read of it when it is a Copy part of a local.

A read by value never moves a parameter that is Copy by the rule for type parameters in `docs/language/closure-kinds.md`.

So `(defn clamp (low high) (local floor (fn () low)) (if (> low high) high (floor)))` accepts `(clamp 1 5)`.

A call's `mut` borrow begins after its other arguments are read, so `(push! v (len v))` is allowed.

A closure among a call's arguments borrows its captures while the later arguments are read, so in `(pair (fn () (set! x (+ x 1)) x) x)` the second `x` is `L0518`.

A closure that is not `move` and is kept in a value lends each place it uses and does not move, as `mut` when it changes the place, as Rust captures it: in `(local show (fn () base))`, `base` cannot change while `show` is still used, and a closure that reads `(:make c)` leaves `(:year c)` free to change.

The closure value keeps those loans wherever it goes, through a `local` alias, a branch of an `if` or a value that holds it, such as `(some (fn () base))`, and a call's result keeps them only when it can hold a closure, such as the iterator `filter` returns, `(defn same (f) f)` or `(defn wrap (f) (fn () (f)))`.

A closure that moves a capture moves it when the closure is made, so a loan of that capture that is still used later is `L0519`. A `move` closure moves each part that it uses and that is not Copy, even if it only reads the part.

A closure that uses another closure or a borrow keeps the loans that the used value holds.

A closure is Copy when each capture that it takes is Copy and it changes none, and a captured closure is judged by the same rule. So is a named function, a `fn` pointer and a pair, an option or a struct whose parts are all Copy. So after `(local a (fn () n))`, `a` as the value of the block copies the closure, and a returned closure that borrows `a` does not conflict with it.

A `local` that holds a closure or an iterator that a program function returned, alone or inside another value, keeps the loans of that closure or iterator until its block ends, because the function's emitted result is an `impl Fn` or an `impl Iterator`, and Rust runs its drop there.

So after `(local show (same (fn () a)))`, a `(set! a 5)` in the same block is `L0518` even after the last call of `show`, while `(let (show (same (fn () a))) (show))` frees `a` when the `let` ends.

A path counts only if Rust lets it go on, so it ends at a `recur` and at a `rust` template whose value is always a `panic!`, `unreachable!`, `todo!`, `unimplemented!` or `std::process::exit` call. Rust drops there each such `local` of the whole function body that no move took.

A template that the compiler cannot read or that has clauses, and the prelude's `exit`, count as returning.

The loan of a capture that the closure owns, because it copied it or its body moves it, ends at the closure's last use: after `(local show (same ((fn () (fn () a)))))`, a `(set! a 5)` after the last call of `show` runs.

The check does not know a returned closure or iterator that the `local` takes from a `loop`, a closure called in place or a local closure. Its loans end at its last use, and rustc reports a later conflict.

A function type inside the result's type, such as the one in `(option (fn (int) int))`, is an `impl Fn` only when no parameter lends the result a borrow and the result shares no lifetime with a parameter. Otherwise it is a `fn` pointer, which keeps no loan and needs no drop.

So with `(defn inc (x) (+ x 1))` and `(defn chosen (name) (if (> (len name) 0) (some inc) none))`, `(local step (chosen name))` leaves `name` free to change, while `(defn counted (f) (pair f 1))` keeps the loans of `f` until the block ends.

The loans end sooner when the whole `local` moves to a call, another `local`, a `match` arm whose pattern is one name or the block's result, and when a call of an `FnOnce` closure moves the `local` itself.

A `match` arm that takes only a part of the `local`, such as `(some g)`, leaves the loans in place until the block ends, as rustc does.

A local that holds a plain borrow, a `fn` pointer or a closure written in place needs no drop, so its loans end at its last use, even in a pair beside a returned closure.

What moves a value is in `docs/language/loan-moves.md`.

Such a call of a closure value also keeps the loans that the called closure holds on the places its returned closures capture, so `g` in `(local g (make 1))` keeps the loans of `make` on what the closure `make` returns captures, and not the loans `make` takes for the rest of its body.

When the function's emitted result holds an `impl Fn` or an iterator, the call's result keeps the loans of every argument whose parameter can hold a closure or is a type parameter.

A type parameter that the emitted function replaces with the one type it is used at counts as that type. So a parameter that the body moves into a `local`, and that the returned closure does not capture, lends nothing.

When a parameter is itself a closure or an iterator, the result also keeps the loans of every parameter that is a borrow or holds one.

Otherwise the result keeps the loans of each such parameter that the result borrows from, so `(local size (sizer (ref items)))` lends `items` while `size` holds the closure. A parameter of type `(vec (ref string))` that the returned closure captures keeps the loans of its elements in the same way.

A parameter that the emitted function takes by copy lends nothing itself. A borrow that it copies keeps its own loans.

The result keeps these loans whether the function returns the argument or not, as rustc ties an `impl` result to every `impl` parameter, every type parameter and, beside an `impl` parameter, every lifetime: the result of `(defn first-of (f g) f)` keeps the loans of `g` too.

This rule does not apply to a function that another call makes generic over its result, so with a call `(first-of 1 2)` in the program, the result of `first-of` keeps no loan of `g`.

A call whose result cannot hold a closure ends them, so `(collect (filter ...))` or `(max (filter ...))` leaves the captures free to change.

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

  A name that a `match` arm binds, and whose value a borrow leaves the arm with, is declared before the statement that uses the borrow, whether or not that statement binds a name.

  A closure that borrows the name and leaves the arm counts as such a borrow, so `(local f (match (str "ab") (y (fn () (+ (len n) (len y))))))` declares `y` before `f`.

  A closure that outlives the function or loop body that declares the name is `L0510`.

  The arm assigns it where the pattern binds it, so `(println (match (str "tt") (y (as-str y))))` emits `let y; println!("{}", { y = "tt".to_string(); y.as_str() });`.

  When the pattern binds the name inside a case or a struct, the pattern binds `y_2` and the arm starts with `y = y_2;`.

  A statement that declares such a name and has forms after it goes into its own block, so the value drops at the end of the statement and not at the end of the function.

  The block holds only such names.

  An `owner` that the statement needs is declared before the block, as `let owner; { let v; out.push(...); }`, so it still drops at the end of the enclosing body.

  When the value of such an `owner` binds before the statement, each name that the value assigns is declared before that `owner`, outside the block.

  A loop declares the name at the start of each turn.

  A `match` whose value nothing uses declares no name further out, and neither does a `match` or a block in one of its arms whose value goes only into that value.

  When the pattern is one name and the matched value may lend a temporary, as in `(match (pair (ref (vec 1)) (str "a")) (w ...))`, the name stays in its arm, where its `let` keeps the temporary.

  A part of the matched value whose type holds a borrow may lend one unless it is a name, a literal, a case, a struct or a pair of such parts, or a `ref` of a local, of its field, of a literal or of a `def` that emits no template.

  A call therefore keeps the name in its arm, even `(vec "a")`, and so does a `def` that emits as its template, because the text of a template can borrow what it builds, as `&[{0}, {1}]` does.

  In an `if`, a block or a `match` inside the matched value, the rule reads the value of each branch.

  A name whose value may run a destructor stays in its arm, so the destructor still runs at the end of the arm.

  A pattern on a reference binds references, so no name inside it is declared further out.

  Only the first form of a block binds before the `let`, because a later form can read the block's earlier locals, so the value of a named call that reorders its arguments, such as `(cut :size 2 :text (as-str (:title (make-page "ab"))))`, binds before the `let` that holds the call, and a value after another local of the block is assigned in place.

  A template that binds its arguments and whose result holds a borrow keeps each such argument value the same way, in an `owner` declared before the statement that holds the call, whether or not that statement binds a name, so `(println (longer (as-str (announced "aa")) (as-str (announced "b"))))` declares `owner` and `owner_2` before the `println!`.

  A template inside a closure, a block or a `match` arm keeps its values in that body's statement.

  A borrow that Rust extends to the binding, such as `(let (text (ref (str name "-d"))) ...)`, a `ref` in a struct field or a case payload, or `(let (title (:title (make-page))) ...)`, stays in place.

  A template that runs an argument inside a closure or a loop builds the argument's temporaries there, where no `owner` can keep them, so when the template's result holds a borrow and the template's signature ties that argument's parameter to the result, an argument that lends a temporary is an error, `L0521`, from the ownership stage.

  An argument whose parameter the result does not borrow, as `{1}` in `{0}.iter().find(|s| s.len() == {1}.len())` with a result that borrows only `{0}`, may lend a temporary, and the temporary lives until the closure returns.

  No `owner` is lifted out of an argument that a template runs inside a closure or a loop.

  A closure starts at a `|` that begins an expression, and a loop body is the block after `loop`, `while` or `for`, with a `while` condition counted as part of its loop.

  Its help binds the value with `let` before the call, which builds the value once, before the template runs.
