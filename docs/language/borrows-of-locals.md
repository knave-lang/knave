# Borrows of locals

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

A field of a type parameter that a struct fills with a reference gives back that reference too.

So with `(defstruct (sides left right) :left left :right right)`, a function that returns `(:left entry)` for a local `entry` bound to `(->sides :left (ref name) :right (ref years))` returns the borrow of `name`.

In a function with no `type` signature, that holds where the result is the read itself, a `let` name of it, or the same read in every branch of an `if` or a `match`.

It holds too where the read is of a pair or a struct that the function builds around it, so `(first (pair (:left entry) 1))` returns the borrow of `name`.

It holds at any depth, where each read takes a part of a pair or a struct that the function builds in place or binds to a `let` name. So `(first (:left (->sides :left (pair (ref name) 1) :right 1)))` returns the borrow of `name`.

A `(ref name)` whose `name` holds a shared borrow follows the same rule: with `(name (ref string))`, `(first (pair (ref name) (ref years)))` returns the borrow that `name` holds.

Anywhere else in such a function, returning a borrow of a name that holds a borrow is the error at the `ref`, as in `(pair (ref name) 1)`, in a pair that a `match` takes apart, or in a part of a struct that an `if`, a `loop` or an `assoc` gives. A field read that reaches the result of a `match` over the pair is the error at the read.

rustc still reports one such borrow, in a pair that a local closure returns, as in `(first (g 1))` with `g` bound to `(fn (i) (pair (ref name) 1))` (rm-bc5c).

A `type` signature decides how many references the result has. When it leaves out the reference that the read or the `ref` adds, the function runs: `(first (pair (:left entry) 1))` runs with the result `(ref 'a string)`, and is the error with the result `(ref 'a (ref 'a string))`.

A program function's result borrows each argument whose parameter its result borrows, so with `(defn title-of (b) (:title b))`, returning `(title-of u)` for a local `u` is the error.

A temporary that a call borrows is the error too: with `(defn lines-of (o) (:lines o))`, a function that returns `(lines-of (->order :id 7 :lines (vec 3 4)))` is the error at the `->order`.

The check follows such a borrow through the forms above, a `let`, and a call of a closure, a trait method or a function with type parameters. It covers each function, method and closure that `main` reaches or that a file with no `main` holds.

The check does not cover on its own a closure that the compiler emits as a Rust loop, or a callback whose body the compiler writes into a template in place of a call, as `{1}({0})` calls one.

A call of a closure or a trait method creates a temporary, so `(tidy (as-str (label-of tag)))` is the error when the method `label-of` returns owned text.

A callback's result is part of the call's result when the callee's type gives both the same type parameter, or when the callback returns a type with no type parameter that the callee's type ties to the result. The result type of `map-some` names the type that its callback returns, so `(map-some value (fn (n) (tidy (as-str (str n)))))` is the error at the `str`.

A function that returns a part of an item that the callback of a `map` builds borrows, of the names that the callback reads, only those that the part borrows.

So a function that returns `(first (unwrap (last (collect (map (iter items) (fn (i) (pair name other)))))))` borrows `name` and not `other`, and its caller can drop `other` before the result.

The function also borrows `items` when `items` is a parameter, even though the part holds none of them. That is true only of the collection that a call in the function's own body walks.

The compiler ties nothing that a call inside the callback walks or returns, when that call takes a callback or calls a local closure.

So take a function that returns `name` in one branch, and in the other a part that the callback `(fn (i) (pair (reduce words name (fn (start word) start)) i))` builds. It borrows `name` and not `words`, and its caller can drop `words` before the result.

When the returned part borrows a parameter only through such a call, and nothing else in the function returns that parameter, rustc reports a missing lifetime. The function above is that error without its first branch. It is also that error with `word` in place of `start`, because the part is then an item of `words`.

rustc reports the same for a part that the callback reads with `get` or `iter` out of a vector or a map of pairs, and for a name that takes the part from a `recur`.

A callback can be the name of a function of the program, of the prelude or of a trait, or a name that a `let` binds to one. The call then gives back what a direct call of that function gives back, so `(map-some (some (as-str (str n))) trim)` is the error, as it is with `(fn (x) (trim x))`. `(map-some (some (as-str (str n))) len)` runs, because `len` returns no borrow.

The check follows an argument into a callback's parameter only through a type parameter that the callee's type gives to both. The first parameter of the callback of `reduce` holds the start, so `(reduce items (as-str (str n)) (fn (longest item) (tidy longest)))` is the error at the `str`.

A callback's parameter that owns its value is a local, so `(map-some (some (->tag :name (str n))) (fn (tag) (as-str (:name tag))))` is the error at the `as-str`.

The check follows a value into a call only when the value's type holds one borrow, or borrows nested in each other, as `(vec (ref str))` does. A pair of texts holds two borrows side by side, and its type does not say which one the call returns.

The written type of a `rust` template says what its result borrows, as the type of a function does, whether the program calls the template or passes it as a callback. The check does not compare the type with the Rust.

With `(def last-of (rust "{{ let _ = {0}; {1} }}" (where (a) (fn (a a) a))))`, a function or a closure that returns `(last-of (as-str (str n)) s)` is the error, because the type gives both arguments and the result the one type `a`.

A template whose Rust drops an argument runs when its type keeps that argument apart from the result. Two type parameters do so, as in `(where (a b) (fn (a b) b))`, and so do two lifetimes, as in `(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'b str)))`.

A template whose result holds no borrow gives no argument back. So a template that clones one of two `string` values runs with a created text, also with the type `(where ((a clone)) (fn (a a) a))`.

A type parameter of a callee carries a borrow out of a call only when the type that it stands for holds one. So `(clone (at (vec (str n)) 0))` runs, because `clone` takes a `(ref a)` and returns an `a`, which is a `string` here.

A call can consume one type parameter of an argument and return another. `map-ok` takes a `(result a e)` and returns a `(result b e)`, so `(map-ok (ok-or (some (as-str (str n))) 1) (fn (_) s))` runs when `s` is a borrowed parameter: the created text sits in `a`, and only `e` returns. With the callback `(fn (v) v)`, the text returns through `b` and is the error.

An iterator borrows its items and can also borrow the text that only finds them. So `(collect (split s (as-str (str ","))))` runs, because its items borrow `s`.

A call of a function with type parameters, or of a prelude template, that returns one of two texts, one borrowed and one created, is the error at the created text. `(max (:make c) (str "Bolt"))` is such a call when `c` is a borrowed parameter.

`(max (:make c) (:make d))` has the type `string`, but the Rust that it emits is a reference to one of the two fields. In a function with no type parameter, `(tidy (as-str (max (:make c) (:make d))))` is the error, because the signature does not tie the result to `c` and `d`. In a closure or a function with type parameters, the check reports nothing.

It reports only a temporary that Rust cannot promote, because a part of it is a local or runs code.

A temporary that holds a borrow is the error only where the result borrows the temporary itself.

So `(at (vec (ref name)) 0)` is the error at the `vec`, because `at` returns a borrow of the item.

`(deref (at (vec (ref name)) 0))` runs, and so does `(text-of (->view :text name))` when `text-of` returns the `str` field.

A field read through a reference that the temporary holds borrows what that reference points at. So `(:name (at (vec (ref user)) 0))` runs.

The check follows such a temporary in every function and closure, also through a `match` and a `loop`.

A call of a `rust` template is such a temporary only when the root of its text builds a value: a call, a method call, a macro, a cast, a tuple, an array or an operator other than `*`, also in parentheses.

A text such as `{0}.name`, `{0}[0]` or `*{0}` names a place, and Rust borrows from what the argument points at, so `(tidy (as-str (name-of u)))` runs with `(def name-of (rust "{0}.name" (fn ((ref user)) string)))`.

A call of a template that the program writes is such a temporary only in the result of a function with no type parameter. There, a template whose text is a method call that returns a reference must say so in its type, because the check trusts the type that the template writes.

Within a struct or a case, a template is a part that runs code when its text reads a local, as `{0}[0]` does, but not when the text ignores the local or reads it only in a block, an `if`, a `match`, a closure or an assignment.

rustc still reports these returned borrows of a temporary:

- one of a field that a callback reads from a parameter that holds a reference, as `(fn (tag) (as-str (:name tag)))` does over the items of a vector (rm-af7e)
- one that a callback reads from a parameter whose type the callee writes as a reference, as with the type `(where (b) (fn ((ref str) (fn ((ref str)) b)) b))` (rm-af7e)
- one of a `let`-bound field, an `assoc` or a `try` (rm-f778), or of a constant that a block computes (rm-e878)
- one of a field read straight off a call or a built struct (rm-42a4)
- one inside a pair, a map or another stored value (rm-13d2)
- one of a field of a value that a template builds, as `{0}.clone().name` does (rm-63e4)
- one that an iterator holds (rm-b87d)
- one that a `recur` passes to a loop name that the function returns (rm-3d6a)
- one of a field of a generic struct that a function builds at two types (rm-47ef)
- one that a callback returns as `(ref a)`, where `a` is a type parameter of the callee, as with the type `(where (a) (fn ((fn (int) (ref a))) (ref a)))` (rm-2dc1)
- one that a callback returns when the check cannot tell its function, such as a parameter or an `if` that chooses one of two functions (rm-5241)
- one that a callback reads from the result of another callback, as with the type `(where (a b c) (fn (a (fn (a) b) (fn (b) c)) c))` (rm-5241)
- one that a `match` pattern binds to a name, as in `(match (some (as-str (str n))) ((some m) m) (none s))` (rm-0a6d)
- one that a call of a method of a Rust trait that the program declares gives back or creates (rm-e2ee)
- one of an owned value that a `rust` template that the program writes creates, except in the result of a function with no type parameter

A `ref` that a function with no type parameters passes to a template that only clones it, as in `(both (ref (str n)) s)` with the text `({0}.clone(), {1})`, is a false `L0510` when the function returns the pair directly (rm-a069).

A `ref` or an `as-str` written directly on a template that names a place, as in `(ref (head-of v))`, is a false `L0510` (rm-63e4).

A template that is a block, written before an operator, is a rustc error of its own (rm-8aae).

The check can miss a borrow read out of a generic struct that the program builds at more than one type, as `(second (:in (:in b)))` reads one with `(defstruct (box a) :in a)` and `b` bound to `(->box (->box (pair 1 text)))`. rustc reports the lifetime errors the compiler does not see, mapped back to the source and the names the program wrote.
