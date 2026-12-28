# Template argument order

A template call evaluates its arguments left to right, but Rust runs the text in an order of its own. These rules say which arguments the emitter binds to a `call_argument_N` local before the text.

## Calls that bind arguments

These rules bind an argument only if the call meets each of these conditions. Every other call runs its arguments in the order of its text, as Rust does:

- The compiler is sure that the type of the result and the type of each argument that would run first hold no borrow, as [Limits](#limits) lists.
- The text only passes on each argument that would run first, as an operand or as an argument of a call.
- The signature ties the result to no argument that would run first, as a written lifetime or a type variable of both does.
- No argument that would run first moves the local of the `mut` argument.

A text does more than pass an argument on if it calls a method on it, reads its field, indexes it, calls it, borrows it with `&` or `&mut`, dereferences it, binds it with `ref` or writes to it with `write!`.

## Bound arguments

An argument that conflicts with the `mut` argument is bound first, as [Call order](arguments.md#call-order) says.

Such an argument stays in the call only if the text assigns it to a place that holds the `mut` argument and does not use the `mut` argument before it, so `(put-at! v 0 (grow! v))` with `{0}[{index 1}] = {2}` emits one line. With `{{ let last = {0}.pop(); let other = {1}; last.unwrap_or(other) }}`, `{1}` runs before the `pop`.

When an argument is bound first, an earlier one is bound ahead of it in each of two cases:

- The two use a local that either of them changes or moves.
- The two can each have an effect that a program observes, as [Assigned values](#assigned-values) lists.

So `{0}.len() as i64 + {1} + {2}` with `(def start (said 1))`, `start` as `{1}` and `(grow! v)` as `{2}` runs `said` before `grow!`. A literal as `{1}` stays in the text.

An argument moves a local if it moves the whole local or a part of it, at any depth, such as in a `local` of a `do`, in a branch or in a closure that takes the value. So `(sum! v (:size b) (eat! v b))` binds `(:size b)` ahead of a call that takes `b`. A use of a value that Rust copies moves nothing.

The `let` of a bound argument writes the argument's type, as in `let call_argument_1: i64 = grow(&mut v);`. A number literal, `none` or an empty `vec` in the value then takes that type.

If the result type of the call is `unit`, the block ends the text with `;`. A text such as `{0}.insert({1}, {2})` can return a value that the call drops.

If the text already holds a name such as `call_argument_1`, the emitter gives its local another one, such as `call_argument_1_2`.

An argument is bound before the text of a template only if the text always runs it exactly once. An argument that the text may skip, repeat or delay runs where the text places it, so `(pick! v (said 1) (grow! v))` with `if {0}.is_empty() {{ {1} }} else {{ {2} }}` runs one of the two.

An argument is never bound before an earlier one that stays in the text if the two share a local that either changes or moves, or can each have an effect that a program observes. With `{{ if {0} {{ log({1}) }} {2}[{index 3}] = {4}; }}` and three arguments that print, `{index 3}` stays in the text after `{1}`, and Rust runs `{4}` before it.

A template that names an argument twice, or names its arguments out of order, binds none by these rules. The emitter saves all of its arguments in order in `template_argument_0`, `template_argument_1` and so on before the text. If the text names a local only as `*{0}`, the emitter saves nothing and these rules apply.

## Assigned values

Rust evaluates the assigned value of a template such as `{0}[{1}] = {2}` before the place, so an earlier argument in the place is bound first in each of two cases, and the assigned value stays in the call:

- The value and the earlier argument use a local that either of them changes or moves.
- The value and the earlier argument can each have an effect that a program observes: a changed value, output, input or a panic.

So `(put-at! v (said 0) (said 7))` emits `{ let call_argument_1: i64 = said(0); v[crate::rt::index(call_argument_1)] = said(7); }`, and `(put-at! v 0 (len v))` emits one line with no temporary.

A literal, a global that holds a literal or a function, a read of a local or a field, a comparison of numbers and arithmetic on floats have no such effect. Integer arithmetic can panic. A global with a computed value, an inline `rust` value and a call of any other function each count as an effect.

## Skipped arguments

A template may skip, repeat or delay an argument or an assignment in each of these cases:

- It stands in a branch of an `if` or a `match`, after `&&` or `||`, in a closure or in a loop. `if true {{ {0}[{index 1}] = {2} }}` is such a text.
- A `return`, a `break`, a `continue`, a `?` or an unknown macro stands before it, outside a closure.

An assignment in one of these cases binds no argument first.

An exit in the assigned value or after the assignment changes nothing, so `{0}[{1}] = Some({2})?` and `{{ {0}[{1}] = {2}; return; }}` bind the argument of the place first.

A known macro is `vec!` or a macro that prints, formats or writes. A macro that Rust replaces with a literal, such as `line!`, is known too. Every other macro, such as `assert!`, is unknown.

The compiler does not read every Rust text. An example is a `let` with a written type. An unread text that holds one of these marks may skip each of its arguments, so it binds none first:

- `if`, `else`, `match`, `for`, `while`, `loop`, `async`, `fn`, `return`, `break` or `continue`
- `?`, `&&`, `||` or the bar that opens a closure
- a macro other than `vec!` and those that print, format or write

An unread text without a mark runs each argument that it names. If it holds a `=`, it binds each earlier argument that has an effect or shares a changed or moved local with a later one.

## Limits

A `set!` of an element binds an operand of its place first only for a shared local.

A text that names a local only as `*{0}` and its other arguments out of order, such as `*{0} += {2} - {1}`, runs them in the order of the text.

A later argument that only reads the place of a `mut` argument stays in the text, so it reads what an earlier statement of the text left there. With `{{ {0}.push(5); {1}[0] = {2}; }}`, `(len v)` as `{2}` counts the 5.

These types surely hold no borrow:

- a number, `bool`, `char`, `unit` and `string`
- a type parameter of the enclosing function
- an `option`, a `result`, a `pair`, a `vec`, a `box`, a `sorted-map` or a `hash-map` that holds only such types
- a struct or an enum that holds only such types

Every other type may hold a borrow, such as a `ref`, a `str`, an iterator, a function, a boxed trait and a Rust type of the program.

A call that fails a condition of [Calls that bind arguments](#calls-that-bind-arguments) can run a later argument before an earlier one, or be refused by rustc:

- With `{0}[{1}.area() as usize] = {2}` and a boxed trait as `{1}`, Rust runs `{2}` first.
- With `{0}.len() as i64 + {1}.pop().unwrap() + {2}`, `(grow! v)` as `{2}` runs after `{0}.len()`.
- With `{0}.iter().copied().chain(std::iter::once({1}))`, whose result is an iterator, rustc refuses `(grow! v)` as `{1}` with `E0502`.
- With `Vec::len({0}) as i64 + {1}`, a call as `{1}` that takes `v` itself runs after `Vec::len`.
