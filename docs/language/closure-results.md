# Closure results

## What decides the form

A closure bound by `local` without a written type may return a borrow of its parameters, as a function does.

Its uses decide its form.

While every use passes borrows that live as long as the enclosing function's shared lifetime, or `'static` when the function has none, each parameter whose borrow can reach the result takes that lifetime: `(let (first (fn ((s (ref str))) s)) (println (first "Leaf")))` in `main` emits `let first = |s: &'static str| s;`.

A use needs more when it does one of these:

- passes a shorter borrow, such as a borrow of a local, or a borrow that a function gives its callback for the length of the call
- gives the closure to a function that can call it with a shorter borrow, or to another closure
- stores the closure in a struct field
- returns the closure from a function that has no shared lifetime

A use that only stores the closure, as `(vec first)` does, needs no more.

## When an argument holds several borrows

When an argument holds several borrows, one shorter borrow makes it shorter only if the compiler can show that the closure receives all of them.

It can for each of these:

- a value built at the call, as `(left (pair "a" (as-str name)))`
- the result of a function whose type parameters carry each of them into the result
- the only part of a value that holds a borrow, as `(first (pair both 1))`
- the result of a function, a trait method or a function value whose emitted signature gives every borrow of the argument the lifetime of the result, as `((picker) p)` with `(defn picker () (fn ((both (pair (ref str) (ref str)))) (first both)))`

Two borrows that a signature writes with the same lifetime have one lifetime.

The compiler reads the lifetime of a struct or an enum in a signature as it reads the lifetime of a reference.

Every other argument is a part, as `(first p)`, a name that a `match` binds, a key or a value read out of a map whose keys and values both hold borrows, or `(firsts p)` with `(type firsts (where ((a copy) b) (fn ((pair a b)) (pair a a))))` is.

A part counts as a shorter borrow only when every borrow that it can come from is shorter, because the compiler does not follow which of them the part is: with `p` bound to `(pair "a" (as-str name))`, `(same (first p))` keeps `&'static str`, and `(same (second p))` gets rustc's lifetime error.

The result of a `rust` template that the program writes never counts as a shorter borrow, because the compiler does not know which borrows the template returns: with `pick` as such a template, `(same (pick (as-str name)))` gets `L0512`.

No argument counts as a shorter borrow when it comes from a function value whose written lifetime no call can choose, such as a function in a field of a struct that declares the lifetime: the call gets `L0512`.

The result of another `local` closure counts as a shorter borrow when that closure takes a borrow of any length and the call passes it a shorter one, as `(same (first (other (as-str name))))` does.

If that result may be shorter and goes to a closure that keeps the shared lifetime, both closures keep the shared lifetime, and the call of the first one gets `L0512`.

Borrows that share one lifetime, such as the elements of a `vec` or the fields of a struct with no written lifetimes, count as one borrow here, and one shorter borrow among them makes it shorter.

## The helper function

When a use needs more, the closure takes a borrow of any length at each call.

A Rust closure cannot declare a lifetime, so the compiler emits a helper function whose bound does: with a local `line`, `(let (first (fn ((s (ref str))) s)) (println (first (as-str line))))` emits `fn first_signature<F: for<'a> Fn(&'a str) -> &'a str>(closure: F) -> F { closure }` and `let first = first_signature(|s| s);`.

The helper sits beside the `let`.

Its bound is `Fn`, `FnMut` or `FnOnce`, whichever the closure's body decides.

The parameters whose borrows can reach the result share `'a` with the result, and every other parameter stays elided, so `(fn ((items (ref (vec int))) (label (ref str))) (println label) (at items 0))` gives `for<'a> Fn(&'a [i64], &str) -> &'a i64`.

A borrow that the body stores in a parameter or a `local` that the result returns can reach the result too. So with `(defn put! (kept next) (set! kept next))`, both parameters of `(fn (a b) (put! a b) a)` share `'a`, and so do those of a function.

A function-typed parameter whose result can reach the closure's result names `'a` in its own result: `(let (show (fn (make) (:make (make)))) ...)` gives `for<'a> Fn(&mut dyn FnMut() -> Car<'a>) -> &'a str`.

When a function-typed parameter's result holds a borrow that cannot reach the closure's result and its parameters hold none, that borrow takes a lifetime of its own, `'b`.

A Rust item cannot use the generics of the function around it, so the helper declares again each type parameter that the closure's type or its bounds name, with its bounds, and the call names them: `first_signature::<A, _>(|items| &items[0])`.

In a trait's default body, the helper's `Self_` stands for `Self`.

## The function beside its uses

A closure whose result type is opaque, such as an `(iterator char)`, has no type that a bound can name.

If a use of such a closure needs more and the closure captures nothing, it emits as a function beside its uses: `(let (walk (fn ((s (ref str))) (chars s))) (println (count (walk (as-str line)))))` emits `fn walk(s: &str) -> impl Iterator<Item = char> { s.chars() }`.

A parameter whose borrow does not reach the iterator stays out of it with `+ use<...>`: `(let (parts (fn ((s (ref str)) (years (ref (vec int)))) (println (len years)) (split s ","))) ...)` emits `fn parts<'a>(s: &'a str, years: &[i64]) -> impl Iterator<Item = &'a str> + use<'a>`, so `years` can change while the iterator is in use.

## Loans through either form

The loan check follows a call of either kind as it follows a call of a function, so a change to `years` while `(first years)` is in use is `L0518`.

## When a closure gets neither form

A closure literal gets one of these forms only when it is itself the value of the `local`, not the result of a block or a branch there.

A closure gets neither form in each of these cases:

- its value, or its opaque result, meets another value that must have the same Rust type, in the branches of an `if` or a `match`, a `vec`, a `push!`, a `set!` or a `recur`, or goes to a template that can join it to another value, because a value of either form has a Rust type of its own
- its opaque result goes to code that may need a trait that the form does not promise
- a function-typed parameter that takes a borrow itself can reach its result, because the bound cannot name that result's lifetime
- its result can borrow from a capture as well as from a parameter, because no single lifetime covers both, and the error that a `try` in its body returns is part of its result
- a borrow of its parameter can leave the call, as when it pushes the parameter onto a captured vector
- its body uses a closure that has neither form
- the compiler cannot tell where its body puts a borrow
- it takes a borrow of a temporary that may end before the last use of its result, as the next section says
- a parameter's type is or holds an opaque type, as an `(iterator char)` parameter does
- its result holds an opaque type inside another type, as `(option (iterator char))` does
- its result is opaque and can hold a function-typed parameter or a borrow that the parameter returns
- its result is opaque, and its body uses a capture or a type parameter that its own type does not name
- its result is opaque, its body stores a borrow, and the compiler cannot confirm which parameters reach the result

Code may need more than the opaque result promises when it is one of these:

- a method of a Rust trait, other than a method of `Iterator` that needs no other trait, such as `count`
- a `rust` template that the program writes
- a function with a bound on that parameter: `cycle` needs `Clone`, and `(cycle (parts line))` keeps the closure's own type

The compiler can tell where a body puts a borrow only when the body gives each borrow to code that it knows:

- the forms of the language
- a function that the program defines
- a trait method
- a function or a macro of the prelude
- a closure literal of the body
- a function-typed parameter of the closure
- a closure outside that has one of these forms

The body must also do none of these things:

- turn a value that can hold a borrow into a trait object, as `(show-it (box (->tag s)))` does for a `(box shape)` parameter, or call a function that takes a borrow and returns a trait object, because the trait object's type is `'static`
- pass a borrow to a `rust` template that the program writes or that one of its macros builds, even through a macro of the prelude
- pass a borrow to a method of a trait that the program declares with a `rust` clause, or to a function with such a trait as a bound
- pass a borrow to any other function value, such as one read from a field, returned by a call or captured
- compute or name a mutable borrow of a value that can keep a borrow, as `(if (empty? s) (mut xs) (mut ys))` does
- compute, name or pass beside another borrow a value that keeps a borrow in a `rust-type` that the program declares

The lending parameters of a closure that gets neither form take the enclosing function's shared lifetime, or `'static` when the function has none: `(fn ((s (ref str))) (if (empty? s) (as-str fallback) s))` in `main` emits `|s: &'static str|`, and in a function with the shared lifetime emits `|s: &'a str|`.

## When a temporary lasts long enough

A closure that takes a borrow of a temporary gets one of these forms only where the compiler is certain that the temporary lives until the last use of the result.

A temporary lives until the end of the Rust statement that builds it, or as long as the `local` that keeps a borrow of it. The result of the closure can pass through these places on its way to its last use there:

- an argument of a function, a closure or a trait method, when the call needs no block of its own and is no tail call of the function to itself
- an argument of a template of one expression, as those of `len`, `println` and `vec` are
- a field of a new struct, a payload of a variant, or a field that is read
- the value that a `match` with a refutable pattern takes apart, so `(match (some (f (as-str (str "tt")))) ((some s) s) (none ""))` runs
- the value of a `local`, so `(let (z (f (as-str (str "tt")))) (len z))` runs, when the compiler can lift the temporary out of the value, as the next paragraph says
- a `do`, a `let`, a branch of an `if` or an arm of a `match` whose value a `local` keeps, so `(local kept (do (f (as-str (str "tt")))))` runs, when the compiler can lift the temporary out of the last value of that block, branch or arm

The compiler lifts the temporary of a `local` when the borrow passes only through calls, new values, fields and branches that hold it.
It lifts none out of an iterator, as in `(local letters (chars (f (as-str (str "tt")))))`, or out of a value that `deref` copies, as in `(local kept (deref (at (vec (f (as-str (str "tt"))) "k") 0)))`.
It asks this of each value that gives the result of a kept `do`, `let`, branch or arm, at any depth, so `(local kept (if (> n 1) (deref (at (vec (f (as-str (str "tt"))) "k") 0)) "a"))` gets `L0512` too.
The same copy runs as an argument, as in `(println (deref (at (vec (f (as-str (str "tt"))) "k") 0)))`.

At every other place the closure gets neither form, and the call gets `L0512`. These are the common ones:

- the value of a `match` whose only arm always matches, because it emits a `let`, and the compiler counts on no `owner` for the temporaries of that `let`, as in `(match (f (as-str (str "tt"))) (z (len z)))`
- an argument or the result of a called closure literal, even when a `try` in the literal keeps it a Rust closure, and a first value or a next value of a `loop`
- an argument of a tail call of the function to itself, because it emits an assignment to the parameter in a Rust `loop`, as in `(go (f (as-str (str "tt"))) (- n 1))` at the end of `go`
- a value that becomes a trait object, as in `(box (->tag (f (as-str (str "tt")))))` for a `(box shape)` parameter, because the trait object's type is `'static`
- an argument of a template that places it in a block or a closure, calls a macro other than the standard formatting macros and `vec!`, or writes its arguments twice or out of order, as `hash-map`, `sorted-map` and a template of the program can
- a value that `assoc` or `set!` stores, and an argument of a call that changes a value that can hold a borrow, as `(push! names (f (as-str (str "tt"))))` does
- the value of a `do`, a `let`, a branch or an arm that no `local` keeps, as in `(println (do (f (as-str (str "tt")))))`
- the result of a function or a closure

A call needs a block of its own when Rust needs an argument evaluated before the call borrows a value:

- a call of a closure or a function parameter that changes a value, when one of its arguments names the callee, as `(f (f (as-str (str "tt"))))` does when `f` changes a capture
- a call of a closure that a closure bound by a `local` borrows as a function that can change a value, when one of its arguments names the callee, as `(f (f (as-str (str "tt"))))` does when the same function also has `(show f)`, before or after the call, with `(local show (fn (g) (println (g "x"))))`
- a call that changes one argument and names it in another, as `(grow! counts (f (as-str (str "tt"))) (len counts))` does

A closure gets neither form too when its argument is a borrow that such a place has already ended, as in `(f (do (println "in") (as-str (str "tt"))))`.

An owned value that a pattern binds ends with its arm, and a `local` of a block ends with the block, even when another `local` keeps the result. So `(local kept (match (some (str "tt")) ((some s) (f (as-str s))) (none "")))` gets `L0512`.

A borrow of a `local` outside the block outlives it, so `(f (f (as-str own)))` runs.

Each turn of a tail call ends every `local` and every owned parameter of the function, so `(go (f (as-str own)) (- n 1))` gets `L0512` too.

A trait object outlives every `local` and every owned parameter, so `(box (->tag (f (as-str own))))` gets `L0512` for a `(box shape)` parameter.

An argument of a `rust` template that the program writes counts here as a borrow that the result can hold, because the compiler does not know which borrows the template returns.

## The calls that `L0512` refuses

A call of a closure that has neither form is an error, `L0512`, when it passes a borrow of a local value or of a temporary to a parameter whose borrow the closure returns, because neither lifetime outlives the local.

When the closure has neither form because its value or its result meets another value, a call that passes a parameter without the shared lifetime is `L0512` too.

Its help suggests `defn`, whose result can borrow from its arguments.

When the borrowed value is a local of a nested block, such as a `let` local, a `local` inside a `when` or a `loop`, or a `match` binder, the label says that the local is dropped at the end of its block, and the error gives no `defn` help, because a `defn` cannot appear inside a block.

The closure returns a parameter's borrow when the parameter reaches its result through the forms that the `L0510` check follows, except that a call's result reaches the parameter when any argument that the result can borrow reaches it, as `maybe` reaches `(unwrap-or maybe "none")`.

`L0510` reports a call only when every such argument borrows a local, because a generic callee's result can borrow from one of its arguments alone.

A call through a `local` alias of the closure is a call of the closure: with `(let (again first) (again years))`, the label and the help of `L0512` name `first`, and a label on each alias says what it aliases, as ``` `again` is `first` ``` does.

A call that passes such a closure a borrow of a parameter that does not take the shared lifetime gets rustc's lifetime error.
