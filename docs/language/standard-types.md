# Standard types

## The types and their functions

The prelude binds these Rust types, the traits that abstract them, and the functions that use them:

| Type | Rust | Functions |
|---|---|---|
| `(vec a)` | `Vec<A>` | `vec push! len iter copied collect get pop! insert-at! remove-at! extend! retain! sort! sort-by! windows chunks at dedup! first last empty? contains? join reverse reverse!` |
| `(slice a)` | `[A]` | `iter windows chunks at first last empty? contains? join reverse` |
| `(box a)` | `Box<A>` | `box` |
| `(pair a b)` | `(A, B)` | `pair pair/pair` |
| `(option a)` | `Option<A>` | `some none option/some option/none some? none? unwrap-or unwrap-or-else unwrap expect map-some then-some` |
| `(result a b)` | `Result<A, B>` | `ok err result/ok result/err ok-or ok? err? unwrap-ok unwrap-err expect-ok map-ok map-err then-ok` |
| `(iterator a)` | `impl Iterator<Item = A>` | `range map filter reduce for-each enumerate zip sum count max min max-by-key any? every? find take take-while` |
| `char` | `char` | `alphanumeric? whitespace? digit?` |
| `str`, `string` | `&str`, `String` | `display str char print println eprintln chars lines split trim subs as-str parse parse-error from-str lower-case upper-case push! empty? contains? starts-with?` |
| `(sorted-map key value)` | `std::collections::BTreeMap<K, V>` | `sorted-map get keys vals iter update into-sorted-map assoc set! len empty?` |
| `(hash-map key value)` | `std::collections::HashMap<K, V>` | `hash-map get keys vals iter update into-hash-map assoc set! len empty?` |
| `duration` | `std::time::Duration` | `seconds millis micros nanos sleep elapsed` |
| `instant` | `std::time::Instant` | `now elapsed` |
