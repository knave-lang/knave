# Infer

## What `infer` returns

`(infer expression)` is a `(ref str)` that holds the expression's type as a `type` signature writes it, through the writer that every diagnostic's type uses ([RFC 0054](../../rfcs/0054-infer.md)), except that text prints as `str` in every representation, as the printing rules under [Type syntax](types.md#type-syntax) say.

The checker checks the expression in place, so it sees the enclosing scope, and its constraints count, bounds included: `(defn wrap (x) (println (infer (str x))) (some x))` generalizes to `(where ((a display)) (fn (a) (option a)))`.

The program never runs the expression, and the ownership pass and the emitter never see it, so `(println (infer (vec 1 2)))` emits `println!("{}", "(vec int)")`, `(infer s)` after `s` moved is allowed, and `(infer (println "x"))` prints nothing and is `"unit"`.

- The text is written after the enclosing definition's inference, pinning and literal defaulting, so `(infer 1)` is `"int"`, and `(let (x 1) (println (infer x)) (the u8 x))` prints `u8`.
- A type variable that appears in no binding outside the expression is generalized with its bounds: `(infer none)` is `"(where (a) (option a))"`, and `(infer identity)` is `"(where (a) (fn (a) a))"`.

  A variable that only a bound names is generalized too, so the bounds paste into a signature whole: `(infer =)` is `"(where ((a (partial-eq b)) b) (fn (a b) bool))"`.

  The generalized variables take the next names that the enclosing definition's type does not use, so `(defn wrap (x) (println (infer (pair x none))) (some x))` prints `(where (b) (pair a (option b)))`.

  A variable that a binding outside the expression shares is not generalized, and one the definition never fixes is `L0407` at its binding.

  A variable that stays inside the expression is no error, because the operand never emits: `(infer (len (vec)))` is `"usize"`.

- A call in the expression is a use under the pin rules, as it is outside `infer`, so `(infer (wrap "s"))` beside `(wrap 1)` keeps `wrap` generic. `(infer (port))` beside `(listen (port))` is `L0401`, as `(prn (port))` is there.
- A call of a [function copied for each struct](structs.md#functions-copied-for-each-struct) gives the type that the copy for its struct returns, so with `bag` holding `:items (vec int)` and `sack` holding `:items (vec str)`, `(infer (items-of (->bag (vec 1))))` for `(defn items-of (b) (clone (:items b)))` is `"(vec int)"`.
- A parameter of a generic function gives its type variable, so `(infer x)` in `wrap` is `"a"` on every call, also when `wrap` emits with one concrete type.
- A function type is written `fn`, never `fn-mut` or `fn-once`.
- A text that names a definition shows each parameter that ownership borrows as `(ref t)` or `(mut t)`, as the emitted Rust takes it ([RFC 0089](../../rfcs/0089-infer-shows-inferred-borrows.md)), so pasting the text as the definition's `type` signature leaves the program unchanged, with three exceptions.

  Text prints as `str` in every representation, and a signature writes owned text as `(own str)` ([RFC 0078](../../rfcs/0078-one-text-type.md)), so `(infer greet)` for `(defn greet (n) (str "hi " n))` is `"(where ((a display)) (fn ((ref a)) str))"`, and its pasted signature writes `(own str)` for the result.

  A bound on a trait that the prelude does not export, such as `contains`, prints by its name, which a signature cannot name, so `(infer has?)` for `(defn has? (m k) (contains? m k))` is `"(where ((a (contains b)) b) (fn ((ref a) b) bool))"`, and pasting it is `L0201`.

  A signature that writes `(ref t)` or `(mut t)` makes the parameter a reference in the body, so under the pasted signature any whole use of a borrowed parameter can be `L0401`.

  A body that reads a `copy` parameter whole writes `(deref n)`, and one that writes `(ref x)` writes `x`.

  A body that passes the whole parameter to a function whose parameter mode is inferred gives that function its own printed signature, such as `(type bump! (fn ((mut counter)) unit))`.

  A whole read of a value that is not `copy`, as `(iter v)`, has no `(deref v)` form, so it moves into a function whose signature takes `(ref t)`.

  So `(infer increment!)` for `(defn increment! (n) (set! n (+ n 1)) n)` is `"(fn ((mut int)) int)"`, and the body under that signature is `(set! n (+ (deref n) 1)) (deref n)`.

  With `(defn bump! (c) (set! (:count c) (+ (:count c) 1)))` and `(defn peek (c) (:count c))`, the pasted `(type f! (fn ((mut counter)) unit))` over `(defn f! (c) (bump! c) (prn (peek c)))` checks once `bump!` has `(fn ((mut counter)) unit)` and `peek` has `(fn ((ref counter)) int)`, and `(deref c)` does not help there.

  Under `(type c! (fn ((mut (vec int))) int))`, `(defn c! (v) (push! v 1) (reduce (iter v) 0 +))` checks once the read moves into `(defn total (v) (reduce (iter v) 0 +))` with `(type total (fn ((ref (vec int))) int))`, as `(push! v 1) (total v)`.

  With `(defn color? (card (c color)) (contains? (:colors card) c))`, `(infer color?)` is `"(fn ((ref card) color) bool)"`, as `fn is_color(card: &Card, c: Color)` takes it.

  A bare `card` in a signature takes ownership, so a text without the `ref` would move each argument.

  Ownership picks the modes after the checker, so the text takes them once the program's ownership is decided.

  The text keeps the parameter's type and adds only the borrow, so `(infer elements)` for `(defn elements (x) (iter x))` is `"(where (a) (fn ((ref (vec a))) (iterator (ref a))))"`, which emits `&[A]` when pasted, as `types` prints `(ref (slice a))`.

- A parameter's own text shows no passing mode, because a parameter's type is what its signature writes for it: `(defn total (v) (println (infer v)) (reduce (iter v) 0 (fn (sum n) (+ sum (deref n)))))` prints `(vec int)`, though `total` takes `&[i64]`.

  A function value that names no definition, such as `(infer (fn (x) (iter x)))`, never reaches ownership, so its text shows no borrow either: it is `"(where (a) (fn ((vec a)) (iterator (ref a))))"`.

- Two types of one name from two modules print alike. A diagnostic that names both writes the module path before each name, as [Type syntax](types.md#type-syntax) says.
- A type, a trait, an associated type, a `where` binder or a type parameter named after a kernel type, such as `int`, `i64`, `float` or `string`, hides the kernel type in its scope, while a printed type still names the kernel type, so a text that names the kernel type pastes there as the program's type.

  Such a binding is the warning `L0259`, at the binding and at each `use` that imports it.

  A `use` that imports the kernel type itself, as `(use prelude i64)`, reports nothing.

  A library's own bindings and imports report it only when the library is the program being checked, so a program that uses the library gets it at its own `use`.

  A binder or a `use` that a macro introduces hides the kernel type only in that macro's own code, so a type name written at the call still names the kernel type.

  It warns at the binder in the template, with a label on the call, when the macro whose template writes the binder belongs to the program, also when another macro's expansion calls it or when the binder sits in a macro that this template defines.

  A binder that a library's macro writes reports nothing in a program that calls it, also through the program's own macro or a macro that the library's macro defines.

  A binder whose text a call passes into a macro whose definition another macro's template writes warns at that text, and names no macro, when the text there spells the binder.

  A binder that `located` places at other text of that spelling takes the same form, with its label at that text.

- `infer` needs the checker, so macro code, which runs before it, cannot use the form: `infer` at compile time reports L0316, as `try` does.
