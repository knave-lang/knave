# RFC 0103: Every sequence operation takes vectors and iterators

**Status:** Proposed
**Date:** 2026-12-25

## Problem

A vector passes to `map`, `filter` or `reduce`, but an iterator does not pass to `last`, `first`, `at` or `join`. The user has to know which values are iterators and which operations refuse them. The owner wants iterators to stay an implementation detail (H15, roadmap item rm-a171).

On `main` at 6caac91dc, each of these calls is an error:

| Call | Error today |
| --- | --- |
| `(last (range 0 3))`, and the same for `first`, `second`, `at`, `get`, `reverse`, `windows`, `chunks` | `L0401` expected `(slice _)`, found `(iterator _)` |
| `(last (iter v))`, `(copied (iter v))` | `L0401`, although `(last v)` and `(copied v)` work |
| `(len (filter v big?))`, `(empty? (iter v))` | `L0404` does not implement `sequence` |
| `(contains? (range 0 3) 1)` | `L0404` does not implement `(contains int)` |
| `(join (split "a b" " ") ",")` | `L0404`, with a help that allocates a vector |
| `(sum (iter v))` | `L0404` `(ref int)` does not implement `number` |
| `(into-sorted-map (map items entry))` | `L0401` expected `(vec (pair _ _))` |

The prelude cannot solve this alone. `(reverse items)` is valid Rust only when the iterator runs backwards, and the type `(iterator a)` does not say whether it does. If `reverse` accepted every iterator, a one-way iterator would reach rustc as E0277 or E0599, and a rustc rejection is always a bug (decision rm-d936).

The research behind this RFC is report 551 of rm-a171. Its probes were run again for this RFC on that commit and on rustc 1.95.0.

## Settled before this RFC

Decision rm-6bb6 takes the report's answers to four of its eight questions:

- **Q1. Text is not a sequence of items.** Its items could be bytes, characters or lines, so `chars`, `lines` and `split` stay the way in.
- **Q2. `last` on a one-way iterator runs one pass.** The source wrote that pass, as it does with `max`.
- **Q3. An `int` range does not know its length in Rust.** `(reverse (take (range 0 9) 2))` is therefore an error with a help. `0..9` stays `0..9` in the emitted Rust.
- **Q8. A function has one reach for the whole program.** Rust's `impl Trait` allows no other without emitting the function twice.

Accepted [RFC 0070](0070-foreign-names.md) also builds on the owner's decision that `count` leaves the prelude and `len` serves collections and iterators (rm-1d2e). The report kept `count` and made `len` an error on an iterator of unknown length. This RFC follows the owner's decision instead.

Q4 to Q7 are open. [Choices for the owner](#choices-for-the-owner) gives each one its options.

## Options

### One rule for every operation

The rule has four parts.

1. **An operation that reads a sequence takes an iterator.** A vector, a slice or a map becomes one through the Adjustment rule that exists today. This adds no pass: Rust's slice iterator answers `len`, `count`, `nth`, `last` and `next_back` without visiting the items.
2. **An iterator has a reach.** The reach says whether the iterator runs backwards and whether it knows its length. The compiler infers it. An operation that needs a reach states it, and most need none.
3. **A vector or a slice keeps its own Rust method**, such as `v.last()`, `v[1]` or `v.len()`, so the emitted Rust reads as it does today.
4. **An operation never hides a cost.** Where an iterator cannot do the work without an allocation, the compiler reports `L0479`, and the help writes the call that allocates.

```lisp
(last (range 0 3))
(last v)
(reverse (map v double))
(join (split "a b" " ") ",")
```

```rust
(0_i64..3_i64).next_back()
v.last()
v.iter().map(double).rev()
crate::rt::join("a b".split(" "), ",")
```

### Collect inside the operation

`(reverse items)` would collect a one-way iterator into a vector and reverse that. Every call would work, but the program would allocate where the source writes no allocation.

### One type for each reach

`(backward-iterator a)` and `(sized-iterator a)` would stand beside `(iterator a)`. Every adapter would need one signature for each reach, and the user would see four types.

### One runtime trait for collections and iterators

A Rust trait `Last` would be implemented for slices and for every `Iterator`. Rust rejects the pair with E0119, because a later version of `std` may implement `Iterator` for a slice reference.

## Recommendation

Take one rule for every operation.

### What each operation accepts and emits

In this table, `it` is the emitted iterator, `v` a vector or a slice, and `a` the item type. "Any" means that the operation accepts a vector, a slice, a map or an iterator of any reach. An operation that takes an iterator uses the iterator up, except `empty?`. A later read of that iterator is `L0501`, as today.

#### Reads

| Operation | Accepts | Emits for an iterator | Emits for a vector or a slice |
| --- | --- | --- | --- |
| `len` | any, and text | `crate::rt::length(it.len())` if the length is known, else `crate::rt::length(it.count())` | `crate::rt::length(v.len())` |
| `empty?` | a collection, text, or an iterator that knows its length | `it.len() == 0`, which does not use `it` up | `v.is_empty()` |
| `contains?` | any but a map, and text | `crate::rt::contains(it, &x)`, which stops at the first match | `v.contains(&x)` |
| `first` | any, and a pair | `it.next()` | `v.first()` |
| `second` | any, and a pair | `it.nth(1)` | `v.get(1)` |
| `last` | any | `it.next_back()` if it runs backwards, else `it.last()`, one pass | `v.last()` |
| `at` | any but a map. `(set! (at m k) value)` on a map stays as it is | `crate::rt::at(it, i)`, which reads up to `i` and panics past the end | `v[i]`, still a place |
| `get` | any, and a map by key | `crate::rt::get(it, i)`, which reads up to `i`. A negative `i` gives `none` and reads nothing | `v.get(i)` |
| `sum`, `product` | any whose items are numbers or borrows of numbers | `it.sum::<N>()`, `it.product::<N>()` | `v.iter().sum::<N>()` |
| `join` | any whose items are `string` or `(ref str)` | `crate::rt::join(it, separator)`, one pass and no vector | `v.join(separator)` |
| `reduce`, `for-each`, `any?`, `every?`, `find`, `max`, `min`, `max-by-key`, `collect` | any | as today | as today, through `v.iter()` |
| `into-sorted-map`, `into-hash-map` | any whose items are owned pairs | `it.collect::<BTreeMap<_, _>>()` | an owned vector: `v.into_iter().collect::<BTreeMap<_, _>>()` |

A read of a vector gives `(ref a)` and a read of an iterator gives the iterator's own item, so `(first v)` is `(option (ref int))` and `(first (range 0 3))` is `(option int)`.

`(first m)` on a map reads the first entry of `m.iter()`. The entry order of a `hash-map` is not fixed, as with `iter` today.

#### Steps

"Backwards" and "length" say when the result runs backwards and when it knows its length. "Same" means that the result keeps what the input has.

| Operation | Accepts | Emits | Backwards | Length |
| --- | --- | --- | --- | --- |
| `reverse` | a vector, a slice, a sorted map, or an iterator that runs backwards. Text gives a new `string` (H10) | `it.rev()`, `v.iter().rev()` | yes | same |
| `copied` | any whose items are borrows of `copy` values | `it.copied()`, `v.iter().copied()` | same | same |
| `map`, `map-indexed` | any | `it.map(f)`, and `map-indexed` over `it.enumerate()` | `map` same. `map-indexed` as `enumerate` | same |
| `filter`, `remove`, `keep` | any | `it.filter(f)`, `it.filter_map(f)` | same | no |
| `take`, `drop` | any | `it.take(n)`, `it.skip(n)` | only if the input runs backwards and knows its length | same |
| `take-while`, `drop-while` | any | `it.take_while(f)`, `it.skip_while(f)` | no | no |
| `zip` | any two | `it.zip(other)` | only if both run backwards and know their length | if both know it |
| `enumerate` | any | `crate::rt::enumerate(it)`, in place of `(0_i64..).zip(it)` | only if the input runs backwards and knows its length | same |
| `concat` | any two or more | `it.chain(other)` | if every input does | no |
| `flat-map`, `flatten` | any | `it.flat_map(f)`, `it.flatten()` | if the input and each inner sequence do | no |
| `windows`, `chunks` | a vector or a slice only | `v.windows(n)`, `v.chunks(n)` | yes | yes |

`(0_i64..).zip(it)` never runs backwards, so `(reverse (enumerate v))` would be an error for no reason that the user can see. `crate::rt::enumerate` wraps Rust's `enumerate` and gives an `int` index.

`map-indexed`, `remove`, `keep`, `drop`, `drop-while`, `concat`, `flat-map` and `flatten` are decided but not in the prelude yet (rm-6ae4). `for-each-indexed`, from the same item, accepts any sequence and gives no iterator.

#### Sources

| Operation | Accepts | Emits | Backwards | Length |
| --- | --- | --- | --- | --- |
| `range` | two integers | `a..b` | yes | as Rust gives it: not for `int`, `u64`, `i128` or `u128` |
| `iter` | a vector, a slice, a map, or an iterator, which it returns as it is | `v.iter()`, `m.iter()`, `it` | yes, except a `hash-map` | yes |
| `keys`, `vals` | a map | `m.keys()`, `m.values()` | yes, except a `hash-map` | yes |
| `chars`, `lines` | text | `s.chars()`, `s.lines()` | yes | no |
| `split` | text | `s.split(p)` | for a `char` or a function separator, not for text | no |
| `line-seq` | standard input | `crate::rt::lines(stdin)` | no | no |

An iterator that `iter` returns as it is keeps its reach.

#### Changes in place

`push!`, `pop!`, `insert-at!`, `remove-at!`, `retain!`, `sort!`, `sort-by!`, `reverse!`, `dedup!`, the first argument of `extend!`, and `set!`, `assoc` and `update` at an index take a vector place, and emit what they emit today. An iterator holds no items to change, so it is `L0479`. The second argument of `extend!` takes any sequence, as today.

### The error and its help

`L0479` is one new code of the types stage, for every operation that cannot take an iterator without a cost that the source does not write. The report proposed `L0472`, which `main` now uses. No branch uses `L0479` today, and the build checks again.

```text
error[L0479]: `reverse` needs an iterator that runs backwards
 --> words.knv:4:12
  |
4 |   (reverse (take-while items short?))
  |            ^^^^^^^^^^^^^^^^^^^^^^^^^ `take-while` gives an iterator that runs one way only
  |
  = help: collect the items into a vector first, which allocates it: `(reverse (collect (take-while items short?)))`
```

The label names the step that lost the reach, so the user can find the step to change. In `(reverse (map (take-while items short?) f))` that step is `take-while`, not `map`. The help writes the argument as the source does.

| Operation | Message | Help |
| --- | --- | --- |
| `reverse` | `` `reverse` needs an iterator that runs backwards `` | collect the items into a vector first, which allocates it: `(reverse (collect items))` |
| `empty?` | `` `empty?` needs an iterator that knows its length `` | read the first item, which uses the iterator up: `(none? (first items))` |
| `windows`, `chunks` | `` `windows` needs a vector or a slice `` | collect the items into a vector first, which allocates it: `(windows (collect items) n)` |
| each change in place | `` `sort!` changes a vector in place, and an iterator holds no items to change `` | collect the items into a local first, which allocates a vector: `(let (sorted (collect items)) (sort! sorted) ...)` |
| a user function | `` `backwards` needs an iterator that runs backwards `` | collect the items into a vector first, which allocates it: `(backwards (collect items))` |

For a user function, a second label marks the use that needs the reach, such as the `reverse` in its body. For a function that returns an iterator, the second label marks the call that needs its result to run backwards.

`(sort! (names))`, where `names` returns a vector, stays `L0419`, because the argument is a vector but not a place.

Every other operation of the tables above accepts every iterator, so it has no such error.

### How the compiler knows the reach

The prelude states the reach, and inference carries it.

- **The prelude names the Rust traits.** `prelude/types.knv` names `DoubleEndedIterator` and `ExactSizeIterator` beside `iterator`, and the compiler reads the names from there.
- **Each template states its result's reach**, by the tables above. rustc 1.95.0 accepted every "yes" and rejected every "no" that a probe tested. A prelude that claims too much would make rustc reject the emitted Rust, so an `emit` fixture that rustc compiles covers each row.
- **It needs the compiler, not a kernel form.** The reach of a result depends on the reach of an argument, and only inference can carry that. `docs/language.md` records this reason.

**A function has one reach at each of its iterator positions.** The compiler joins what every use in the program needs. If no use needs a reach, the position has none, and the emitted signature is the one of today.

```lisp
(defn doubled (xs)
  (map xs (fn (x) (* x 2))))

(defn main ()
  (prn (collect (reverse (doubled (range 0 3))))))
```

```rust
fn doubled(xs: impl DoubleEndedIterator<Item = i64>) -> impl DoubleEndedIterator<Item = i64> {
    xs.map(move |x: i64| x * 2)
}
```

`main` needs the result of `doubled` to run backwards, so `doubled` needs the same of `xs`. Another call, `(doubled (take-while items small?))`, is then `L0479` at its argument. `len` and `last` need no reach, so a call to either in a function's body never makes a caller fail.

`len`, `empty?` and `contains?` also take text and maps. A function such as `(defn size (xs) (len xs))` that is called with collections and text stays generic over `sequence`, as today. If one caller passes an iterator, every vector caller passes `v.iter()`. Text and an iterator cannot meet in one function, so that mix stays `L0404`.

### How a vector keeps its own method

A template clause (`docs/language.md`, Rust interop) picks Rust text by an argument's type. Today it reads the type after the adjustment, where a vector is already an iterator. The build lets a clause name `slice`, or a reach, and read the type before the adjustment:

```lisp
(def last
  (rust "{owned 0}.last()"
    (where (a) (fn ((iterator a)) (option a)))
    (slice "{0}.last()")
    (backwards "{owned 0}.next_back()")))
```

The spelling is a sketch, and the build settles it. `reverse` on text and `first` and `second` on a pair give another result type, which a clause cannot. They keep going through the collection rules of `map-at`, as `first` does today.

## Choices for the owner

Each choice stands alone. The first option of each is the recommendation.

### Q4. What does a temporary vector yield?

A temporary is a vector that no name holds, such as the result of a call. Today the compiler always writes `.iter()`, so its items are borrows of a value that is about to be dropped. That causes three failures on `main`:

```lisp
(defn long-names ()
  (collect (filter (names) long?)))
```

This gives rustc's E0515, "returns a value referencing data owned by the current function".

```lisp
(extend! all (names))
```

This gives `L0401` expected `(iterator (own str))`, found `(iterator (ref (own str)))`.

```lisp
(defn last-first (n)
  (reverse (collect (range 0 n))))
```

This gives `L0510`, although the call is what the help of `L0479` tells the user to write.

**Option A: owned items, unless the step takes a borrow (recommended).** The compiler writes `.into_iter()`, which clones nothing. It keeps `.iter()` where the expected item is a borrow. All three programs above then compile, and `(reverse (collect items))` yields the same type of item as `items`. A map follows the same rule and yields owned pairs. A vector in a local, a field or a parameter still lends its items.

```lisp
(collect (filter (names) long?))
(collect (map (names) shout))
```

```rust
names().into_iter().filter(|name: &String| is_long(name)).collect::<Vec<_>>()
names().iter().map(shout).collect::<Vec<_>>()
```

`shout` takes a `(ref string)`, so its call keeps `.iter()`. The cost of this option: a closure with no written type now owns its item, so `(collect (map (names) (fn (n) (as-str n))))`, which runs today, becomes `L0510`. A local for `(names)` or a written `(iter (names))` keeps it working.

**Option B: always owned items.** The rule is shorter, and a step never decides. `(map (names) shout)`, which runs today, becomes `L0401`, because `map` passes a `string` where `shout` takes a `(ref string)`.

**Option C: keep `.iter()`.** Nothing changes for programs of today. The three failures need another fix, and `L0510` has to explain a program that `L0479` suggested.

### Q5. Does `(reverse (split text " "))` run without a vector?

Rust cannot run `text.split(" ")` backwards, but it has `text.rsplit(" ")`, which starts at the end.

**Option A: report `L0479` (recommended).** The rule has no exception. Its help offers the `collect`, and a second help offers the separator that costs nothing if the separator is a literal of one character:

```lisp
(reverse (split text (char " ")))
```

```rust
text.split(' ').rev()
```

**Option B: emit `rsplit` when `reverse` holds a `split` directly.**

```lisp
(reverse (split text " "))
```

```rust
text.rsplit(" ")
```

It allocates nothing, but the two are not the same operation. With the separator `"aa"`, `"aaa"` splits into `""` and `"a"`. Reversed, that is `"a"`, `""`. `rsplit` gives `""`, `"a"`. The answer would also change if the user put the `split` in a local first.

**Option C: report `L0479`, and add a prelude function for `rsplit`.** The user writes the other operation by its own name, such as `(split-from-end text " ")`. This can also come later, because it changes nothing in option A.

### Q6. Does the prelude have a `sort` that returns a vector?

The prelude has only `sort!`, which needs a place. To sort the result of a step, the user writes a local:

```lisp
(let (sorted (collect (filter years recent?)))
  (sort! sorted)
  sorted)
```

**Option A: `sort` takes an owned vector and returns it (recommended).** It sorts the vector that it is given, so it allocates nothing beyond what Rust's `sort` uses. The `collect` in the source shows the one vector. `sort` takes the same orders as `sort!`, and `sort-by` pairs with `sort-by!`.

```lisp
(sort (collect (filter years recent?)))
(sort years >)
```

```rust
crate::rt::sorted(years.iter().copied().filter(is_recent).collect::<Vec<_>>())
crate::rt::sorted_by(years, |left, right| right.cmp(left))
```

`(sort years)` moves `years`. A later read is `L0501`, whose help writes `(sort (clone years))`. An iterator is `L0479`, with the help `(sort (collect items))`.

**Option B: `sort` takes any sequence and collects it.** `(sort (filter years recent?))` is shorter, but the vector is hidden, which the principle "Rust's performance and model" of `AGENTS.md` rules out.

**Option C: no `sort`.** A user who wants it writes a function of two forms. `reverse` and `reverse!` stay the only such pair.

### Q7. How does a type write a reach?

The compiler infers a reach, so a program rarely writes one. It matters in a written signature, in what `knave types` and `infer` print, and in a trait method, whose signature inference cannot read from a body.

**Option A: words after the item (recommended).** `backwards` and `sized` follow the item type, in that order.

```lisp
(type doubled (fn ((iterator int backwards)) (iterator int backwards)))
(type newest-first (fn ((iterator int)) (iterator int backwards sized)))
```

```rust
fn doubled(xs: impl DoubleEndedIterator<Item = i64>) -> impl DoubleEndedIterator<Item = i64>
fn newest_first(xs: impl Iterator<Item = i64>) -> impl DoubleEndedIterator<Item = i64> + ExactSizeIterator
```

A written reach is exact. `(iterator int)` with no word leaves the reach to inference, as `(ref str)` with no lifetime leaves the lifetime to it, so no signature of today changes meaning. In a trait method, `(iterator int)` has no reach, because the compiler has no single body to infer from. `knave types` and `infer` print a word only for a reach that the program needs, so most output stays `(iterator int)`, and pasting the output back emits the same Rust.

**Option B: the same words, and `(iterator int)` is always exact.** A signature with no word promises nothing. `(reverse (doubled v))` on a signature `(fn ((iterator int)) (iterator int))` is `L0479`, and its help adds `backwards` to the signature. The reader sees every promise, but the user edits a signature for something that the compiler could decide.

**Option C: bounds in a `where`.** This is closer to how a bound on a type parameter reads, and it makes the user name the iterator's type:

```lisp
(type doubled
  (where ((items (iterator int) backwards))
    (fn (items) (iterator int backwards))))
```

A result still needs the words of option A, so the language would have two spellings.

**Option D: no spelling.** Only inference knows a reach. A trait method can then never return an iterator that runs backwards, and `infer` output can hide why a call fails.

## Decision

The project owner has not decided yet. The answers to Q4, Q5, Q6 and Q7 go here with the date.

## Rejected options and why

- **Collect inside the operation:** it allocates a vector that the source does not write.
- **One type for each reach:** four types for the user, and one signature for each reach on every adapter.
- **One runtime trait for collections and iterators:** Rust rejects it with E0119.
- **No reach, and `reverse` on every iterator:** a one-way iterator reaches rustc, which is a bug by decision rm-d936.
- **An error for `len` on an iterator of unknown length:** the owner decided that `len` counts it (rm-1d2e, RFC 0070).
- **A runtime range type that knows its length:** `crate::rt::range(0, 9)` reads worse than `0..9`, for one rare error (Q3).
- **A buffer inside `windows` and `chunks` on an iterator:** it hides an allocation for each window.

## Rule

No rule changes until the owner accepts this RFC. The build then states the rule beside the ones that it extends in [docs/language.md: Standard types](../docs/language.md#standard-types), [Printed forms](../docs/language.md#printed-forms), the Adjustment bullet of [Ownership](../docs/language.md#ownership) and the clauses of [Rust interop](../docs/language.md#rust-interop).

## Build items

Each item is one pull request, measured against its base by CI's instruction counts.

1. **The reach.** `reverse` on iterators, the reach of every source and step, one reach for each function position, the spelling of Q7, and `L0479` for `reverse` with its explanation.
2. **The reads.** Clauses that read the type before the adjustment, then `first`, `second`, `last`, `at`, `get`, `contains?`, `copied`, `iter` and `empty?`, and `L0479` for `empty?`, `windows`, `chunks` and the changes in place. `len` belongs to rm-1d2e, which needs these clauses and the reach.
3. **The whole-sequence reads.** `join`, `sum`, `product`, `into-sorted-map` and `into-hash-map`. Rust's `sum` panics inside `std` on an overflow, so the build must keep the location that [RFC 0090](0090-panic-locations.md) requires.
4. **`crate::rt::enumerate`**, and the choices of Q4 and Q6 that the owner takes.

rm-6ae4 builds its adapters on item 1 and states each one's reach by the table above.
