# Template argument order

A template call evaluates its arguments left to right, but Rust runs the text in an order of its own. These rules say which arguments the emitter binds to a `call_argument_N` local before the text.

## Bound arguments

An argument that conflicts with the `mut` argument is bound first, as [Call order](arguments.md#call-order) says.

Such an argument stays in the call only if the text assigns it to a place that holds the `mut` argument and does not use the `mut` argument before it, so `(put-at! v 0 (grow! v))` with `{0}[{index 1}] = {2}` emits one line. With `{{ let last = {0}.pop(); let other = {1}; last.unwrap_or(other) }}`, `{1}` runs before the `pop`.

An argument is bound before the text of a template only if the text always runs it exactly once. An argument that the text may skip, repeat or delay runs where the text places it, so `(pick! v (said 1) (grow! v))` with `if {0}.is_empty() {{ {1} }} else {{ {2} }}` runs one of the two.

An argument is never bound before an earlier one that stays in the text if the two share a changed local or can each have an effect that a program observes. With `{{ if {0} {{ log({1}) }} {2}[{index 3}] = {4}; }}` and three arguments that print, `{index 3}` stays in the text after `{1}`, and Rust runs `{4}` before it.

A template that names an argument twice, or names its arguments out of order, binds none by these rules. The emitter saves all of its arguments in order in `template_argument_0`, `template_argument_1` and so on before the text. If the text names a local only as `*{0}`, the emitter saves nothing and these rules apply.

If a bound argument borrows a temporary through an iterator, a slice or a `ref`, the temporary gets an `owner` local before it, so `(extend! v (vec (grow! v)))` emits `let owner = vec![grow(&mut v)];` and then `let call_argument_1 = owner.iter().copied();`.

## Assigned values

Rust evaluates the assigned value of a template such as `{0}[{1}] = {2}` before the place, so an earlier argument in the place is bound first in each of two cases, and the assigned value stays in the call:

- The value and the earlier argument use a local that either of them changes.
- The value and the earlier argument can each have an effect that a program observes: a changed value, output, input or a panic.

So `(put-at! v (said 0) (said 7))` emits `{ let call_argument_1 = said(0); v[crate::rt::index(call_argument_1)] = said(7) }`, and `(put-at! v 0 (len v))` emits one line with no temporary.

A literal, a read of a local or a field, a comparison of numbers and arithmetic on floats have no such effect. Integer arithmetic can panic, and a call of any other function counts as an effect.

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

An unread text without a mark runs each argument that it names. If it holds a `=`, it binds each earlier argument that has an effect or shares a changed local with a later one.

## Limits

A `set!` of an element binds an operand of its place first only for a shared local.

A text that names a local only as `*{0}` and its other arguments out of order, such as `*{0} += {2} - {1}`, runs them in the order of the text.

An argument whose type names a Rust type of the program, such as `(deftype pairs (rust "std::slice::Windows<'_, i64>"))`, stays in the text if it lends a temporary, because the compiler does not know what the Rust type borrows. Arguments then run in the order of the text.

A later argument that only reads the place of a `mut` argument stays in the text, so it reads what an earlier statement of the text left there. With `{{ {0}.push(5); {1}[0] = {2}; }}`, `(len v)` as `{2}` counts the 5.

A template keeps every argument in the call, in the order of the text, if its result borrows from an argument that would run first, because a local of the block would end before the result.

The signature names such a borrow with a written lifetime. A result that is or holds an iterator, a function or a Rust type of the program can hide one, so the call also stays whole if such an argument is a value of the call, like `(vec (said 1) 2)` or `(clone v)`, and either condition holds:

- Its parameter is a reference.
- The text borrows it, as `{1}.iter()` and `&{1}` do.

An argument that names a local still runs first.

A text of such a template can borrow a temporary of its own, as `vec![0; {1}].iter()` does. If an argument runs first, rustc refuses the call with `E0716`, because the temporary ends with the block.
