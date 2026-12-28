# Arguments

## Call sites

An argument is borrowed automatically when the parameter is a reference.

A method-style template such as `"{&0}.clone()"` borrows its receiver the way Rust's method calls do.

A receiver or a `{&0}` argument is written without `&`, even when it reads a field, because Rust borrows it.

A receiver is the first argument when the template names it once, ahead of a method call or a field and with nothing before it but an optional `*` or an opening call such as `Some(`, as in `"*{0}.len()"` and `"Some({0}.clone())"`.

A template marks a receiver that its method borrows with `{&0}`, as in `"{&0}.as_str()"`, and the marked argument is a receiver under the same rule.

An indexed element is written as a place where the method borrows its receiver, so `(as-str (at (:tags p) 0))` emits `p.tags[0].as_str()`.

A trait method needs no marker, because its `(ref self)` or `(mut self)` receiver states the borrow.

A trait method on a value of the program's own struct or enum is a method call, so `(size c)` emits `c.size()` and `(size (at crates 0))` emits `crates[0].size()`.

If a trait that Rust's prelude brings into every file has a method of that name, such as `into`, `max` or `clone`, the call names its trait instead, because Rust could pick its own method: `(into c)` emits `Doubled::into(&c)` (decision rm-9e70).

The call also names its trait when another trait in scope in the emitted Rust module has a method with a receiver and the same Rust name, because Rust could pick that trait's method: `(grade c)` emits `Shaped::grade(&c)` when a trait `graded` with a method `grade` is in scope too.

A trait is in scope in a module that defines it, and in a module that calls one of its methods that have a receiver, because the emitter writes its `use` there.

The method's name alone decides both cases, so the call names its trait even when the type does not implement the other trait.

On a value whose type comes from Rust, such as a number, text or a vector, the call names its trait, because Rust may define a method of that name: `(round x)` emits `Shaped::round(&x)` (decision rm-01b1).

On a value whose type is a type parameter, the call names its trait too, because Rust may give the parameter a method of the same name, through a bound such as `ord` or through `Into`, which every type has: `(size x)` emits `Measured::size(x)` for `x : (ref a)`.

These rules hold for a local, parameter, field or indexed element: a `self` method takes the value, as in `Shaped::abs(x)`, a `(ref self)` one takes `&x`, and a `(mut self)` one takes `&mut x`.

A call on a `(box shaped)` whose boxed value has the method passes that value, as in `Shaped::label(&*b)`.

A call that names its trait passes one borrow of the value that implements the trait, so on an indexed element it dereferences every `ref` and `mut` layer, in any order and depth, and then the `box` of a boxed trait: `(size (at xs 0))` emits `Shaped::size(&**xs[0])` for a `(ref (mut string))` element and for a `(mut (box shaped))` one.

Elsewhere, a `(ref self)` call on a value behind two or more layers lets Rust remove them: `(round x)` with `x : (ref (ref float))` emits `<f64 as Shaped>::round(x)`, and a `(box shaped)` behind two layers emits `Shaped::round(Box::as_ref(b))`.

The type beneath those layers decides whether the call names its trait, so a `(ref (mut crate))` element still emits `crates[0].size()`.

If a type parameter of the function has the Rust name of the trait, such as `item` beside a trait `item`, the call writes `self::` before the trait, because the parameter hides the trait there: `(size (at names 0))` emits `self::Item::size(&names[0])`.

A trait call evaluates its arguments first when one of them reads a place that an earlier argument lends as `mut`, as [every call](#call-order) does: `(fill! n (mut xs) (len xs))` emits `{ let call_argument_2 = ..; n.fill(&mut xs, call_argument_2) }`.

A receiver that the method takes by value, and a borrowed one that is not a local or a field, gets its own `let` before them, so the receiver still runs first: `let call_argument_0 = &crates[0];`.

A `(mut self)` receiver counts as one when the call names its trait, because Rust starts a written `&mut` before the arguments: `(extend! c (size c))` emits `{ let call_argument_1 = c.size(); Grown::extend(&mut c, call_argument_1) }`.

A method call starts that borrow after its arguments, so `(grow! c (size c))` stays `c.grow(c.size())`, and only one that changes the receiver, as in `(grow! c (grow! c 1))`, runs first.

A temporary that those arguments lend gets its own `let` in the block.

A `match`, which keeps temporaries until the statement ends, binds the arguments in three cases:

- The method's result may borrow from a computed argument.
- A computed argument is an iterator or a function.
- An argument holds, at any depth, a value with a destructor, one of a Rust type whose drop is unknown, or a template that uses a value it computes as a place, as in `make({0}).id`: `(weigh! c (id-of (ref (make "a"))) (size c))` emits `match (id_of(&make("a")), Shaped::size(&c)) { .. }`.

That `match` gives a value around a function its parameter's type with `std::convert::identity`.

A place passed as `mut`, such as `(mut xs)`, stays in the call.

A template that writes `{0}` before a method may take its receiver by value, so its indexed element keeps the borrow: `"{0}.into_iter().count()"` on `(at rows 0)` emits `(&rows[0]).into_iter().count()`.

No check compares a marker with the method, so `"{&0}.into_iter().count()"` on `(at rows 0)` fails in rustc.

When the receiver's type in the template's signature is `(ref a)` with `a` a type variable, a written `(ref r)` receiver whose `r` is already a shared reference therefore passes `r`, and `a` is `r`'s referent when the referent has every trait the signature gives `a`, as Rust's method call picks it, even when an expected result type has already fixed `a`.

A trait counts when its implementation's own requirements hold, or when a type parameter's declared trait implies it, and an open number literal counts as its default type.

A trait's argument is tested with the referent in place of `a`, so `(a (partial-eq a))` decides as `(a partial-eq)` does, and `(partial-eq (vec a))` asks whether the referent equals a vector of itself.

An argument that holds another variable inference has not yet decided, such as `(partial-eq b)` before anything fixes `b`, keeps the reference.

An argument that is wholly an open associated type does not, because the referent's implementation fixes it: with `container` declaring `(type item)`, the bound `(container b)` makes `a` the referent when the referent implements `container`, while `(container (vec b))` keeps the reference.

Otherwise the receiver's type stays the reference: with `r : (ref string)`, `(clone (ref r))` is a `string`, and with `r : (ref str)`, or `r : (ref (vec a))` where `a` lacks `clone`, it stays a reference.

A receiver with a written type, such as `(ref string)` or `(ref (vec a))`, meets a written `ref` as written.

A part of the referent's type that inference has not yet decided keeps the reference only when an implementation requirement touches it: `(vec x)` with `x` open stays a reference, while `(ref x)`, which is `clone` for every `x`, becomes the receiver.

A first argument named twice, as in `"({0}.clone(), {0}.clone()).0"`, is no receiver, so it keeps its `&` and its reference.

A receiver whose type variable is also part of another parameter, as in `"{0}.cmp({&1})"`, keeps the reference too.

A `{&0}` argument stays usable after the call: `(if (> a b) a b)` moves neither `a` nor `b` until it returns one of them.

A receiver that names a static is written without `*`, because a method call dereferences it.

[Enums](enums.md#define-and-construct-an-enum) says when a borrowed array that a template casts with `as &[_]` loses that cast and its `&`.

## Dereferences

A borrowed Copy argument of 16 bytes or less is dereferenced when the parameter's type is a type variable whose traits the reference lacks.

`(> x 2)` with `x : (ref int)` emits `*x > 2`.

A `fn` passed as an argument takes its parameter types from the parameter's function type.

A `fn` written as a field value of a `->` constructor call takes them from the field's function type, so `(->sorter :key :name :label "by name")` reads `name` through the field's `(ref user)` parameter.

An argument with more reference layers than its reference parameter passes with the extra layers removed, as Rust's deref coercion does, even when the parameter's referent is still unknown.

Rust's coercion stops at a type parameter, so where the parameter is a reference to a type parameter of a called `defn`, the compiler writes the dereference: with `(type apply-to (where (a) (fn ((ref a) (fn ((ref a)) bool)) bool)))`, `(apply-to view (fn (text) (= text "a")))` on a `(ref (ref str))` emits `apply_to(*view, |text: &str| text == "a")`.

A trait method without a receiver follows the same rule at a reference to `self` or to an associated type, because Rust picks the implementor from the argument as written: with `(matches (fn (int (ref self)) bool))`, `(matches 1 outer)` on a `(ref (ref sized-thing))` emits `Matcher::matches(1, *outer)`.

A receiver fixes the implementor, so a method with a receiver leaves its arguments to the coercion, and a method call dereferences the receiver itself: `(area outer)` emits `outer.area()`.

Unless a type argument holds a reference or a parameter takes a function, a local bound to a trait method or a `defn` that takes a reference to a type parameter is annotated with its function type, because Rust otherwise fixes the type parameter from each call's arguments as written.

`(local f matches)` emits `let f: fn(i64, &SizedThing) -> bool = Matcher::matches;`, and `(f 1 outer)` then emits `f(1, outer)`.

Elsewhere the extra layers are left to the coercion, so `(total outer)` on a `(ref int)` parameter emits `total(outer)`.

A `rust` template takes the argument as written.

A type parameter never takes a `str` or a slice where the signature holds it outside a reference, because Rust stores only sized values: with `(type empty-like (where (a) (fn ((ref a)) (vec a))))`, `(empty-like view)` on a `(ref (ref str))` takes `(ref str)` for `a` and emits `empty_like(view)`.

A function whose body passes its type parameter on to such a signature holds it too: with `(type fallback-count (where (a) (fn ((ref a) (option a)) i64)))` and `(defn count-sample (sample) (fallback-count sample none))`, `(count-sample view)` takes `(ref str)` for `a` as well.

An argument that is a `(ref str)` or a borrowed slice, passed where such a type parameter sits behind one reference, takes one more borrow, so `(count-sample "abc")` emits `count_sample(&"abc")`.

A `defn` without a written type holds its parameter the same way, and its callers borrow a view that its body holds: with `(defn count-any (sample) (fallback-count sample none))`, `(count-any "x")` emits `count_any(&"x")`.

Elsewhere a borrowed `str` or slice passes as is, and the type parameter is declared `?Sized`: with `(type touch (where (a) (fn ((ref a)) usize)))`, `(defn touch-only (sample) (touch sample))` emits `touch(sample)` and `fn touch<A: ?Sized>`.

If an argument's referent type is still unknown at a call, the compiler decides its borrow after it infers the definition.

An argument whose type is still unknown at a parameter that is a reference to a reference takes the parameter's type and passes as written, so `(fn (x) (takes x))` with `takes` on a `(ref (ref int))` emits `|x: &&i64| takes(x)`.

A borrowed non-Copy argument passes as is when the parameter's type is a type variable whose traits the reference lacks and each have an impl for the referent's type, even when that impl's own bounds fail, so the error names the bound the referent's type misses: `(size-of (as-str word))` emits `size_of(word.as_str())`.

## Shared parameters

When one type variable is the whole type of several parameters, as in `(= a b)`, the compiler decides their borrows together after it infers every argument, so their order changes nothing.

Two type variables linked by a two-type bound form one group.

The compiler first tries the arguments as written: if the bound holds with each variable bound to its argument's type, every argument passes with no borrow.

Otherwise it applies the shared rule.

A value whose type is still an open literal type, such as `2020` or a local bound to it, beside a written `ref` of a value, takes one borrow wherever it stands, unless a Rust template borrows the literal's position or the written `ref`'s position: with `(type later? (where ((a partial-ord)) (fn (a a) bool)))`, both `(later? (ref year) 2020)` and `(later? 2020 (ref year))` pass `&2020`.

A Copy value of 16 bytes or less is copied out of every borrow.

Arguments with the same number of references pass as they are.

Otherwise, each argument gets one reference, or none where Rust borrows the argument by itself: `(= (:name p) name)` emits `p.name == name`.

`partial-eq`, `partial-ord` and `display` hold for a reference to any type that has them, as in Rust: `(< (:name ana) (:name bo))` emits `ana.name < bo.name`.

## Function values

A named function passed where a function type is expected is wrapped in a closure when its parameters need an adjustment.

The compiler decides the adjustments after ownership inference, so a parameter whose inferred mode adds a borrow also wraps the function value.

An expected parameter that is a reference and a function parameter that is not is the same rule before modes.

The closure passes each argument through the usual adjustments, and a Copy value copies out through every borrow in the closure's parameter pattern, so the call takes the bare name: with `(defn recent? (y) (> y 2020))`, `(filter (iter years) recent?)` emits `years.iter().filter(|&&argument: &&i64| is_recent(argument))`.

A function parameter that the closure copies into takes the type the argument holds behind its borrows, before a literal in the body defaults it, as a closure's parameter takes its expected type: with `(defn small? (b) (< b 10))`, `(take-while (iter bytes) small?)` over a `(vec u8)` gives `small?` the type `(fn (u8) bool)` and emits `b < 10`.

A function also called directly with a literal follows [the rule for two uses of a literal](literals.md#how-a-literal-takes-its-type), so `(small? 5)` beside that use is an error, `L0401`, at the use that disagrees, whose note names the value use.

Whenever a value use takes part in the disagreement, the help suggests the function's inferred signature with each type parameter declared, the bounds its body needs, and, for a literal's parameter, the trait whose implementors are the literal's types, `(type small? (where ((a partial-ord number)) (fn (a) bool)))`, so that each use takes its own type.

A text parameter that ownership views as `&str` where the expected function takes `(ref string)` wraps the function value too, so the call site coerces: `(holds? plum? (ref fruit))` emits `is_holds(|argument: &String| is_plum(argument), &fruit)`.

A parameter that ownership narrows to a view takes its `vec` or `string` item through Rust's deref coercion, so with `(defn width (row) (count (iter row)))`, `(map (iter grid) width)` over a `(vec (vec int))` emits `fn width(row: &[i64])` and `|argument: &Vec<i64>| width(argument)`.

A generic view such as `(slice a)` takes the vector's element type for `a`.

Both function types first take the types the call gives their type parameters, so an unannotated `(defn apply-one (f a) (f a))` called as `(apply-one increment 41)` expects `(fn (int) int)`.

If no adjustment makes a parameter match, the compiler reports a mismatched function type and names the parameter.

A function whose parameter of a Copy type is inferred `mut` cannot meet an expected by-value parameter, because the wrapper would change only its own copy: `(take-value bump! total)` is `L0515`, whose help writes the by-value signature, `(type bump! (fn (int) unit))`, or the `(let (x x) ...)` that changes a copy on purpose.

A function bound by `local` meets the same error, and its help calls the function by name.

A value that is not Copy keeps the wrapper, because the caller gave the value up.

## Reborrows

A `mut` reference passed to a `mut` parameter is reborrowed and stays usable. Passed to a `ref` parameter, it is reborrowed as a shared reference, as Rust coerces `&mut T` to `&T`. Passed to any other parameter, it moves.

## Mut borrows

A `mut` argument must be a place: a local or a field.

A field is borrowed in place, even when it is not Copy.

A copy, such as a call's result, is an error, because changing the copy changes nothing.

At a written `mut` parameter the error is `L0419`, from the type stage.

At a parameter whose `mut` mode is inferred it is `L0514`, from the ownership stage, with a label on the callee's `set!` when one caused the mode and a help that binds the argument, as written: `(bump! (+ a 1))` suggests `(let (value (+ a 1)) ...)`.

A top-level `def` holds one value, so passing it is `L0514` too, and the help suggests `(let (value limit) ...)`, or `(let (value (clone names)) ...)` for a value that is not Copy.

A self tail call is a `recur`, so it needs no place.

One place given to two arguments that a call changes, or to a changed argument and a field inside it, is an error, `L0516`, with a label on each argument, for every type: `(swap! count count)` would hand Rust two `mut` borrows of `count`.

Two fields of one value stay allowed.

## Call order

A call that mutably borrows a variable evaluates its other arguments first.

A borrow has no side effect, so the observable order stays the same.

A computed `mut` argument runs before the call too when a later argument does: `(f! (mut ys) (grown! (mut xs) 1) (size ys))` runs `grown!` before `size`.

So does one that uses a place that an earlier argument lends as `mut`, as in `(f! (mut ys) (grown! (mut xs) (len ys)))`.

It stays in the call when a later argument that runs before the call uses a place that its result borrows.

It also stays there when an argument holds what the last [`match` case](#call-sites) names, so that its drop keeps its place: `(f! (mut ys) (grown! (mut xs) (id-of (ref (make "a")))) (size ys))` runs `size` before `grown!`.

In a function or closure call, an argument that is not `mut` gets a `let` in three cases, together with each such argument before it:

- A later argument that is not `mut`, or the argument itself, uses the place that a `mut` argument lends, as in `(fill! (mut xs) (fn (x) (+ x 1)) (len xs))`.
- A later argument changes a `mut` parameter that the call passes on, as in `(view-count! s (fn (x) (+ x 1)) (grown! xs (bump! s)))`.
- A later argument, or the argument itself, uses the closure that is called, and the closure changes what it captures, as in `(add! 1 (fn (x) (+ x 1)) (add! 2 inc 3))`.

Otherwise, an argument that names or writes a function stays in the call, because a `let` would lose its type: `(view! (mut ys) trim (grown! (mut xs) (len ys)))` emits `let call_argument_2 = ..;` before `view(&mut ys, |argument_0: &str| argument_0.trim(), call_argument_2)`.

A trait method call always keeps such an argument.

A `do` or a sure `match` that ends in such a function first runs its other forms, in a block that drops their locals: `(see! xs (do (println (len xs)) trim) (len xs))` starts with `{ println!(..); }`.

If a trait method call's function uses one of those locals, all live until the call returns.

In a `match`, only the used ones do, unless one borrows from those forms.

An argument that builds a value around a function gets a `let` with the type of its parameter: `(fill! (mut xs) (some (fn (x) (+ x 1))) (len xs))` emits `let call_argument_1: Option<fn(i64) -> i64> = Some(|x: i64| x + 1);`.

That type holds the borrow inferred for the parameter: `let call_argument_1: &Option<fn(i64) -> i64> = &Some(inc);` for a `fill!` with no written type, and `&Vec<fn(i64) -> i64>` for a parameter `&[fn(i64) -> i64]`, which Rust coerces at the call.

In a function or closure call, that `let` has no type when Rust finds it alone, as in `(fill-each! (mut xs) (vec inc (fn (x) (* x 2))) (len xs))`.

Two fields are two places, so `(f! (mut (:a s)) (grown! (mut (:b s)) 1))` emits `f(&mut s.a, grown(&mut s.b, 1))`, with no `let`.

A call that passes a `mut` parameter on to a `mut` parameter evaluates first each later argument that passes the same parameter to a `mut` parameter, so `(f! s (bump! s))` emits `let call_argument_1 = bump(s);` before `f(s, call_argument_1)`.

A later argument that only reads the parameter stays in place, so `(f! s (len s))` emits `f(s, crate::rt::length(s.len()))`.
