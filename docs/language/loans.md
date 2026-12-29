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

  A name that a `match` arm binds, and whose value a borrow leaves the arm with, is declared before the statement, as `docs/language/match-names.md` says.

  Only the first form of a block binds before the `let`, because a later form can read the block's earlier locals, so the value of a named call that reorders its arguments, such as `(cut :size 2 :text (as-str (:title (make-page "ab"))))`, binds before the `let` that holds the call, and a value after another local of the block is assigned in place.

  A template that binds its arguments and whose result holds a borrow keeps each such argument value the same way, in an `owner` declared before the statement that holds the call, whether or not that statement binds a name, so `(println (longer (as-str (announced "aa")) (as-str (announced "b"))))` declares `owner` and `owner_2` before the `println!`.

  A template inside a closure, a block or a `match` arm keeps its values in that body's statement.

  A borrow that Rust extends to the binding, such as `(let (text (ref (str name "-d"))) ...)`, a `ref` in a struct field or a case payload, or `(let (title (:title (make-page))) ...)`, stays in place.

  A template that runs an argument inside a closure or a loop builds the argument's temporaries there, where no `owner` can keep them, so when the template's result holds a borrow and the template's signature ties that argument's parameter to the result, an argument that lends a temporary is an error, `L0521`, from the ownership stage.

  A template that binds its arguments runs none of them inside its closures or loops, so `L0521` does not cover it.

  The signature decides whether the result borrows an argument, not the text, so a template that returns only literals gives the argument a lifetime of its own, as `(where ('a 'b) (fn ((ref 'b str)) (ref 'a str)))` does.

  An argument whose parameter the result does not borrow, as `{1}` in `{0}.iter().find(|s| s.len() == {1}.len())` with a result that borrows only `{0}`, may lend a temporary, and the temporary lives until the closure returns.

  No `owner` is lifted out of an argument that a template runs inside a closure or a loop.

  When such an argument holds a template that binds its own arguments and whose result borrows a lent temporary, the outer template declares that inner template's `owner` first in the closure or loop body that runs the argument, or in the `async` block that holds the argument inside such a body.

  So `(length-thrice (longer (as-str (announced "k")) "l"))`, with `"{{ let mut total = 0; for _ in 0..3 {{ total += {0}.len(); }} total }}"` as `length-thrice`, emits `for _ in 0..3 { let owner; total += ...; }`, and the value is built and dropped once per iteration.

  A temporary with such an `owner` lives until that run of the body ends, so a value with a destructor drops after the rest of the body has run.

  An argument with an `owner` that the outer template writes twice gets one for each use, and no `owner` takes a name that the outer template writes.

  An argument gets an `owner` only if a value that the inner template gives back reads that argument's placeholder: directly, through a method, an index or a field, or through a name that the text binds.

  A read that lends nothing counts too, so `&{1}[{0}.len()..]` gives both arguments an `owner`.

  Every other argument drops as soon as the inner template has its result, as the first does in `if {0}.len() > 0 {{ {1} }} else {{ "no" }}`.

  An argument of a `defn` gets no `owner` if the signature keeps it out of the result.

  Knave does not follow an inner text that holds a loop, a pattern with parts such as `Some(x)`, or a macro whose arguments it does not know, so its arguments get no `owner`, and rustc refuses a template there whose result borrows a lent temporary.

  A closure body without braces, a `while` condition without a `let`, or the condition of a guard becomes a block that declares the `owner`.

  If such a body starts with a block or a macro in braces, as `match i {{ 0 => 2, _ => 1 }} + {0}.len()` and `line! {{}} + {0}.len() as u32` do, and an operator, an index, a call or a cast follows, the body stands in parentheses in the new block, because Rust would otherwise end a statement after it.

  A `while` loop whose condition holds a `let` and runs such an argument, before or after the `let`, becomes `loop { let owner; if CONDITION { BODY } else { break } }` with the label of the `while`, so the body can use what the condition borrows, and the value drops at the end of the pass, before the next pass builds its own.

  An argument in a guard, in a `match` or in `matches!`, drops when that test of the guard ends, so when Rust tests the guard of `0 | 1 if {0}.len() > 0` once for each alternative, each value drops before the next test builds its own.

  A guard that holds a `let` cannot stand in a block, so an argument in it gets no `owner`, and rustc refuses a template there whose result borrows a lent temporary.

  A closure starts at a `|` that does not follow a whole operand, such as after `&mut`, `move`, `break`, `break 'found` or a statement, and its parameters end at the first `|` outside the brackets that they open, as in `|(Ok(x) | Err(x))|`.

  A block that ends a statement is no operand, as the block of `if a {{ }} |x| x + {0}.len()`, of a nested `fn`, or of a macro called in braces at the start of a statement. A block inside a longer expression ends an operand, so the `|` in `let y = match i {{ 0 => 1, _ => 2 }} | {0}.len();` joins two operands.

  The body of a closure goes on after a leading block, as in `|i| {{ i }} + {0}.len()`, and a loop body is the block after `loop`, `while` or `for`, with a `while` condition counted as part of its loop.

  Outside a closure or a loop, a guard counts as a loop body only if its pattern starts with a `|` and the next `|` stands outside brackets, as in `| 0 | 1 if {0}.len() > 0` but not in `| Some(0 | 1) if {0}.len() > 0`, and an `async` block never does.

  A `{` in the head of a loop opens the loop's body where Rust reads it so: after a whole operand, an open range such as `0..`, or a placeholder such as `{!name}`.

  Its help binds the value with `let` before the call, which builds the value once, before the template runs.
