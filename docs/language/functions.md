# Functions

## Bodies

A body is the sequence of forms in `fn`, `macro` and `do`. A `local` binds its name for the rest of the enclosing body. The value of a body is the value of its last form, or unit if the body is empty or ends with a `local`. A `(do)` before the last form has no effect and emits nothing.

[Bindings](../reference/bindings.md#bind-names-with-let) states what `let` binds, for how long, and what its value is ([RFC 0058](../../rfcs/0058-scoped-let.md)).

A binder is what `local` takes.

The body is in tail position.

An empty list is allowed, so `(let () body ...)` is `(do body ...)`.

`let` is a prelude macro that expands every pair to a `local` inside a `do`, so at the end of a function body it emits flat Rust `let` statements, and in argument position it emits a Rust block.

A `let` that cannot bind is an error.

A name without a value is `L0334`, and its help prints the list with the placeholder `value` after that name.

A list of an odd number of items, each a two-item list, as in `((count usize))`, reads either as a binder with its type and no value or as a pair in its own parentheses, so its help shows both fixes.

When the last binder's second item is a literal, which no type is, as in `((index 0))`, the help offers the list with each name and its value straight in it first, as `(let (index 0) ...)`, and a value after that binder second.

Otherwise it offers the value first.

A `let` with no body is `L0335`, because its bindings reach no form.

A binding list that is not a list, as in `(let x 5)`, is `L0336`, with the help `(let (x 5) ...)` or `(def x 5)` when only a name and a value follow.

A list with an even number of items in which a binder is a two-item list whose second item is a literal, as `(step 0)` in `((step 0) (total 1))`, is `L0336` too, and its help prints the list with each name and its value straight in it.

A list reports `L0334` before `L0335`.

A `local` outside a body is `L0227`, and its help wraps the code in a `let` that shows the binding as written, as `(let (x 5) ...)`.

A name in a value that is unbound and names a type, as `int` in `(let (year int) 2025)`, keeps `L0201` and its similar-name suggestion, and adds the note that a type goes beside a name in a binding, as in `(let ((year int) 2025) ...)`, or in a `type` signature.

The note appears on the first such name of each form of a body and of each module-level value, because only the compiler knows which names are types.

A struct name at the head of a call gets no note, because there it reads as a call of a constructor.

A name that names a macro keeps `L0304`, and a value that resolves stays valid, so `(let (make pair) ...)` binds `make` to the function `pair`.

The prelude's own code follows one style rule: bind the steps of a function body with `local`, and use `let` where only one expression fits or where a binding should end before the body does. Every documentation example, in a docstring, an explanation or the reference, binds with the block form of `let`, as in `(let (a 1 b 2) body ...)`.

1. **The steps of a function body use `local`.** They add no nesting and read as the Rust they emit.
2. **A position that takes one expression uses `let`:** an `if` branch, a `match` arm or an argument.
3. **A binding that only the next few forms use, or whose name would mislead later in the body, uses `let`.**

A function that calls itself in tail position compiles to a Rust loop.

The call reassigns the parameters that change, then starts the next iteration.

A parameter to which the call passes a new value, such as a struct it builds or a local the loop body binds, takes the own mode unless it is a small Copy type, because a borrow of that value would not outlive the iteration: `(count-up limit (->counter :label (str "c") :count (+ (:count state) 1)))` emits `state = Counter { ... };` with `mut state: Counter`.

A parameter to which the call passes itself, another parameter, or a field of one keeps the mode its uses need.

A call to itself anywhere else stays recursive.

A `fn` that the program calls where it is written emits as a block that binds each parameter with `let`.

A parameter whose argument is a local of the same name, bound earlier in the same body, reuses that local's binding when nothing reads the local from the call on, the `fn` body and the call's other arguments included ([RFC 0058](../../rfcs/0058-scoped-let.md)).

A borrow or a closure of the local that an earlier binding holds counts as a read while that binding is read from the call on.

So `(let (n 0) ((fn (n) (if (< n 3) (recur (+ n 1)) n)) n))` emits `let mut n: i64 = 0;` and the loop, with no second binding.

## Keyword parameters

A `defn` parameter list whose first element is a keyword declares keyword parameters, read like `defstruct` fields.

Each `:name` takes an optional type, so `(:x :y)`, `(:x int :y int)` and a mix declare two parameters.

A parameter keyword whose name ends with `:` is `L0332`, as a field keyword is.

A type is never a keyword.

The body names each parameter without the `:`.

A list headed by `defaults` is always the defaults clause, even right after a keyword, and it comes last, as in `defstruct`.

Any other parameter list keeps its plain meaning.

```lisp
(defn add (:x int :y int) (+ x y))

(defn greet (:name str :greeting (defaults :greeting "hello"))
  (str greeting ", " name))
```

```rust
fn add(x: i64, y: i64) -> i64 {
    x + y
}
```

`defn` defines a positional function under a hygienic name, and a macro `add` that reads each call with the constructor's rule, with parameters in place of fields:

1. `:key value` pairs are a call by name.

   `(add :y 7 :x 6)` emits `add(6, 7)`, and `(greet :name "ana")` emits `greet("ana", "hello")`.

   An error names the missing, unknown or repeated parameter: `(add :x 6)` is "missing parameter `y` in `add`", `(add :z 6 :y 7)` is "`add` has no parameter `:z`", and `(add :x 6 :x 7)` is "`:x` is given twice in `add`".

   With `(defn sort-users (:key (fn ((ref user)) (ref str)) :label str) ...)`, `(sort-users :key :name :label "by name")` passes the `:name` closure as `key`.

2. Any other call that holds a keyword is `L0338`, as `(add 6 :y)` is.
3. Any other call with exactly one argument per parameter is positional. `(add 6 7)` emits `add(6, 7)`. Any other call is an error that names the parameter count.

A call by name always passes the arguments in parameter order. When it reorders the arguments, each argument that is a list binds to a temporary first, in the order written, so `(add :y (next-y) :x (next-x))` emits `{ let y: i64 = next_y(); let x: i64 = next_x(); add(x, y) }`. A literal or a name passes as written. A default is inlined at each call that omits it.

In value position, `add` expands to the positional function, so `(let (plus add) ...)` emits `let plus = add;`.

The positional function takes the function's own Rust name, because the macro emits no item.

A call to `add` in its own body expands like any other call, so a call in tail position still emits a `loop`.

`(export add)` exports the macro, and an importing module calls `add` by name or by position.

A `(type add ...)` signature names the positional function's type, with the parameters in declared order.

## Loops

A call to the enclosing function in tail position already compiles to a Rust `loop`, as [Bodies](#bodies) says.

- A written `(recur argument...)` compiles to the same loop.
- `recur` gives each parameter its new value as `set!` does.

  A new value for a parameter that a `set!` made `mut` writes through, so the caller sees the final value: `(recur (+ x 1))` emits `*x += 1; continue;`, and a self tail call does the same.

  A new value for a parameter named `_` drops at once, so `(recur i)` for it emits `let _: i64 = i; continue;`.

  Another such parameter as the new value writes its value, not its borrow, so `(recur b a)` emits `(*a, *b) = (*b, *a);`.

  A new value is a read: a parameter that `recur` passes as another's new value, as `(recur rounds (- rounds 1))` does, stays by value.

  A parameter that `recur` rewrites and no `set!` touches stays by value, as `n -= 1;` in `count-down`.

- `recur` is an error outside tail position.
- The number of arguments to `recur` must equal the number of parameters of the target.
- `recur` targets the nearest `fn`, so the prelude defines Clojure's `loop` as a macro.
- Mutual recursion stays recursion.

## The `loop` form

Rust has no guaranteed tail calls. Without this milestone, recursion is the only way to loop, and a deep loop overflows the stack.

`loop` binds names to values, then repeats its body with `recur`.

It takes the binding list of `let`, so each value sees the names bound before it, and `recur` replaces every value at once.

A name given twice in one `loop` list is `L0203`, because `recur` passes one value per name.

This is the one rule in which a `loop` list differs from a `let` list.

`loop` reports `L0334`, `L0335` and `L0336` for its own form.

When no value names an earlier binder of its list, `loop` calls a `fn` of its names where it is written, with its values as the arguments.

Otherwise it binds its list with `let` and calls that `fn` with the names, so each parameter reuses the binding of its name (see [Bodies](#bodies)), and the loop emits each value into the loop's own binding:

```lisp
(defn countdown-sum (limit)
  (loop (top (* limit 2)
         step top
         total 0)
    (if (> step 0)
      (recur top (- step 1) (+ total step))
      total)))
```

```rust
fn countdown_sum(limit: i64) -> i64 {
    let top: i64 = limit * 2;
    let mut step: i64 = top;
    let mut total: i64 = 0;
    loop {
        if step > 0 {
            (step, total) = (step - 1, total + step);
            continue;
        } else {
            break total;
        }
    }
}
```

The test reads names only, so a value that names an earlier binder by a name bound elsewhere also takes the `let`. A sequential `loop` whose body holds `try` stays a closure called where it is written, because a `?` in it leaves the closure, and a closure parameter cannot reuse a local, so it keeps a copy of each value ([RFC 0058](../../rfcs/0058-scoped-let.md), amended on 2026-11-07).

A `loop` in argument position emits as a Rust block and an inline `loop`:

```lisp
(loop (index 0)
  (if (< index 10) (recur (+ index 1)) index))
```

```rust
{
    let mut index: i64 = 0;
    loop {
        if index < 10 {
            index += 1;
            continue;
        } else {
            break index;
        }
    }
}
```
