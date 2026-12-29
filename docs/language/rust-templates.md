# Rust templates

## Bind a Rust expression

`rust` binds a name to a piece of Rust:

```lisp
(deftrait number (rust "crate::rt::Number") i8 i16 i32 i64 u8 u16 u32 u64 f32 f64)
(def add (rust "{0} + {1}" (where ((n number)) (fn (n n) n))))
(def not (rust "!{0}" (fn (bool) bool)))
```

A `rust` template names a type parameter of its `where` by name, as `{target}` in `"{&0}.parse::<{target}>()"`. The emitter fills it with the Rust type that the binder takes at that call. The name must be a binder of the template's `where`; a name with no matching binder is an error.

`{name target}` takes the name of that type as diagnostics print it, as a `&str` expression, so a template passes it to a runtime function that writes the type in a message.

`convert` is `"crate::rt::convert::<{to}, _>({0}, {name to})"`, so a conversion to `int` emits `crate::rt::convert::<i64, _>(size, "int")` and its panic names `int`.

Where the type is itself a type parameter of the enclosing function, its name is known only at run time: the placeholder emits a `match` on `std::any::type_name`, which names `int` and `float` as the user writes them and every other type as Rust does.

A larger type that holds a type parameter is named when the program is compiled, as Knave writes it, such as `(vec item)`, `(ref item)` or `(iterator item)`.

That text does not say what `item` was in that run.

A `rust` form may list clauses after its type.

A clause is `(target "template")`, and its target is a type or a trait's bare name.

A call uses the first clause in written order that matches the type the `where`'s first type parameter takes at that call: a type matches by equality, and a trait matches when that type implements it, through the trait's implementors and a struct's `derive`.

A generic parameter implements a trait that its `where` lists.

A type that the compiler leaves undecided takes the next clause.

So `(ord "std::cmp::max({0}, {1})")` covers every concrete `ord` type, a program's types and references included.

A program writes the narrower clause first: `(i64 ...)` before `(ord ...)`.

A clause that an earlier clause covers, or a repeated target, is `L0464`.

A clause whose target is a type that misses a bound of the `where`'s first type parameter is `L0472`, because a call requires each of those bounds of the type it gives the parameter: under `(where ((whole (holds part)) part) ...)`, an `(i64 ...)` clause with no `i64` row of `holds` reports it.

A `has` bound whose second type holds another parameter of the `where`, such as `(has :count (option b))`, accepts every struct that has the field, so a clause for such a struct reports nothing, whatever the field's type.

When no argument and no result mentions that parameter, it can stay open after the call.

The call then accepts each other bound and row requirement that it cannot decide without the parameter, so a clause reports nothing for those either.

A call reads the bounds in written order, and a call whose argument is the result of other generic calls can read them only once.

Such a call accepts a bound that waits for the parameter even when a later bound settles it, so the order of the bounds can decide whether the clause reports.

While a value in the definition has no known type, the compiler reads again each open bound that can lead to that type, so it can then report a bound that the call would otherwise accept.

A definition elsewhere in the program never decides what a call accepts, unless it settles a type that the call left open.

A bound with no row for the clause's type still reports.

A row whose requirements lead back to the same bound on the same type does not meet that bound, so a clause that only such a row supports reports it.

A clause reports nothing when the search of its rows reaches a fixed depth, as a requirement on a type that grows at each step does, or a fixed number of bounds.

A clause that names a trait never does, because a type can implement both traits.

A trait with a second type takes its plain bound, so `(partial-eq "...")` is `A: PartialEq<A>`, and a clause that writes the second type is `L0212`.

A `deftype` clause names a type, and a trait there is `L0449`.

Every call that no clause matches, such as a call from a function generic over a trait the clauses do not name, uses the template after the string, which must compile for every type the bound admits.

A `rust` with clauses binds at least one type parameter and lists first the one its clauses choose by, which an argument's type or the result type names so that each call fixes it, `L0246`, as `contains?` lists `whole` before `part`.

A clause changes only the Rust text: each placeholder passes its argument as the template passes it, with the same borrow, index, operator or call, and as a method receiver exactly when the template does, `L0247`.

A shared reference passes as a copy, so a `(ref T)` parameter may be a method receiver in a clause where the template passes it as an argument.

A clause may also write `{N}` where the template writes `&{&N}`, which borrows the argument again, when the argument is a `(ref T)` parameter or a parameter whose type in the clause, read from the clause's target and the traits of the `where`, is a shared reference.

`contains?` writes `{&0}.contains(&{&1})`, and its `str` and `string` clauses write `{&0}.contains({1})`, because the `contains` trait makes the part a `(ref str)` there, so `(contains? "pear" "ea")` emits `"pear".contains("ea")`.

A clause that names a trait cannot drop the borrow of a parameter that is not a `(ref T)`, because the part has no one type there.

A clause may differ from its template in two ways when it is a plain expression, because Rust writes a variable only through an assignment, a `&`, a macro or a method call's receiver:

- An argument whose type in the clause implements `copy` may be an operator's operand where the template's is not, or not be one where the template's is.
- The clause may call no function where the template calls one, as `{0} % 2 == 0` against `crate::rt::is_even({0})`.

A plain expression holds only names, paths, literals, path calls such as `u8::is_multiple_of({0}, 2)`, field reads, parentheses, brackets, commas and operators other than `=`, a compound assignment, `&` and `|`. It holds no `let`, block, `unsafe`, macro, closure, method call or `?`.

The type checker reads each such argument's type from its parameter with the type parameter the clauses choose by replaced by the clause's target, so a parameter written `i64`, a target such as `(option i64)` or `(pair i64 i64)`, a program type that derives `copy`, and a trait target whose `requires` brings `copy`, as `integer` does, all copy.

An argument whose type there does not implement `copy` is `L0247`.

Every other difference stays `L0247`, a method receiver included, so an unsigned clause writes the method as a path call, `u8::is_multiple_of({0}, 2)`.

A clause calls a function only when the template does, `L0247`, so every check before emission reads the template alone.

A clause writes through an argument only where the template does: an assignment to the argument, a field or an index of it, as `{0}.0 += 1`, a `&mut` or `&raw mut` borrow of such a place, and a `ref mut` binding of it are `L0247` in a clause whose template has none.

The compiler compares a clause with its template through the same reading of Rust, so a template or a clause outside it is `L0247` too.

There a `let` binds a name or `_`, and a `match` arm's pattern is a name, `_` or a literal, with `ref` or `mut` before a name and an optional `if` guard.

A loop, an `if let`, a typed `let` and a pattern that takes a value apart, such as `Some(x)`, are outside it.

A clause may call no function where the template calls one: a `def`'s `const` and a borrow that Rust promotes to `'static` read the clause that the call selects.

A template with target clauses is bound by a `def`, because only a `def`'s calls give the binder's type; an inline one is `L0603`.

```lisp
(def slurp
  (rust "crate::rt::Source::slurp({0})"
        (where ((s source)) (fn ((ref s)) (result string io-error)))
        (str "std::fs::read_to_string({0})")
        (string "std::fs::read_to_string({0})")
        (stdin "std::io::Write::flush(&mut std::io::stdout()).and_then(|()| std::io::read_to_string({0}))")))
```

Clauses belong to the `rust` kernel form because a macro sees forms and not types, so only the compiler can choose a template by the type that a binder takes at a call. A runtime trait chooses by type too, but its call and its implementations stay in every program that calls it.

## Lent rendering

One `(lent view "template")` clause, anywhere after the type, states how a new value is written where a call borrows it:

```lisp
(rust "vec![{0}, {1}]"
  (where (item) (fn (item item) (vec item)))
  (native vec)
  (lent (ref (slice item)) "&[{0}, {1}]"))
```

The `vec` macro writes this clause, so `(leaves (vec "Leaf" "Ariya"))` emits `leaves(&["Leaf", "Ariya"])` where `leaves` takes a slice.

Any program may write it, inline too. A second one is `L0210`. In `(lent "template")`, `lent` is a target type.

The view is a shared borrow of the type of the form's result, or the borrow that such a borrow shrinks to: `(ref (slice a))` for a `(vec a)` and `(ref str)` for an `(own str)`. Any other view is `L0483`.

The names of the `where` are in scope in both parts.

The template gives a value of the view's type, so it writes its own `&`, never `&mut`. The text after it passes each argument as the form's template does, as clauses do, or is `L0247`.

The emitter writes the rendering when all of these hold:

- The value is an argument of a call of a Knave function, a closure or a trait method.
- The emitter writes the type of the parameter. It leaves out every parameter type of a closure that takes a borrow of a boxed trait object, and it does not write the parameters of a `rust-trait` method.
- The argument is the `rust` form itself or a call of it. A local, an `owner` binding, an `if`, a `match` and a block keep their value.
- The argument is passed by a shared borrow, which the compiler adds or the source writes, as `(ref (vec 1 2))`.
- The parameter's declared type, after mode inference, is a shared borrow of the view's own type. The element may be a type parameter, and the whole referent may not.
- The rendering is a literal, or `&` before an array or a tuple that lists each argument once and in order. Its other parts are literals, nested arrays and tuples, and new values without a placeholder. `&` before a new value without a placeholder works too.

A placeholder anywhere else, as in `&{0}.trim()`, keeps the template: the text does not show whether a call returns a borrow of its argument, which the ownership checks would miss.

| Parameter | Emitted parameter | `(f (vec 1 2))` |
|---|---|---|
| `(ref (slice int))` | `&[i64]` | `f(&[1_i64, 2_i64])` |
| `(ref (vec int))`, or inferred and only read | `&[i64]` | `f(&[1_i64, 2_i64])` |
| `(ref (slice a))` | `&[A]` | `f(&[1_i64, 2_i64])` |
| `(ref c)`, where `c` is a vector at this call | `&C` | `f(&vec![1_i64, 2_i64])` |
| `(vec int)`, owned | `Vec<i64>` | `f(vec![1_i64, 2_i64])` |

An empty `(vec)` emits `&[]`.

An argument of a `rust` template keeps its value, because its Rust text may do anything with the borrow.

A self tail call that becomes a loop keeps its value, because it only assigns the parameter.

A target clause is chosen by a type and the `lent` clause by a place. Where the place takes the `lent` rendering, the emitter uses it whichever target clause the call chooses, so the rendering must compile for every type that the bounds admit.

The interpreter ignores the clause, and the ownership checks see an owned value.

## Template rules

| Template rule | Effect |
|---|---|
| Placeholders | `{0}`, `{1}` and so on take the call's arguments. |
| Inlining | A `def` of a `rust` form emits nothing. Each use inlines the template. |
| Parentheses | A non-atomic argument is parenthesized unless its placeholder is the whole template, sits between `(` or `,` and `,` or `)`, or Rust's precedence and associativity keep its grouping on the side it takes. A prefixed argument such as `*x` is parenthesized only before `.`, `[`, `(` or `?`. |
| Deref place | A `*` written immediately before a placeholder is dropped when the call borrows a `mut` place, because the `*` and the borrow cancel. |
| Evaluation order | A repeated or out-of-order placeholder binds its arguments to temporaries first. |
| Values | A function template used as a value becomes a closure whose parameters carry the types its signature declares. |
| Runtime | `prelude/runtime/` holds the parts of `mod rt`. |
| Closed output | A program stops by SIGPIPE when its stdout or stderr closes, as a Unix filter does, instead of panicking. Rust ignores SIGPIPE at start-up, and stable rustc has no flag to keep it, so a program that writes to stdout or stderr starts `main` with the runtime's `restore_default_sigpipe`, and so does a `main` that returns a `result`. A program that never prints does not call it. |
| Borrowed result | A template whose written result holds an elided reference, while its written parameters hold more than one reference, is `L0469`, as Rust's `E0106` is for a signature: the template names the lifetime its result borrows, as in `(where ('a) (fn ((ref 'a str) (ref str)) (ref 'a str)))`. A type parameter counts no reference, whatever fills it. |
| Loans | A template's result holds the loans of the arguments its written lifetimes tie to it, and of the arguments whose type parameters it shares. |
| Unsized | A type parameter used only behind references is declared `?Sized` exactly when a reached instantiation is unsized, so a caller that passes `str` can fill it. |

Placeholders: `{&0}` takes an argument that Rust borrows by itself, as a format macro, a comparison operator or a [method that takes `&self`](arguments.md#call-sites) does.

Placeholders: No `&` is written before it, and the call does not move it.

Placeholders: A written `ref` passed to it, where its type is not already a borrow, is the borrow Rust makes, so `(> (ref x) 3)` and `(> 3 (ref x))` emit `x > 3` and `3 > x`.

Placeholders: Such a `ref` of a field borrows the field itself, not the borrow that reading the field gives, so `(= (ref (:model leaf)) (ref model))` emits `leaf.model == model`.

Placeholders: A borrow of a value that is not Copy, passed at such a position where the other arguments pass the value itself, is dereferenced, because Rust's borrow of the operand moves nothing: `(= (ref model) r)` with `r : (ref string)` emits `model == *r`.

Placeholders: In an operator template, operands of the same type that the emitted Rust holds at different reference depths are dereferenced to the shallowest of them.

Placeholders: A field emits at the depth of its declared type as the owner instantiates it, so a `string` field is a place and a `(ref str)` field a reference, an indexed element emits as a place, and a parameter that the function only borrows is a reference, so `(= (:file p) target)` emits `p.file == *target` and `(= target (at v 0))` emits `*target == v[0]`.

Placeholders: A field that the checker dereferences loses the borrow that reading it gives before it gains a `*`, so a `(holder (ref str))` field compares as `h.item == "a"` and a `(holder int)` field as `h.item == 0`.

Placeholders: An operand whose extra depth is its own borrow, a written `ref` or the `&` that an indexed element at a `{N}` writes, drops that borrow instead of gaining a `*`, so `(same? (:file p) (at names 0))` with `{&0} == {1}` emits `p.file == names[0]`.

Placeholders: An element that is itself a reference writes no `&`, so it gains the `*`: over `refs : (vec (ref string))`, `(same? (:file p) (at refs 0))` emits `p.file == *refs[0]`.

Placeholders: A `ref` of a parameter that the function only borrows writes no `&`, so it gains the `*`: `(same? (:file p) (ref t))` emits `p.file == *t`.

Placeholders: A `str` beside the `string` it views may sit one reference deeper than it and no more, so `(= (:file p) view)` with `view : (ref (ref str))` emits `p.file == *view`.

Placeholders: Other operands of different types compare through Rust's own impls, so `(= name "quit")` with `name : string` emits `name == "quit"`.

Placeholders: A function that consumes its iterator, such as `count` or `reduce`, uses `{0}` and leaves the binding as it is.

Placeholders: `{owned 0}` takes an iterator that a Rust method advances through `&mut self`, as `find`, `any?` and `every?` do.

Placeholders: The call moves it, as `{0}` does, so a later use is a use after move.

Placeholders: An argument that emits as a plain name, such as a local, a parameter or a capture, gets `.into_iter()` after it, so `(find values matches?)` emits `values.into_iter().find(...)` without making `values` `mut`.

Placeholders: Any other argument, such as `(iter years)`, emits as `{0}` does: `years.iter().find(...)`.

Placeholders: A template that is only `{owned N}` emits the argument as it is.

Placeholders: `{index 0}` takes an `int` where Rust needs an index or a size. A non-negative integer literal emits bare, so `&{0}[{index 1}]` with the index `0` emits `items[0]`.

Placeholders: At `{index 0}`, a negative integer literal is `L0466` as the argument, as the last form of a branch of an `if` or a `match` or of a block there, or bound to the name a block returns when the block holds nothing but `let` bindings of literals and names, as in `(the int -1)` or `(let (x -1 y 0) x)`.

Placeholders: At `{index 0}`, any other argument emits as `crate::rt::index(i)`, which panics on a negative value.

Placeholders: `{index? 0}` marks a position where the index `usize::MAX` gives `none`: a non-negative integer literal emits bare, and any other argument emits as `usize::try_from(i).unwrap_or(usize::MAX)`, so a negative value gives `none`.

Placeholders: Each parameter that either placeholder takes is `int`, a template that writes `{index? 0}` returns an option, and a template that breaks either rule is `L0218`.

Placeholders: Neither placeholder takes `&` or `owned`, and only the template after `rust` may write one: a clause template or a type template that writes one is `L0218`.

Placeholders: A template used as a value converts its closure's parameter, which is never a literal, at run time.

Placeholders: `{target}` is the Rust type that the `where` binder `target` takes at the call.

Placeholders: `{!name}` is a name that the template's text binds: every occurrence takes the same fresh Rust name, chosen not to hide a name at the call.

Placeholders: `{{` and `}}` are literal braces.

Placeholders: `{name target}` takes the shown name of a type parameter's type, as a `&str`, and takes no `&` or `owned`.

Values: Where the expected function takes borrows of those types, the closure takes the borrows and passes each argument through the usual adjustments, as a named function's wrapper does.

Values: So `(map sizes convert)` over a `(vec usize)` emits `|&argument: &usize| crate::rt::convert::<i64, _>(argument, "int")`, and `(rust "{0} * {0}" (fn (int) int))` over a `(vec int)` emits `|&argument: &i64| argument * argument`.

Values: A bare path is used as the path.

Runtime: A program carries only the parts its code names, plus the signal part when its code writes to stdout or stderr, a check that reads the emitted text, so a string literal that holds `println!(` or `eprintln!(` also brings the signal part in.

Runtime: Every program with a `main` carries `PanicReport`, the type that reports panics.

Runtime: A library never installs it, so a library that calls `run-tests` carries its own `panic_message`.

Runtime: Its `Number` trait carries only the literal conversions it calls.

Loans: A returned iterator of the prelude also holds what the prelude's iterator rules say it captures.

Loans: A returned iterator of a user's template holds a borrowed argument only when exactly one argument, and not a bare type parameter, could be its source, so `{0}.drain(..)` over a `(mut (vec a))` holds the vector.

Loans: Otherwise only the template's Rust text says what the iterator captures, so the check holds nothing and rustc decides.

Loans: `map-at update` holds its map and key but not its default, which only the update function receives.
