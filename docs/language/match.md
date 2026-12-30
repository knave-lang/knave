# Match

## Patterns and arms

A `match` tests one value against patterns:

```lisp
(match shape
  ((circle r) (* 3.14 r r))
  ((rect width height) (* width height))
  ((labeled _ size) size)
  (point 0.0))
```

An arm is one pattern and a body of any number of forms, as `(1 (println "a") 2)`.

The body is a `do`: its last form is the arm's value, and an arm with no body is `unit`, as a `cond` clause with no body is.

The last form is in tail position, so `recur` works in an arm, and a call to the enclosing function in an arm compiles into the enclosing tail loop.

When one arm borrows a small Copy value and another arm gives the value, the match copies the borrow out, as a call argument does.

A pattern is `_`, a literal, a bare name, a case pattern, or a struct pattern, and patterns nest.

Literal patterns are numbers, booleans and strings.

A struct pattern is positional or labeled.

A positional pattern is `(type-name pattern...)`, with exactly one pattern per field in field order.

A wrong count is the wrong-number-of-pattern-parts error, as for a case.

A labeled pattern is `(type-name :field pattern...)`: it names any of the fields in any order and skips the rest, so `(match p ((point :x a) (println a)))` binds `x` and emits `let Point { x: a, .. } = p;`.

A labeled pattern emits what the positional pattern with `_` at each skipped field emits.

A label that names no field of the type is `L0460`, a field labeled twice is `L0461`, a pattern that holds both positional parts and labels is `L0462`, and a label that names a field with no pattern after it is `L0463`.

A struct pattern nests inside a case or pair pattern, and either of those nests inside it. An owned matched value moves each bound field out, and a `ref` or `mut` matched value binds a `&` or `&mut` field, as for every other pattern.

A pattern is sure when no value can fail it: `_`, a bare name that binds, a struct pattern whose parts are sure, or a case of a one-case enum whose parts are sure.

A `match` with one sure arm emits `let <pattern> = <value>;` and then the arm's body, in place of a Rust `match`.

A name that such an arm binds is declared further out when a borrow of its value leaves the arm, as `docs/language/match-names.md` says.

A struct pattern therefore emits a `let` that names the fields it binds and writes `..` for the fields it skips, with `_` or by leaving them out, as in `let Parsed { node, .. } = p;`.

`let-match` takes the binding list of `let` with a pattern in place of each name, and a body: `(let-match ((pair word count) entry (point :x x) p) body ...)`.

Each pair is a one-arm `match` around the rest, so each value sees the names bound before it, a sure pattern emits `let <pattern> = <value>;`, and a pattern that some value fails, as `(let-match ((some x) (some 1)) ...)`, is `L0433` with the missing case.

The macro builds every `match` in one expansion, so a long list does not reach `L0326`.

It reports `L0334`, `L0335` and `L0336` for its own form, as `let-try` does.

A binder of two items that ends in a literal, as `(a 1)`, is a name and its value in their own parentheses only when its head names no struct or case, which `pattern-head?` tests, so `(meters 5)` stays a pattern.

It states `(header-shape (let-match bindings) :bindings)`:

```lisp
(let-match ((pair word count) (pair "apples" 3)
            (point x _) p
            total (+ x count))
  (println word)
  (println total))
```

```rust
let (word, count) = ("apples", 3_i64);
let Point { x, .. } = p;
let total = x + count;
println!("{}", word);
println!("{}", total)
```

A `string` value matched against string literals emits `.as_str()` on the value, which borrows and allocates nothing.

A string literal nested in a pattern, at a position of type `string`, binds a fresh name and adds an `if` guard that compares the name with the literal, as `Some(Token::Symbol(text)) if text == "("`.

Several such literals in one pattern join their guards with `&&`.

A position of type `str` matches the literal directly.

A case name in a pattern is short, as in `(circle r)`. Its enum is the type of the value at that position. When the matched value's type is still unknown, the enum is the one visible enum that has every case name the arms use. If two visible enums fit, the match is an error that asks for one qualified pattern. A qualified pattern, such as `(shape/circle r)`, is always allowed.

A bare name that names a case with no payload of the matched enum is that case.

Any other bare name binds the value.

A case pattern binds no value, so in its arm the name keeps its meaning from outside the `match`.

A case with a `struct` payload takes its patterns as a struct does: one pattern per field in field order, or `:field pattern` pairs that name any of the fields and skip the rest, as `(labeled :text t)` or `(shape/labeled :size 0.0)`.

The same errors apply.

A label on a case with a positional payload or no payload is `L0460`, whose help says that the case takes its parts by position.

When the matched value is a reference, each name a pattern binds is a reference of the same kind, as Rust's default binding modes do.

A name bound to a payload or a field declared with a function type is such a borrow too. The payload or field holds a `fn` pointer, which Rust copies, so three uses of the name copy the function out of the borrow:

- a call of the name
- the name itself where a `fn` type is written, such as a parameter, a field, a result or a `let` with a type
- `(deref key)`

A type is written where the source text holds it. A text with a `_` at any depth writes nothing for any of its parts. A `fn` type that an earlier value or inference decides copies nothing, so the order of the values never decides what a later `set!` changes.

An argument copies the function only when one of these callees writes a `fn` type at its position:

- a definition or a trait method, through its signature or a type on its parameter, also where the definitions call each other or themselves
- a parameter, a local or a field whose own type is written
- a closure called where it stands, through a type on its parameter
- `recur`, through the written type of the parameter or the `loop` name

A type on a parameter counts in place of the signature, so with `(type act (fn ((fn (int) int)) int))` and `(defn act ((f _)) (f 3))`, `(act key)` is `L0401`.

An alias such as `(let (f act) (f key))`, a closure that a `let` without a type binds, a branch `((if flag act other) key)`, a name that a pattern binds and the result of a call write no type, also when a function with a signature stands behind them. An argument to them is `L0401`.

So `(let ((f _) act) (f key))` and `(let ((f (fn ((fn (int) int)) _)) act) (f key))` are `L0401`, and `(let ((f (fn ((fn (int) int)) int)) act) (f key))` copies the function.

A constructor or an `assoc` copies the function where the declaration writes a `fn` type for the field or the payload. A field declared as a type parameter keeps the borrow, so `(assoc (->cell :v double) :v key)` is `L0401`.

The type of a result or of a `let` reaches the name through an arm of a `match`, the last form of a function's body and a case such as `some`. It does not reach the name through `if`, `cond`, `do`, `let`, `vec` or the type parameter of a struct, and an argument's type does not reach into an arm of a `match` or into `some`. Those are `L0401`, and `(deref key)` repairs them.

The type of a parameter also reaches the name that a closure argument returns, as in `(act (fn (_) key))`.

Where definitions call each other or themselves, a type on a parameter reaches only a name that is itself the argument. There, a name that a closure argument returns is `L0401` unless the called definition has a signature. `(deref key)` in the closure repairs it.

`set!` of a local or a field to the name and `push!` of the name are `L0401` too, also where the local, the field or the items have a written `fn` type. `(deref key)` repairs them there.

Where the type of the local, the field or the items comes from a named function or a closure, rustc refuses the copy, as in `(let (k double) (set! k (deref key)) (k 3))`.

Every other use gets the borrow. With `chosen : (ref rule)` and the case `(by-key (fn ((ref user)) u16))`, the arm `((by-key key) (key someone))` emits `Rule::ByKey(key) => key(someone)`, and passing `key` to a parameter with a written `fn` type emits `*key`.

So a name beside a function is `L0401`, as in `(if flag key double)`, and `(let (kept key) (kept 3))` is `L0403`. Write `(deref key)` there to copy the function.

Under a `mut` reference, `set!` of the name changes the payload or field, also through a second name that a `let` binds to it.

A payload declared as a type parameter stays a reference when it holds a closure.

A `match` must cover every value its type can hold.

A missing value is an error that names up to three missing cases as patterns and counts the rest, as rustc does.

An arm that no value can reach is the lint `L0803`, which `knave lint` prints and which points at the earlier arm covering it.

Numbers and strings are never covered by literals alone, so a match on them needs a `_` or a name arm.

The compiler decides coverage with the usefulness algorithm from Maranget's "Warnings for pattern matching", so nested patterns are checked too.

`match` exists only in program code. In macro code it is an error, because a macro cannot run a value's cases.
