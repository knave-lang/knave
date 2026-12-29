# Loans

## Stored borrows

A parameter whose borrow the body stores into another parameter shares that parameter's lifetime, as a returned borrow shares the result's.

A local that starts as a copy of a parameter is its own place, so a store into the local changes no parameter. In `(let (held next) (set! held place))`, `next` and `place` share one lifetime, because both reach `held`.

The parameter of a `loop` is such a local too: it holds its first value and each value that `recur` gives it.

In `(set! place (loop (held place count 0) (if (< count 1) (recur next (+ count 1)) held)))`, `place` and `next` share one lifetime.

A call stores an argument when the argument's parameter type appears inside the referent of a `mut` parameter of the callee, as `a` does in `push!`'s `(fn ((mut (vec a)) a) unit)`, or when the callee's body stores it.

The stored parameter and every elided borrow inside the target's referent take the shared lifetime `'a`, and each reference that the write goes through stays elided, except a `mut` inside a generic struct, so the caller can use the target again: `(defn add-car! (cars car) (push! cars car))` with a borrowed struct `car` emits `fn add_car<'a>(cars: &mut Vec<Car<'a>>, car: Car<'a>)`.

A write below a `mut` element goes through two references, so `(set! (at (at lists 0) 0) name)` on a `(mut (vec (mut (vec (ref str)))))` parameter emits `lists: &mut [&mut Vec<&'a str>]`.

A map key that a `set!` looks up is not stored, so a key parameter keeps its own reference elided, and the borrows inside that reference share the lifetime of the map's keys. With `tag` holding `:name str`, `(set! (at counts key) 2)` on a `(mut (hash-map (ref tag) int))` and a `(ref tag)` emits `fn count<'a>(counts: &mut HashMap<&'a Tag<'a>, i64>, key: &Tag<'a>)`.

A `(ref str)` key holds no borrow inside its reference, so it shares nothing with the map.

A key that the body also returns, stores or passes to the next turn of a loop, or that a call computes from the parameter, shares its whole type.

A returned or stored borrow that a parameter's referent holds, such as the text in an `(option (ref str))`, ties that borrow alone, so the parameter's own reference stays elided: `(defn replace! (place next) (set! place next) place)` emits `fn replace<'a>(place: &mut Option<&'a str>, next: Option<&'a str>) -> Option<&'a str>`, and the caller can use the place beside the result.

A clone of the parameter holds only what the parameter's referent holds, so returning `(clone place)` ties that borrow alone too.

A parameter that a callee stores into takes one lifetime for every borrow in its type, as the callee's parameter does: with `(defn put! (place next) (set! place next))`, `(defn reset! (place) (put! place (pair "b" "y")))` emits `fn reset<'a>(place: &mut (&'a str, &'a str))`.

The parameter's own reference takes the shared lifetime too when a borrow of the parameter or of a part that the parameter owns leaves the function, as `(ref place)` does.

A call of a generic function counts as such a borrow when the type of the parameter that takes it holds a type parameter that the result holds too.

With `(defn hold (item) (some item))` called at two types, `(hold place)` returns the borrow of `place`.

A type parameter of the result also stands for each type parameter that a function parameter or a bound turns into it.

A stored value that borrows from no parameter, such as a struct of literals, adds no lifetime.

A value that comes out of a parameter and goes back into the same parameter ties it to nothing else, so its caller can use the parameter beside a result that lives shorter: `(defn show-as! (place label) (let (old place) (set! place none) (prn place) (set! place old)) label)` emits `fn show_as<'a>(place: &mut Option<&str>, label: Option<&'a str>) -> Option<&'a str>`.

The rule holds for the parameter itself, a local, a `match` binder, a field and a clone. A store that may also put another parameter's borrow there, such as `(set! place (if keep? old next))`, still ties the two.

A store that moves a borrow from one part of a parameter to another ties the parts to each other alone, under a lifetime that the result does not use. `(defn swap! (both label) (match both ((pair left right) (set! both (pair right left)))) label)` emits `fn swap<'a, 'b>(both: &mut (&'b str, &'b str), label: &'a str) -> &'a str`.

A tail call or `recur` that passes one parameter's borrow as another parameter's next value stores it in that parameter, so both parameters take the shared lifetime in their whole types, because the loop assigns one to the other.

`(recur years spare label (- count 1))` on two `(mut (vec int))` parameters emits `fn fill<'a>(mut spare: &'a mut Vec<i64>, mut years: &'a mut Vec<i64>, label: &str, mut count: i64)`.

A swapped parameter that also stores a borrow keeps rustc's lifetime error, because one shared lifetime cannot type both its reference and its elements.

A parameter that the call passes unchanged, such as `label`, keeps its own lifetime.

## Loans

A borrow is a loan of a place: a local and the fields it reads.

A borrow of an element lends the whole collection, and two different fields of one value do not overlap.

A loan lives wherever a value that holds it is still used, and from the loan to every exit when the function returns it.

While it lives, its place cannot change or move, and cannot be borrowed as `mut`, `L0518` and `L0519`; a place behind a `mut` parameter follows the same rule, and a `mut` loan also stops every other borrow of its place.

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

A template's result lends what its ties say, and a function's result lends each argument whose parameter the result borrows, the parameters its emitted lifetime ties to the result, so `(local r (first-of v))` lends `v` while `r` is used. A parameter whose own reference stays elided is not lent: the result keeps only the loans that the argument already held.

A call whose result borrows from a `mut` parameter, and whose emitted signature gives the parameter's own reference the lifetime of the borrows it holds, lends the argument until a `set!` replaces the whole value.

With `(defn set-pair! (tin next) (set! (:item tin) next) (pair (:item tin) next))` on a `(tin (option (ref str)))`, a read of `tin` after `(prn (set-pair! tin next))` is `L0518`, even though nothing uses the result any more.

A `clone` of the field in the result lends nothing.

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
