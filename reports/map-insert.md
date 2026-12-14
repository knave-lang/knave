# Inserting into a mutable map

Roadmap item rm-abba, from rslisp item 139.

## Question

A program cannot add a key to a map it holds as `(mut (hash-map ...))` or `(mut (sorted-map ...))`. `set!` on `(at m k)` emits `*m.get_mut(&k).unwrap() = v` (`SET_AT_KEY` in `src/types/synthetic_template.rs`), which panics on a missing key, and `assoc` moves the map, which a `mut` borrow cannot give up. Two designs can close the gap:

- **A. A new prelude insert form**, `(insert! m k v)`.
- **B. `set!` inserts on a missing key**, so `(set! (at m k) v)` adds the key or replaces its value.

## Recommendation

**Choose B.** It gives the map one rule for every write that names a key, emits the Rust a person would write, and adds no form to the language.

## Today

This program checks, then panics when `record!` meets the missing key `2`:

```lisp
(defn record! ((m (mut (hash-map int int))) k v)
  (set! (at m k) v))

(defn main ()
  (let (m (the (hash-map int int) (hash-map 1 10)))
    (record! m 1 11)
    (record! m 2 20)
    (println (len m))))
```

`knave emit` writes:

```rust
fn record(m: &mut std::collections::HashMap<i64, i64>, k: i64, v: i64) {
    *m.get_mut(&k).unwrap() = v
}
```

and `knave run` stops with `called Option::unwrap() on a None value`.

Writing `(set! m (assoc m k v))` in `record!` instead fails with `L0401 expected (vec _), found (mut (hash-map int int))`, which does not say that `assoc` needs an owned map.

Programs work around the panic by filling every key in advance. The corpus entry `tests/fixtures/corpus/warehouse/tally.knv` seeds `kinds` with each category before its loop writes `(set! (at kinds kind) ...)`.

## Design A: an insert form

```lisp
(defn record! ((m (mut (hash-map int int))) k v)
  (insert! m k v))
```

A prototype `rust` definition, `{0}.insert({1}, {2})` of type `(fn ((mut (hash-map key value)) key value) (option value))`, emits this Rust, and rustc accepts it:

```rust
fn record(m: &mut std::collections::HashMap<i64, i64>, k: i64, v: i64) -> Option<i64> {
    m.insert(k, v)
}

fn main() {
    // ...
    record(&mut m, 2, 20);
    m.insert(3, 30);
    println!("{}", crate::rt::Shown(&m.insert(3, 31)));
}
```

Its costs:

- **One template covers only one map type.** `HashMap::insert` and `BTreeMap::insert` are inherent methods, so one signature cannot take both maps without a trait. The form becomes either a new `map-at` operation, which grows a kernel form, or two names.
- **`set!` still panics on a missing key.** The language keeps two ways to store a value at a key, and they differ only in that case. Build item rm-25ce also requires that `SET_AT_KEY` stop emitting `get_mut(...).unwrap() =`, which A alone does not meet.
- **Returning Rust's old value leaks into callers.** `record!` above returns `(option int)` because its body ends in the insert. Returning `unit` instead needs the same statement handling that B needs.

## Design B: `set!` inserts

The source stays as the user writes it today:

```lisp
(defn record! ((m (mut (hash-map int int))) k v)
  (set! (at m k) v))
```

A prototype changed `SET_AT_KEY` to `{0}.insert({1}, {2})` and gave `MapWrite` the map's key type by value in place of a borrowed query. It emits this Rust in statement position, which rustc accepts:

```rust
let mut m: std::collections::BTreeMap<i64, i64> = std::collections::BTreeMap::new();
m.insert(2, 3);
```

In a value position, the prototype's output fails in rustc, because `insert` returns `Option<V>` and `set!` returns `unit`:

```rust
fn record(m: &mut std::collections::HashMap<i64, i64>, k: i64, v: i64) {
    m.insert(k, v)
}
```

```text
error[E0308]: mismatched types
2 |   (set! (at m k) v))
  |   ^^^^^^^^^^^^^^^^^ expected `()`, found `Option<i64>`
```

So the emitter must end the insert with a semicolon wherever its value is used. The assignment is a typed node (RFC 0087), so the emitter writes it from the node and needs no template text for this. The target Rust, which rustc accepts:

```rust
fn record(m: &mut std::collections::HashMap<i64, i64>, k: i64, v: i64) {
    m.insert(k, v);
}

fn count(m: &mut std::collections::HashMap<String, i64>, word: String) {
    m.insert(word, 1);
}

if s.is_empty() {
    println!("empty")
} else {
    s.insert(5, 6);
}

println!("{:?}", {
    s.insert(7, 8);
});
```

The last case is `(prn (set! (at s 7) 8))`, as in `tests/fixtures/run/set_at_map_as_argument.knv`. It prints `(do)` today and still does.

## Why B fits the language

- **One rule for every keyed map write.** `assoc`, `assoc-in` and `update` already add a missing key, and their docs say so ("A map adds a missing key"). With B, `set!` follows the same rule, and `docs/language.md` loses the sentence that makes `set!` the exception.
- **It reads as a language with a garbage collector.** Python's `d[k] = v`, JavaScript's `m.set(k, v)` and Clojure's `assoc!` all add a missing key. A user who writes `(set! (at m k) v)` expects the same.
- **It needs no new form.** `set-at!` already carries a map key step, and `map-at` keeps its operations.
- **The emitted Rust is `m.insert(k, v);`**, which a person would write by hand. It allocates nothing that the source does not write.

## What B costs

**The key moves into the map.** `insert` takes an owned key, so the key's type becomes the map's key type by value, exactly as for `assoc`:

- A `string` key that the program reads after the `set!` needs `(clone name)`. `tests/fixtures/emit/set_map_key.knv` writes `(set! (at (mut balances) name) 25)` and then `(println name)`. It checks today and is a use after move under B.
- A string literal no longer queries a `string` key. `(set! (at m "pear") 3)` on a `(hash-map string int)` is `L0401 expected (own str), found str` in the prototype, and takes `(str "pear")`. A map with `(ref str)` keys still takes a literal.
- Changing an existing value through a borrowed query, with no allocation, has no spelling left. No current fixture needs it apart from the two above. If a program needs it later, a `get-mut` reader that returns `(option (mut value))` serves it without touching `set!`.

These rules are the ones `assoc` documents already, so the user learns one rule for both forms.

## Scope for the build

- `SET_AT_KEY` emits `{0}.insert({1}, {2})`, and the emitter closes it with a semicolon in a value position, so no snapshot holds `get_mut(` followed by `.unwrap() =` (rm-25ce, criterion 291).
- `MapWrite` passes the map's key type by value and drops the borrowed query and its `require_key_borrow` check.
- The `set!` docstring in `prelude/place.knv` and the map paragraph of `docs/language.md` state that a map adds a missing key and takes a key of the map's key type, in the words `assoc` uses.
- A map key step stays the last step of a path, as decision rm-9d5b keeps it.
- A `run` fixture inserts `"b"` into a `(mut (hash-map ...))` that lacks it and prints the map (rm-25ce, criterion 290).

Fixtures whose snapshots or verdicts may change:

- `tests/fixtures/emit/`: `hash_map`, `sorted_map`, `set_map_key`, `set_map_borrowed_struct`, `set_at_map_negative_key`, `set_slice_and_map_parameters`.
- `tests/fixtures/check/`: `set_at_map_key_not_borrowed`, `set_at_map_item_mismatch`, `set_at_map_key_not_hash`.
- `tests/fixtures/run/`: `set_map_key`, `set_at_map_struct_key`, `set_at_map_as_argument`, `mut_reference_meets_ref`, `set_slice_and_map_parameters`.
- `tests/fixtures/text/set_at_query_adds_nothing_to_its_keys.knv`.
- The corpus entry `tests/fixtures/corpus/warehouse/tally.knv`, whose seeding of `kinds` the build may drop.

## Follow-up

`(set! m (assoc m k v))` with `m : (mut (hash-map int int))` reports `expected (vec _)`. The error should say that `assoc` moves the map and that `set!` on `(at m k)` writes through a `mut` map. This is separate from the choice above.
