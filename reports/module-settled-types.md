# Modules that settle their own types

Roadmap item rm-4345. Measured on Kogworks `ff4e27505` and rmap `4508cacbf` with main `b5f1730a3` and 0.24.0.

The prototype is `reports/module-settled-types.prototype.patch`, which applies to `b5f1730a3db4ce3e3fa8bc9760e5d36647dc4639`.

## Recommendation

**Yes: a module's types come only from its own code and its imports. Use variant (b), where a function stays generic when its body allows it.** Build the fix for the repeated rounds first, because it needs no rule change and saves more of the time than the rule does.

- The rule asks for a written type on 61 functions of Kogworks (1.7%) and on at most 146 of rmap (3.4%).
- The two variants ask for the same written types. Variant (a) keeps 17 and 19 more functions at `int`. Variant (b) follows rm-cb47, which already keeps a library's function generic when its body is.
- The rule makes one module the unit of a new check. Only a long-lived process can use that, because `knave` keeps no cache on disk. One `knave check` gains from fewer runs, and could gain from checking modules in parallel.
- Settle rm-0dde with the rule. Until then, a written `(ref t)` line can break a call that the inferred type allows, so an error cannot always offer a line that works.

The question for the owner: **Do a module's types come only from its own code and what it imports?**

1. Yes, and a function stays generic when its body allows it (recommended).
2. Yes, and an open number becomes `int` at the end of the module.
3. No. Callers keep settling types, and only the repeated rounds are fixed.

## Where the time goes

### Release binaries

`knave check src/main.knv`, all runs in parallel, load about 25 on 24 threads. User time is close to wall time because the check uses one thread.

| Program | Compiler | Wall | User |
| --- | --- | --- | --- |
| Kogworks | 0.24.0 | 8.12 s | 7.94 s |
| Kogworks | main | 8.09 s | 7.94 s |
| rmap | 0.24.0 | 9.51 s | 9.30 s |
| rmap | main | 9.63 s | 9.40 s |

0.23.1 took 8.06 s on Kogworks. It refuses rmap, whose project file records 0.24.0. The item's 15.5 to 17.9 s came from a machine with a load of 54.

### Stages

Wall time from timers added to the compiler, built with the `local` profile, at a load of 38 to 42. The load inflates the times, so read the shares. "Types" and "ownership" are sums over four check runs. The indented rows are part of "types".

| Stage | Kogworks main | Kogworks 0.24.0 | rmap main | rmap 0.24.0 |
| --- | --- | --- | --- | --- |
| Whole check | 15.50 s | 20.96 s | 17.79 s | 15.95 s |
| Read and expand | 0.70 s (5%) | 1.29 s (6%) | 0.97 s (5%) | 1.99 s (12%) |
| Types | 12.14 s (78%) | 17.25 s (82%) | 13.20 s (74%) | 11.97 s (75%) |
| - definitions | 6.18 s (40%) | 9.37 s (45%) | 6.77 s (38%) | 6.08 s (38%) |
| - finalizer | 2.00 s (13%) | 2.63 s (13%) | 2.15 s (12%) | 1.98 s (12%) |
| - declarations | 1.37 s (9%) | 1.81 s (9%) | 1.18 s (7%) | 1.10 s (7%) |
| Ownership | 3.11 s (20%) | 3.30 s (16%) | 4.17 s (23%) | 3.62 s (23%) |

Callgrind on main counts 67.0 G instructions for Kogworks and 79.9 G for rmap. The type checker holds 79% and 73% of them, and ownership 13% and 17%. In Kogworks, `DerivePass::register` holds 12.5%. Allocation, with the clones and drops of `Type`, is the largest self cost, about a quarter.

### Causes

One check makes four check runs. Each run repeats whole-program rounds until no round learns a new fact.

| | Kogworks | rmap | rmap at `d1e9e44` |
| --- | --- | --- | --- |
| Lines under `src/` | 43,124 | 48,676 | 17,204 |
| Check runs | 4 | 4 | 3 |
| Rounds in all runs | 40 | 29 | 3 |
| Instructions on main | 67.0 G | 79.9 G | 5.8 G |

rmap grew to 2.8 times the lines since `d1e9e44`, and its check to 13.7 times the instructions.

**Defects**

1. **Every run starts its rounds again from nothing.** `RoundFacts::default()` drops the shared fields and the settled field reads that the run before it learned. A run on Kogworks makes 10 rounds each time.
2. **The rounds find the shared fields a few at a time.** Seven rounds of each Kogworks run find 78, 28, 8, 3, 5, 4 and 2 fields that need a `has` trait. The struct declarations already show which fields two structs share.
3. **Ownership runs on the two middle runs, and nothing reads the result.** rm-bbfc covers it.

A prototype declared the fields of two structs from the start, and carried the facts from one run to the next. The types of every definition stayed byte for byte the same in both programs. No fixture ran against it, so the effect on diagnostics is unknown. Callgrind counts, which do not depend on the load:

| Prototype | Kogworks | Rounds | rmap | Rounds |
| --- | --- | --- | --- | --- |
| None | 67.0 G | 40 | 79.9 G | 29 |
| Shared fields declared first | 31.4 G | 12 | 58.2 G | 17 |
| Facts carried between runs | 31.4 G | 13 | 43.4 G | 11 |
| Both | 22.5 G (-66%) | 6 | 38.0 G (-52%) | 8 |
| Both, and rm-bbfc | 20.3 G (-70%) | 6 | 34.6 G (-57%) | 8 |

User times fell in step but varied by up to half between repeats on the busy machine, so this report does not rank by them.

**Cost of the size.** With both fixes, one round over Kogworks takes about 0.25 s and one ownership pass 0.7 to 1.2 s. Entries of Kogworks with 299, 2,123, 3,276 and 4,217 definitions in reach took 0.17, 2.16, 3.81 and 5.0 s of user time with the fixes, and 0.37, 4.98, 10.15 and 14.8 s without them, one run each at a load of about 50. Part of the growth that is left comes from the runs, which go from two to four.

The fourth run exists for one new pin in Kogworks and two in rmap. It is not a defect of its own: it is the price of types that callers settle, and the rule removes it.

rm-152f plans tests for growth, rm-6551 studies lint, and rm-eb42 studies name resolution. None of them covers defects 1 and 2.

## What the rule changes

### How the count was made

A prototype checked each program under the rule. Uses in another module no longer settled a number, a generic or a field read, and an exported function took no pin from its callers. The only struct with a field was no longer picked for an open read, as rm-7982 asks.

When a function failed, the prototype gave it the type it has today, as a written type would, and checked again until the program passed. It then compared every function's type with today's.

Four limits:

- The first count of written types is an upper bound, because the prototype may add a type that no longer helps. A second pass under (b) removed each type that the program checks without. It ended for Kogworks, from 81 to 61. For rmap it did not end in 25 minutes, so 146 stays an upper bound.
- A read that relies on a field with two read types was let through: one in the last check run of Kogworks and five in that of rmap. Each could need a line or a change to the one-trait-per-field rule.
- Today one library struct, `command-spec`, is not `copy` only because another module changes it in place. In the prototype, only the struct's own module decides.
- The counts leave out the 415 and 510 definitions of the library knave-commandant.

### Counts

| | Kogworks (a) | Kogworks (b) | rmap (a) | rmap (b) |
| --- | --- | --- | --- | --- |
| Functions | 3,577 | 3,577 | 4,283 | 4,283 |
| Modules | 688 | 688 | 705 | 705 |
| Functions that change type and still check | 176 | 192 (5.4%) | 195 | 214 (5.0%) |
| Functions that need a written type | 81 | 81 (2.3%) | 146 | 146 (3.4%) |
| - of these, exported | 55 | 55 | 82 | 82 |
| - left after the second pass | not run | 61 (1.7%) | not run | not known |
| Modules that stop checking | 45 | 45 | 69 | 69 |

### Functions that change type and still check

| Cause | Kogworks (a) | Kogworks (b) | rmap (a) | rmap (b) |
| --- | --- | --- | --- | --- |
| Field read, through a struct trait | 106 | 106 | 163 | 163 |
| Text | 62 | 62 | 21 | 22 |
| Number literal | 0 | 11 | 0 | 12 |
| Closure | 2 | 2 | 1 | 1 |
| Other | 6 | 11 | 10 | 16 |

The groups come from the traits in the new type. Some functions under "other" also hold an open number, such as one that returns a literal, so (b) differs from (a) in 17 functions of Kogworks and 19 of rmap.

An example of each, checked with the prototype:

| Cause | Function | Today | Under the rule |
| --- | --- | --- | --- |
| Field read | `(defn tall? (each) (> (:height each) 10))` | `(fn ((ref plant)) bool)` | `(where ((a (has :height int))) (fn ((ref a)) bool))` |
| Text | `(defn badge (name) (str "[" name "]"))` | `(fn (str) str)` | `(where ((a display)) (fn ((ref a)) str))` |
| Number | `(defn spaces (width) (collect (map (range 0 width) (fn (_) " "))))` | `(fn (int) (vec str))` | (a) the same, (b) `(where ((a integer step)) (fn (a) (vec str)))` |
| Closure | `(defn counted (read) (match (read) ((ok count) (ok (+ count 1))) ((err failure) (err failure))))` | `(fn ((fn () (result int str))) (result int str))` | (a) `(where (a) (fn ((fn () (result int a))) (result int a)))`, (b) also generic over the number |

### Functions that need a written type

The first counts are the same for (a) and (b). The second pass keeps, in the order of the rows, 44, 7, 4 and 6 functions of Kogworks.

| Cause | Kogworks | rmap | Can the error show the line? |
| --- | --- | --- | --- |
| Open field read | 49 | 122 | Often, see below |
| Field that holds a function | 8 | 0 | Yes when one struct has the field: its declaration gives the type |
| Borrow or value mismatch, and other errors | 6 | 15 | Not from the error alone |
| Called by a function that fails | 18 | 9 | Not today. The error lands in the caller and the line belongs to the callee |

An example of each:

- Open field read: `(defn kept-names (place) (vec (ref (:names place))))`. The line is `(type kept-names (fn ((ref garden)) (vec (ref (vec string)))))`. The prototype reports that the type of `:names` stays open.
- Field that holds a function: `(defn water (routine name) (let (pour (:pour routine)) (pour name)))`. The line is `(type water (fn (care string) string))`.
- Borrow or value mismatch: `(defn read-at-of (ruling) (read-at-cell (ref (:delivery ruling))))` in rmap gets "expected `delivery`, found `(ref delivery)`". The line is `(type read-at-of (fn ((ref ruling)) cell))`. No small program reproduced this cause.
- Called by a function that fails: one module holds `(defn shown (time) (match time ((some at) (hour-text at)) (none (str "-"))))`, where `hour-text` reads `:hour`. Another calls `(shown none)` and gets L0407, because `shown` is now generic over the struct. The line is `(type shown (fn ((option clock)) string))`, in the first module.

For the open field reads, a script read the fields that each function reads directly on a parameter, and looked for structs that hold all of them in the module and everything it imports, direct or not.

| | Kogworks | rmap |
| --- | --- | --- |
| One struct fits, and it is today's type | 33 | 48 |
| One struct fits, and it is another type | 0 | 0 |
| Several structs fit | 8 | 32 |
| No struct in reach fits | 8 | 15 |
| No direct read on a parameter | 8 | 27 |

The script counted the functions of the row "field that holds a function" too, so Kogworks adds up to 57. An error could show one line for 81 of the 179 functions, and a short list for 40 more. It must offer the line as help and not apply it: an earlier prototype that picked the only struct in reach by itself gave 28 errors in Kogworks and 46 in rmap.

**A pasted line does not always work today.** With a caller `(filter (iter plants) tall?)`, `(type tall? (fn ((ref plant)) bool))` gives L0401 on main, because the inferred type accepts `(ref (ref plant))` and the written one does not. This is rm-0dde.

## Modules to check after an edit

The edit is inside one function and keeps its type. The import graph has no cycle.

| | Kogworks | rmap |
| --- | --- | --- |
| Modules checked today, with the library's | 763 | 795 |
| Modules checked under the rule | 1 | 1 |
| Modules that import the edited one: median, mean, most | 2, 4.8, 106 | 2, 6.8, 243 |
| The same through other imports: median, mean, most | 15, 46.0, 429 | 37, 78.6, 631 |

These counts come from the import graph, not from an incremental checker. The answer of 1 holds only if the module's interface is unchanged. The interface holds more than types: whether a struct is `copy`, and what a result borrows. An edit that changes the interface reaches at most the last row.

## What the rule can save

- **In one `knave check`:** the three later runs. In the prototype with both fixes they took about half of the time that is left: 2.8 of 5.7 s stay for Kogworks, and 4.1 of 8.6 s for rmap. This is an estimate from the first run's timers, not a measurement of a checker that works module by module.
- **In parallel:** the longest chain of imports holds 227 of 4,217 definitions in Kogworks and 357 of 5,101 in rmap. The graph therefore allows more parallel work than the machine has threads. No prototype ran in parallel.
- **In a long-lived process,** such as an interpreter session or a watch mode: the check of one module after most edits, in place of the whole program. rm-104b left the re-check session out of `knave check` until such a process is proposed.

## Proposed build items

1. **A check run starts from the facts of the run before it.** Covers defect 1.
2. **The first round declares a `has` trait for each field that two structs share.** Covers defect 2.

Defect 3 is rm-bbfc.
