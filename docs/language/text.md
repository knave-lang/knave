# Text

`str` is the one text type ([RFC 0078](../../rfcs/0078-one-text-type.md)). The type stage tells owned text from a view only where a program writes `(own str)` or `(ref str)`. The ownership stage decides how Rust holds each text, and writes that representation into the typed program before the emitter runs.

## Text slots

A text slot is each place that holds text: a parameter, a result, a `local`, a field, a payload, and each text inside a type argument of one of those, such as the element of a `(vec str)`.

A slot has one of these representations:

| Representation | Rust | Held by |
| --- | --- | --- |
| owned | `String` | a slot whose every stored value is owned text, or whose text a use needs to own |
| view | `&str` | every other slot |
| lent | `&String` | a slot that only references to owned text reach, or whose text a use needs as such a reference |
| generic | `S: AsRef<str>` | the element of a collection parameter that the body only reads and whose callers disagree |

A written `(ref str)` or `(own str)` pins its slot, in a binder, a field and a `type` signature's parameters and result alike. A bare `str` states no representation, so `(the (vec str) (vec))` and a `:names (vec str)` field take the one that their stores decide.

Because a bare `str` parameter states nothing, it does not meet a `copy` bound, `L0404`. A parameter written `(ref str)` does.

A parameter is a view, unless the body stores it, returns it as owned text or changes it in place.

A parameter that the body stores takes what its callers pass: with only owned callers it is owned, and with only literal callers it is a view.

A function that passes a parameter to itself with new text, as `acc` in `(rep (- n 1) (str acc "x"))`, owns that parameter. A call whose own result feeds the parameter without the parameter in between, as in `(same (same (as-str y)))`, does not make it owned.

The branches of an `if` or a `match` are one slot, so `(if c (str n) "none")` is refused at the literal.

The parameter of a trait method is a view when no body of the method stores it: with only reading bodies, `(greet (fn ((ref self) str) str))` emits `who: &str`. When one body stores it, it is owned in each implementation.

Each call of a trait method takes its receiver as the caller holds it, so one call on a view and one on owned text do not share a slot.

A field has one representation for the whole program. A field that nothing stores into is owned.

A struct gets a lifetime from a field only when the field is a view: `:label str` with only literal stores emits `label: &'a str`.

## Text that a slot refuses

A slot that needs owned text refuses each value that is not owned, `L0503`. A literal, a view and a reference to owned text are not owned.

The primary label is on the refused value, a second label is on the value or the use that made the slot owned, and the help makes owned text, as `(str (:name u))`. For text inside a value, the help maps `str` over the vector, the iterator or the `option`.

Text that a call gives is refused at the call, never inside the function called.

When no value made the slot owned, as for a written `(own str)`, there is no second label. A call that needs owned text by a bound, as `(clone name)` on a view, is labeled itself.

`knave` never writes the copy, because an allocation is always written.

A slot that holds both owned text and a literal, as in `(push! names "a") (push! names (str "b"))`, is refused the same way.

## Views at a store and at a call

A reference to owned text that is stored in a view slot takes the view of its `text-view` row where it is stored, wherever the store stands: `(vec (:name u) "z")` emits `vec![u.name.as_str(), "z"]`.

A slot that only references to owned text reach, and that no use needs as a view, holds the references: `(len (vec (:name u) (:name v)))` emits `vec![&u.name, &v.name]`.

An `option` or an `iterator` of references to owned text takes its row's view where a view of the text is needed, so `(unwrap-or (first names) "none")` over owned names emits `names.first().map(String::as_str).unwrap_or("none")`.

A `some` or another variant that is built from `(ref name)` takes the view of its payload, as a `vec` does: `(vec (some (ref name)) (some "a"))` emits `vec![Some(name.as_str()), Some("a")]`.

A value of any other type that is already built, such as a `(vec (ref (own str)))` local, has no view. Passed where views are needed, it is `L0525`, whose help builds a value of views.

Text at a position that Rust makes generic is viewed there, because Rust coerces no argument that fixes a type parameter: `(get table (:name u))` on a map with view keys emits `table.get(u.name.as_str())`.

A function that is passed by name takes the text as its caller holds it, so `(map (iter names) upper-case)` over views emits a closure with a `&&str` parameter. A function whose parameter is written `(ref str)`, passed where owned text arrives, is `L0401`: `(fn (text) (shout (as-str text)))` lends it. A function whose parameter is written `(ref (own str))`, passed where views arrive, is `L0507`.

A receiver takes no view, because Rust dereferences it.

Owned text at a parameter whose type is written `(ref str)` is `L0401`: `(ref name)` or `(as-str name)` lends it.

## The elements of a collection parameter

The element of a collection parameter is owned when the body needs owned elements, as a `(push! names (str "x"))` does.

Otherwise it takes the one representation that every caller passes, also through a function that only hands the parameter on.

When the callers disagree and the body only reads the elements, the element is generic: `(defn loudest (names) (upper-case (at names 0)))` with an owned and a view caller emits `fn loudest<S: AsRef<str>>(names: &[S]) -> String { names[0].as_ref().to_uppercase() }`.

When the callers disagree and the body changes the collection, or the function is also used as a value, the element is a view and each caller that passes owned elements is `L0526`, whatever the order of the calls. A second label names one caller that passes views.
