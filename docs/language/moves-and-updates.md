# Moves and updates

## Fields

Reading a Copy field of 16 bytes or less copies it.

Reading any other field borrows it: `(:name person)` has type `(ref string)`.

The base of a collection update that reads a field of an owned local, at any depth, moves that field instead.

A struct update base moves the base's fields that the update does not list and that are not Copy, as Rust does, and `(assoc (:start line) :x 3)` emits `Point { x: 3, ..line.start }`.

A later use of the local, or of a moved field or a field inside it, is a use-after-move error.

A struct update reads only the base's fields that it does not list, so `assoc-in` may update a field whose inside it moved, and the base's moved fields stay moved.

A read of a field that did not move stays allowed, as in Rust.

A field declared with a function type holds a `fn` pointer, which Rust copies, so reading it copies it, even through a reference, and `((:key chosen) someone)` emits `(chosen.key)(someone)`.

A function type elsewhere is not Copy, because its value may be a closure that owns its captures.

## No hidden copies

Copying heap data is always written `(clone x)`, which needs the `clone` trait. The one inferred allocation is the `Box` a recursive enum payload requires. A struct implements it when its fields do, as [Inferred traits](structs.md#inferred-traits) says. `(ref x)` and `(mut x)` force a borrow.

## Moves

The compiler reports a use after move and points at the move.

When the move passes the value to a function's parameter whose mode is inferred, a second label points at the use in the function's body that makes it own the parameter, or at the argument of the function's own tail call that gives the parameter a new value, so an edit to that body that breaks a caller is named at the caller ([RFC 0078](../../rfcs/0078-one-text-type.md), decision 14).

A closure bound by `let` or `local` infers no mode, so a move into one gets no second label.

A top-level `def` whose value is not a `fn`, a `rust` form, or a use of a `def` that holds no value holds one value for the whole program, so a use can only borrow it: a use that needs to own a non-Copy one, such as a field value, an owned argument or another `def`'s value, is an error, `L0503`, whose help suggests `(clone x)`.

Text that reaches any other place that owns it is `L0503` too, as [Text](text.md#text-that-a-slot-refuses) says.

Lent text that reaches a parameter that owns it is `L0503` too: the title names the value and the parameter, as in `` `(:name ana)` is a reference to `ana`'s text, but `keep` owns `text` ``.

The same label points at the cause in the function's body, or at the parameter when its type is written or the function is a closure bound by `let` or `local`, and the help makes owned text, as `(str (:name ana))`.

Neither error names or labels a function that a macro made under a name only the macro can use, such as the one behind `(->user (:name ana))`: the `L0503` title then ends with `but this use needs owned text`.

A borrow such as `(len x)` stays allowed, and a Copy value is copied.

A `match` whose arms bind no non-Copy part borrows the def, so `(match maybe-name ((some _) "named") (none "none"))` stays allowed.

The error names the moved value as the source writes it: a local by its name, and a moved field by its read, as `(:badge g)`.

It suggests `(clone x)` only when the clone keeps the meaning: the value must not change in place after the move, must not be a `mut` borrow, and must not be passed to a recursive call of the enclosing function.

Otherwise the help names the real fix.

A moved value of a type with a `yielded` mark, `iterator` included, gets no clone suggestion, because a cloned pipeline repeats its work: the help says to collect it, as in `(collect names)`, or to write a function that rebuilds it, and a borrowed value of such a type that a call needs to own gets the same note and help, with `this value` in place of its name.

A top-level `def` of such a type that a use needs to own gets the same note, and its help says to collect it where it is defined, as in `(def steps (collect ...))`, because `(collect steps)` would move the `def` again.

A struct update whose base is a name or a field read evaluates its field values before its base, as Rust does, so a field value that reads the base sees it unmoved, as `(assoc-in g (:badge :size) (+ 1 (:size (:badge g))))` does.

Any other base binds with `let` and runs before the field values.

A move in either branch of an `if` counts.

A `loop`, or any other `fn` called where it is written, reads its first values once, before its body, so a value that the body moves can still be read there.

The body sees the moves of a closure that is itself a first value, and a move of a value that the body moves too.

It sees no other move that a first value makes, because the check also counts moves that Rust does not make, such as a `match` on a `mut` borrow or a move on a path that never returns, and an error there would refuse a program that runs. rustc judges such a use.

A `set!` on every path of the first values or of the body gives the value back: it ends each move from before the call and each move that the other of the two makes.

A `set!` on every path of a later first value also ends the move of a closure that is an earlier first value, so the body can read the new value.

A first value that reads the value before its `set!` does not end a move that the body makes. When it sets the value first, rustc judges the later use of a value that the body moves.

A body that `recur` repeats runs again after each `recur`, as a Rust `loop` does, so a local bound outside the body that the body moves on a path that reaches `recur` is moved when the next pass uses it.

A move on a path that returns, and a move of a local the body binds, end with the pass.

## Assignment

[Bindings](../reference/bindings.md#change-a-binding-with-set) states what `set!` changes.

A value that applies `+`, `-`, `*`, `/` or `%` to the place itself emits a compound assignment, so `(set! total (+ total 2))` emits `total += 2`, and for `+` and `*` on a number the place may stand on either side, so `(set! total (+ 3 total))` emits `total += 3`.

The place must be built from locals, literals, field reads and `at` with such indices, so a place that calls anything else, as `(at v (read-index))`, keeps the plain form and is evaluated twice, as written.

A compound assignment evaluates its right side first, so when that side can change the place, through a `mut` argument, a written `mut` or a call of a local closure, the operands are read in knave's order into locals first: `(set! total (+ total (bump! total)))` emits `total = { let current = total; let value = bump(&mut total); current + value }`.

Inside the place, `(at items index)` names an element, so `(set! (at (at grid y) x) alive)` emits `grid[crate::rt::index(y)][crate::rt::index(x)] = alive`.

A value-position `(at items index)` returns a borrow of the element, so a non-Copy row reads without `get` and `unwrap`.

A Copy element meeting a value parameter is copied out, so `(at (at grid 1) 0)` emits `grid[1][0]` there and `&grid[1][0]` where it stays borrowed.

An `at` place reads through a `mut` reference, so `(set! (at cars 0) car)` on a `(mut (vec car))` parameter emits `cars[0] = car`, and a `(mut (slice car))` parameter assigns the same way.

An unannotated `defn` parameter used as the base of an `at` place with one index takes the collection its callers pass, so `(defn rename! (models key model) (set! (at models key) model))` called with a `(mut (hash-map str str))` emits `*models.get_mut(key).unwrap() = model`.

A body that uses the parameter as a vector elsewhere, or a place with more than one index, infers a mutable vector borrow.

Callers that all pass vectors or slices make the base a vector, whatever their element types.

A borrowed element passed where the same open element type is expected, as in `(set! (at years 1) (at years 0))` or `(push! v (at v 0))`, is copied out and requires `copy`: a function whose callers pass strings reports `L0404` at the call, with a label at each read that copies and a help that suggests `(clone ...)`.

A function whose callers pass both a vector and a map, or two map types, is an error, `L0457`, whose help asks for a `type` signature.

A vector element assigns through the vector's slice, so such a parameter emits `&mut [T]` unless another use needs the vector, as [The four places](adjustment.md#the-four-places) says.

A field vector is a place too, so `(set! (at (:items order) 0) 9)` emits `order.items[0] = 9`.

A map element assigns through `get_mut`, so `(set! (at m k) v)` borrows `k`, emits `*m.get_mut(&k).unwrap() = v` and panics on a missing key.

A field of a vector element is a place for `set!`, so `(set! (:make (at (:bays g) 0)) "Nissan")` emits `g.bays[0].make = "Nissan"`.

A target that is not a place is the same error as a `mut` argument.

`set!` is a prelude macro over `set-at!`: an `at` target, and a field read above an `at` form, give a path of keys and field keywords, and any other target gives none.

## Value updates

A keyword key updates a field, and every other key updates a collection.

`(update value :field function)` replaces a field with the function's result, so `(update item :count neg)` emits `Item { count: -item.count, ..item }`.

It takes no default, `L0353`.

A base that reads fields from a name updates in place, as `assoc` does, and a base rooted in a call runs once.

The function receives the field as `(:field value)` reads it, so a field that is not `copy` arrives as a borrow, and a function that owns its argument is `L0503`, because `update` reads the field as `(:name item)` does, which borrows a field that is not `copy`.

Rust itself could move it, which [RFC 0059](../../rfcs/0059-consistent-syntax.md) open detail 6 leaves open.

`(assoc value :field value...)` returns a changed struct with Rust's struct update syntax, as `(assoc cell :alive true)` emits `Cell { alive: true, ..cell }`.

`(assoc coll key value...)` consumes the collection and returns it changed, as `(assoc grid 1 alive)` emits `{ let mut grid = grid; grid[1] = alive; grid }`, and each further key and value pair updates the result of the one before.

`(assoc-in value (step...) item)` walks a path of field keywords, indexes and map keys.

Field and index steps come in any order in a path and in a target of `set!`.

A map key is the last step, and a step after it is `L0479`, because the key may be missing from the map and then the step has no value to change.

A keyword step binds the changed field with `let` and updates the struct around it, so `(assoc-in line (:start :x) 3)` emits `{ let start = Point { x: 3, ..line.start }; Line { start, ..line } }`.

A run of index steps updates a collection, as `(assoc-in grid (1 0) 7)` emits `{ let mut grid = grid; grid[1][0] = 7; grid }`.

A base that is not a name binds with `let` first, so it runs once, and a field-read base updates in place, as `(assoc-in (:badge g) (:at :x) 4)` emits `{ let at = Point { x: 4, ..g.badge.at }; Badge { at, ..g.badge } }`.

A chain of field reads rooted in a form that is not a name binds that form with `let` and reads the fields from it, so `(assoc-in (:badge (build)) (:at :x) 4)` emits `{ let base = build(); let at = Point { x: 4, ..base.badge.at }; Badge { at, ..base.badge } }`.

From the first index step or map key on, every step updates one place, because Rust cannot move an element out of a vector to update it. `(assoc-in garage (:bays 0 :make) "Nissan")` emits `{ let bays = { let mut value = garage.bays; value[0].make = "Nissan"; value }; Garage { bays, ..garage } }`.

A field step after an index needs the struct that owns the field.

If the element is a number literal whose type is open, the step is `L0410`.

If the element's type is open otherwise, the one struct with that field decides it, a field that no struct declares is `L0408`, and a field that several structs declare is `L0407`.

A step that enters a struct behind a shared borrow is `L0410`, because the path changes the struct in place: the vector or the field that holds the struct must own it or hold a `mut` of it.

A field step that starts the path of `assoc-at` on a borrowed base, `mut` included, is `L0410` too, because `assoc-at` moves its base and returns it.

An index into an element or a field that is no collection is `L0401` at that index, and so is a step into a collection behind a shared borrow.

A `has` bound does not let a step change the field of a generic element.

A collection update whose last key has no value is an error, and when its keys look like `(field value)` groups, the help shows the keyword form.

A struct passed as a collection gets the type error for a base that is not a collection, with help that points to keywords.

The base moves, so a later use is a use-after-move error whose help suggests `(clone base)`.

`assoc` and `assoc-in` are prelude macros.

The `assoc-at` collection rule picks the emitted Rust from the base's inferred type; it knows `(vec a)`, `(sorted-map k v)` and `(hash-map k v)`, and a map update emits `{ let mut m = m; m.insert(k, v); m }`.
