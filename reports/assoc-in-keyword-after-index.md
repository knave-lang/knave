# A keyword after an index step in `assoc-in`

Roadmap item rm-9715, from rslisp item 29.

## Question

`(assoc-in garage (:bays 0 :make) "Nissan")` fails today with L0301, "a field step cannot follow an index step" (`prelude/assoc.knv`, `path-update`; fixture `tests/fixtures/check/assoc_in_field_after_index.knv`). Two designs can make it work:

- **A. Field steps in the keys of `assoc-at` and `set-at!`.** A keyword key is a field step: `(assoc-at bays 0 :make "Nissan")` and `(set-at! garage :bays 0 :make "Nissan")`.
- **B. `set!` places through vector elements.** `(set! (:make (at (:bays g) 0)) "Nissan")` becomes a valid place, and `assoc-in` expands to a `let` that binds the base, a `set!` and the base.

Both target the same Rust, which rustc accepts for a struct that holds a borrow:

```rust
let garage = {
    let bays = {
        let mut value = garage.bays;
        value[0].make = "Nissan";
        value
    };
    Garage { bays, ..garage }
};
```

## Recommendation

**Choose A.** B cannot be built without breaking a principle of `AGENTS.md`, and every sound way to build it reduces to A.

## Why B does not stand alone

`at` is a prelude `rust` template, `&{0}[{index 1}]` of type `(fn ((ref (slice a)) int) (ref a))` (`prelude/vec.knv`). In `(:make (at (:bays g) 0))` the field is read through a shared borrow, so the form is not a place. Today it types as a whole-place write and fails with an L0401 whose text does not say why: `expected (mut _), found str`. The checker's place path, `FieldPlace` in `src/types/field_place.rs`, holds only a root and field labels.

`set!` works around this today by peeling `at` forms into `set-at!` keys (`prelude/place.knv`, `at-base` and `at-indices`), so the compiler never learns what `at` does. B has three ways forward:

1. **The checker treats an `at` call as an element place.** This makes the compiler depend on how the prelude implements `at`, which "Small compiler, big prelude" forbids.
2. **`set!` rewrites `at` to a `mut` element template**, such as `&mut {0}[{index 1}]`, and writes the field of its result. The emitted Rust becomes `(&mut garage.bays[0]).make = "Nissan"`, which is not readable as hand-written Rust. Folding it back to `garage.bays[0].make` means matching template text, which RFC 0087 rejected for the same reason.
3. **`set!` peels fields as well as `at` forms**, and passes the steps to `set-at!`. That needs field steps in the keys of `set-at!`, which is design A.

So the user-facing half of B, `set!` through a vector element, is best delivered as a consequence of A: once `set-at!` takes field steps, `set!` peels `(:field ...)` around `at` forms the way it peels `at` today.

## Why A fits the language

- **No new kernel form and no special case in the reader.** `assoc-at` and `set-at!` already take a path of keys (RFC 0087, shape D). A field step extends the path, which the RFC already describes as "the root local, then field, index and key steps".
- **A keyword argument is already a label.** In a call by name, in `new` and in `defstruct`, a keyword is a field label (`docs/language.md`, "Field keywords" and the call-by-name rules). A keyword key of `assoc-at` and `set-at!` follows the same rule. A map key cannot be a keyword value, because a keyword in value position is a field-reading closure, which has no `ord` or `hash`, so the rule takes no meaning away.
- **The prelude change is a deletion.** In `path-update`, the branch that fails on a keyword after an index step becomes the branch that hands the rest of the path to `assoc-at`. Leading field steps keep their struct-update form.
- **It gives users `set!` through elements for free**, as the previous section says: `(set! (:alive (at cells i)) true)` emits `cells[crate::rt::index(i)].alive = true`.

## Scope for the build

- A path may mix field and index steps in any order, as `(:rows 0 :cells 1 :alive)`.
- A map key step stays the last step. A field after a map key cannot add a missing key, so it stays an error with its own message. Lifting that rule is a separate question.
- A field step on an element whose type is still open needs the element's struct. The existing open-type rules for field reads apply, such as the `has` bound refusal in `tests/fixtures/check/field_read_refused_nested_set_at.knv`.

## Files design A changes

Expander and core IR:

- `expand/src/core/expr.rs`: `KeyedPath.keys` becomes a list of steps, a field label or a key expression.
- `expand/src/expand/expression/collection_lowering.rs`: `keyed` lowers a keyword key to a field step instead of a field-reading closure.
- `expand/src/core/printer.rs`, `expand/src/expand/recur_check.rs`, `src/lint/composite_forms.rs`: print and walk the steps.

Type inference and typed IR:

- `src/types/forms/association.rs`: types `assoc-at` along a mixed path, a struct field between index steps.
- `src/types/infer.rs` (`infer_set_at`), `src/types/forms/vector_write.rs`, `src/types/forms/write_collection.rs`, `src/types/forms/map_write.rs`, `src/types/forms/open_set_at.rs`: type `set-at!` along a mixed path.
- `src/types/synthetic_template.rs`: `set_at` writes field segments such as `.make`, and `builds` recognizes them.
- `src/types/typed.rs`, `src/types/typed_assignment.rs`, `src/types/walk.rs`: the typed `Assoc` and `Assign` nodes carry steps.
- `src/types/index_checks.rs`: skips field steps in the negative-index check.

Ownership:

- `src/ownership/moves.rs`, `mutation.rs`, `values.rs`, `usage.rs`, `kinds.rs`, `loans/body_walk.rs`, `text/body_flows.rs`: walk steps, reading only key expressions.
- `src/ownership/place_text.rs`: names a written place with field steps, as `(:make (at (:bays garage) 0))`.

Emission:

- `src/emit/expressions.rs` (`assoc_block`) and `src/emit/open_literals.rs`: emit `.make` for a field step.

Prelude and docs:

- `prelude/assoc.knv`: `path-update` hands the rest of the path to `assoc-at`; the `assoc-in` docstring drops "A keyword step after an index step is an error".
- `prelude/place.knv`: `set!` peels field reads around `at` forms; its docstring drops the error for "a field of an `at` form".
- `docs/language.md`: the kernel table rows for `assoc-at` and `set-at!`, the "Value updates" and "Assignment" bullets.
- Tests: `tests/fixtures/check/assoc_in_field_after_index.knv` moves to `tests/fixtures/emit/` and runs; new fixtures cover `set!` and `set-at!` through an element, a mixed path with two index steps, and a field after a map key.

## Files design B would change

For the record, B by way 1 changes:

- `src/types/field_place.rs`, `src/types/typed.rs` (`field_place`): an element step in the place path, recognized from the `at` template.
- `src/types/passing/argument_passing.rs`: accepts the field of an element as a `mut` place.
- `src/types/changed_root.rs`, `src/ownership/changes.rs`, `src/ownership/place_text.rs`: walk the place through an element.
- `src/emit/expressions.rs` (`place`) and `src/types/borrowed_index.rs`: emit the place without the borrow.
- `prelude/assoc.knv`, `prelude/place.knv`, `docs/language.md`: as for A.

Way 1 is the dependency on the prelude's implementation of `at` that `AGENTS.md` forbids, so this list is not a build plan.
