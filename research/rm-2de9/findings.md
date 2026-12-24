# Blocking findings, sorted

`known-limit` and `translate-rust` leave a finding as a follow-up only in the class "raw borrow or lifetime error". `fix-first` leaves none.

| Item | Review | Finding starts with | Class |
| --- | --- | --- | --- |
| rm-f3cc | 1925 | The rewritten `knave doc L0512` text gives a false reason for closures that still get L0512. It says `This clo | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 1925 | The item says L0512 `stays only for a result that can borrow a capture as well as a parameter, and for an opaq | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 1925 | `AGENTS.md` says `A type that carries behavior keeps its fields private.` The new `HelperGenerics` has the met | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 1951 | Regression: a program that runs on `main` now fails with rustc's E0597. `CaptureReach::result_may_borrow_a_cap | a program that runs on main breaks |
| rm-f3cc | 1951 | Regression: a program that runs on `main` is now refused with a false `L0518` or `L0519`. For an opaque result | a program that runs on main breaks |
| rm-f3cc | 1961 | Regression against ruling rm-0382: a program that runs on `main` now fails with rustc's E0521 or E0597. A stor | a program that runs on main breaks |
| rm-f3cc | 1961 | Regression against ruling rm-0382: a program that runs on `main` is refused with a false `L0518`. For an opaqu | a program that runs on main breaks |
| rm-f3cc | 1987 | Regression against ruling rm-0382: programs that run on `main` now fail with rustc's E0308 or E0599. A closure | a program that runs on main breaks |
| rm-f3cc | 1987 | Regression against ruling rm-0382: a program that runs on `main` now fails with rustc's E0308 when a tied clos | a program that runs on main breaks |
| rm-f3cc | 2007 | Regression against rulings rm-0382 and rm-7ce0: `push!` onto a vector does not count as a meeting of two value | a program that runs on main breaks |
| rm-f3cc | 2010 | Regression against rulings rm-0382, rm-9918 and rm-7ce0: a closure whose body turns its parameter's borrow int | a program that runs on main breaks |
| rm-f3cc | 2010 | The CI job `emitted lints` fails on this head (run 51226883616), and the cause is this new fixture. Clippy rep | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2047 | The pull request commits a pending snapshot draft. It is not on `main`, and it came in with the merge commit a | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2047 | The `knave doc L0512` text says a closure is an exception `in each of these cases` and lists them, but the lis | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | Correctness bug: `ClosureUses::returned_by` recognizes a returned closure only when the function body's own ta | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2069 | This adds a second `MentionedGenerics` to the `types` stage. `src/types/generalization/mentioned_generics.rs`  | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | `BoundClosures::results` is a copy of `TypedControl::results` in `src/types/walk.rs`, which is public and retu | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | `OpaqueTypes::appear_in` duplicates `TyingFunctions::mentions_an_opaque_type` in `src/ownership/closure_argume | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | The search for the names that a `local` binds to a closure literal is written four times: in `mixing_lifetimes | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | `returned_positions` builds a whole `DefinitionTable::of(self.program)` each time it meets a call that gives a | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | `DefinitionBorrows` carries behavior, `elided_parameters`, and has six `pub` fields that `ShortBorrows`, `Clos | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | `RegionRecord` now has two purposes. It records the regions of parameters, and it also decides which closures  | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | `CaptureReach` answers two questions under the name of one. `tracing_parameter` removes a parameter from `owne | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2069 | `AGENTS.md` says to put each concept in its own file, except a helper type that no other file names. `TiedSign | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2084 | Correctness bug, what is left of finding 1 of the review of 7aef38f: `ClosureUses::returned` follows the tail  | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2084 | The new signature of `TypedExpr::mentions_local` takes a predicate, so each caller that seeks one local now wr | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2084 | What is left of finding 9 of the review of 7aef38f: `TracedSource::parameter_of` does not trace the parameter  | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2092 | Regression against rulings rm-0382 and rm-7ce0: a program that runs on `main` fails here with rustc's raw E027 | a program that runs on main breaks |
| rm-f3cc | 2103 | Regression against rulings rm-0382 and rm-7ce0: programs that run on `main` are refused here with a false `L05 | a program that runs on main breaks |
| rm-f3cc | 2110 | Regression against rulings rm-0382 and rm-4dcc: programs that run on `main` are still refused with a false `L0 | a program that runs on main breaks |
| rm-f3cc | 2115 | Regression against rulings rm-0382 and rm-4dcc: programs that run on `main` are refused with a false `L0510`,  | a program that runs on main breaks |
| rm-f3cc | 2115 | The CI job `lint` fails on this head, in the step `Lint` (job 158690711274). `cargo clippy -p knave --lib -- - | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2124 | Correctness bug: the verdict on a local that is part of a cycle depends on the order in which the search meets | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2124 | Correctness bug: the time of the search is exponential in the depth of nested calls, so a short program can co | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2124 | `AGENTS.md` says to put each concept in its own file, except a helper type that no other file names. The new c | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2124 | `AGENTS.md` says that a type that carries behavior keeps its fields private. `SoughtBorrow` carries seven meth | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2124 | `lent_field` repeats `borrowed`. Both compute the borrow inside one layer, start a list, push a certain `Found | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2148 | The CI job `lint` fails on this head in the step `Design rules` (job 158878775845), and `cargo xtask design-ru | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2157 | Regression against rulings rm-0382 and rm-4dcc: programs that run on `main` are refused here with a false `L05 | a program that runs on main breaks |
| rm-f3cc | 2168 | Correctness bug: commit 5c8f132a2 counts every argument of a trait method call as only a possible lender, so a | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2178 | CI fails on this head: the `cargo (ubuntu-latest)` job of run 51461492715 stops in the step `Check coverage` w | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2178 | Ruling rm-3457 is not met for a trait method whose result is a struct or an enum that holds a borrow. The ruli | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2178 | The new rule for a parameter whose borrows share one lifetime misses a lifetime that the signature writes. `do | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2178 | A part whose every possible source is short does not get the new form when the signature writes two lifetimes. | a false Knave error, and main does not run it either |
| rm-f3cc | 2179 | Finding 1821 of review 2178 is not fixed on this head, as ruling rm-8ad5 says, and ruling rm-3457 is still not | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2179 | Finding 1822 of review 2178 is not fixed on this head, as ruling rm-8ad5 says. `ties_its_borrows_to_one_lifeti | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2179 | Finding 1823 of review 2178 is not fixed on this head, as ruling rm-8ad5 says. A parameter that ties only in p | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2179 | Ruling rm-6a17 is not met: it says that each program that `main` reports with a Knave diagnostic runs or keeps | raw borrow or lifetime error, and main does not run it either |
| rm-f3cc | 2228 | `AGENTS.md` says to put each concept in its own file, except a helper type that no other file names. `SharingP | code, text, tests, CI, compile time or a diagnostic |
| rm-f3cc | 2228 | The new code states again which positions of a signature share the lifetime of the result, where `AGENTS.md` s | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1761 | `explain_named_function` explains the first parameter that has a literal default, not the parameter whose type | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1761 | The call that `FunctionAlias` builds carries the span of the function's name, so a type problem of the call's  | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1761 | Two behavior changes that the pull request description claims have no test, against the rule of `AGENTS.md` th | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1767 | A `def` that names a second `def` of a function is not made a function when it sits in a recursive cycle and i | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1770 | `named_function` recognizes a `def` that names a function by `callee.span == self.value.span`. Every form of a | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1772 | A `def` that names a function is not inferred as the `defn` that makes the same call, against ruling rm-3632,  | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1772 | `ResultExplanation::removed_from` undoes work that an earlier step did. Unification adds the result note and h | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1772 | `PreparedFunctionValue::finish_definition` calls `finish`, then reopens the lambda with `if let` and `Rc::make | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1772 | `infer_member` builds a `FunctionValueWrapper` on `self.bindings` and a `FunctionAlias` on `self.unifier` inli | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1772 | "Its parameters take the names of the function's" is false for a function of the prelude. `(def size len)` emi | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1778 | Regression: a signature that lends a `ref` to a function that changes its argument now reaches rustc, where th | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1778 | Regression of a diagnostic: `type_with` replaces only an L0401 of the built call by the mismatch of the functi | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1785 | Regression, against ruling rm-3632: a `def` of a function whose parameter is written as `mut` or `ref` refuses | a program that runs on main breaks |
| rm-b0f4 | 1790 | `cargo xtask file-sizes` fails on this head: `src/types/checker.rs has 1082 production lines, over the limit o | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1797 | A `def` that names a function now refuses valid programs whose signature takes a `fn-once` or `fn-mut` closure | a program that runs on main breaks |
| rm-b0f4 | 1801 | Regression against the reason of ruling rm-07a6: a valid program that runs today is refused when the named fun | a program that runs on main breaks |
| rm-b0f4 | 1801 | Regression to a relayed rustc error, with no ruling: `(defn wrap (value) (some value))`, `(type wrap-mut (fn ( | a program that runs on main breaks |
| rm-b0f4 | 1801 | Ruling rm-07a6 is not met for a closure that a `rust` template stores, and docs/language.md is false about it. | a false Knave error, and main does not run it either |
| rm-b0f4 | 1801 | `HeldClosureKinds::kind_of` picks the kind of a held closure by comparing parameter and result types, so an un | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1805 | A parameter that is called and then passed to a function that never calls it is inferred as `Fn`, so a valid p | a false Knave error, and main does not run it either |
| rm-b0f4 | 1805 | The kinds of a closure bound by `local` do not follow the rules that this pull request states, so ruling rm-3c | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1820 | Regression to a relayed rustc error on valid `defn` programs, against ruling rm-20cd: a parameter that is call | a program that runs on main breaks |
| rm-b0f4 | 1824 | A second in-place call of an `FnOnce` closure in a `pair` relays rustc's E0382, where main reports a Knave err | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1833 | A second call of an `FnOnce` closure that a `let` takes out of a `pair` relays rustc's E0382, where main repor | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1833 | A `let` that takes a holder of a capturing closure out of another holder writes a `fn` pointer type, so a vali | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1838 | Regression: a program that ran on the base now relays rustc's E0308, because a `let` writes `_` for a function | a program that runs on main breaks |
| rm-b0f4 | 1849 | Regression: programs that put a `def` that names a function where a second function follows ran on the base an | a program that runs on main breaks |
| rm-b0f4 | 1902 | Regression, against ruling rm-8973: a `vec` whose first element is a `def` that names a function, and whose la | a program that runs on main breaks |
| rm-b0f4 | 1902 | Regression in plain `defn` programs and in the `def` form: a function whose parameter is inferred as borrowed  | a program that runs on main breaks |
| rm-b0f4 | 1902 | The cast that the head writes for a shared slot is refused by rustc with E0605, `non-primitive cast`, in two s | another raw rustc error, and main does not run it either |
| rm-b0f4 | 1917 | Regression: a `def` that names a prelude template or a constructor, called with a plain named function, ran on | a program that runs on main breaks |
| rm-b0f4 | 1941 | Regression, against ruling rm-64c4: a `def` that names a prelude template whose callback gives a function ran  | a program that runs on main breaks |
| rm-b0f4 | 1941 | The CI job `emitted lints` fails on this head (run 51160772611): `clippy warns on the emitted Rust of 2 emit f | code, text, tests, CI, compile time or a diagnostic |
| rm-b0f4 | 1941 | The new rule of `Shared function slots`, and ruling rm-64c4, are not met for a `def` that names an enum constr | another raw rustc error, and main does not run it either |
| rm-995e | 2011 | A valid reader over a field that is not Copy is refused with a false L0401 whenever its result or another para | a false Knave error, and main does not run it either |
| rm-995e | 2011 | The note of a failed copy can name the wrong field. When the problem's span does not contain a read, `read_wit | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2011 | One mistake in a reader is reported three times. `(defn f (x) (println (:name x)) (+ (:age x) "s"))` over `(us | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2011 | Ruling rm-3fe9 settles a choice that is the owner's. Accepted RFC 0077, rule 2.12, says a reader that returns  | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2087 | An L0501 page loses its cause when the function that takes the value is a copy. `raise` gives each copy's para | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2087 | A bad call of a copied reader adds a false L0407 when a generic caller also passes structs to that reader. `(d | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2087 | Two sentences that this pull request adds do not match the compiler. (1) "A form that is an error for every st | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2101 | A copy ties a stored borrow to the borrow of the struct, so a valid program is refused. Accepted RFC 0077, sec | a false Knave error, and main does not run it either |
| rm-995e | 2101 | An error that rustc reports inside a copied function is printed once per copy, with the same code, text and sp | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2101 | The bullet on errors inside the copies is still false for ownership errors. It says that each error carries "a | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2140 | A valid reader is refused with a false L0510 when it binds a nested field to a local or a match arm and return | a false Knave error, and main does not run it either |
| rm-995e | 2175 | A reader that passes one struct parameter in the place of another in a tail call to itself passes `knave check | raw borrow or lifetime error, and main does not run it either |
| rm-995e | 2184 | One mistake in a copied reader also reports a false L0407 in every generic caller that uses the reader's resul | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2189 | `knave check` takes time that grows about 8 times with each level of calls when a copied reader's callers call | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2210 | An open type argument at one reader reports false L0407 errors at another reader that is valid, and can report | code, text, tests, CI, compile time or a diagnostic |
| rm-995e | 2227 | A valid copied reader is refused with a false L0407 when one of its structs gets its type argument from a fiel | a false Knave error, and main does not run it either |
| rm-4fd9 | 1991 | `check` now refuses valid programs that write two separate lifetimes. `nest_in` treats every borrow of a value | a program that runs on main breaks |
| rm-4fd9 | 1991 | A `map` callback that returns its item through a call of a local closure loses the source's loan, so errors th | raw borrow or lifetime error, and main does not run it either |
| rm-4fd9 | 2001 | `check` still refuses valid programs that write separate lifetimes, when the same type also writes one repeate | a program that runs on main breaks |
| rm-4fd9 | 2001 | A `map` callback that copies a stored borrow out of its item through a local closure loses the source's loan,  | raw borrow or lifetime error, and main does not run it either |
| rm-4fd9 | 2030 | `check` now refuses valid programs that copy items out of a temporary collection with `copied`. The loan of th | a program that runs on main breaks |
| rm-4fd9 | 2030 | `check` now refuses valid programs that replace, with `assoc`, the only field that borrows a temporary. The `T | a program that runs on main breaks |
| rm-4fd9 | 2041 | A debug build of the compiler panics on valid programs: `the emitter reads a region the ownership stage did no | a program that runs on main breaks |
| rm-4fd9 | 2041 | A `map` callback that returns a borrow of a captured local now leaves the error to rustc, where `check` report | raw borrow or lifetime error, and main does not run it either |
| rm-4fd9 | 2090 | `check` now refuses valid programs that pass a temporary collection where an iterator of its copied items is e | a program that runs on main breaks |
| rm-4fd9 | 2090 | `knave check` time now grows exponentially with the length of a chain of iterator steps in one expression. `La | code, text, tests, CI, compile time or a diagnostic |
| rm-4fd9 | 2138 | `check` now refuses valid programs that read one part of a temporary pair or map, when only the other part bor | a program that runs on main breaks |
| rm-4fd9 | 2138 | `check` now refuses valid programs whose `map` callback reads one part of each pair, when only the other part  | a program that runs on main breaks |
| rm-4fd9 | 2195 | `check` now refuses valid programs that map a vector of borrows to values that hold none of them, when a `map` | a program that runs on main breaks |
| rm-4fd9 | 2209 | Programs that `main` correctly refuses with L0510 now pass `check` and reach rustc. This breaks the bar of rul | raw borrow or lifetime error, and main does not run it either |
| rm-4fd9 | 2255 | Programs that `main` refuses with L0510 now pass `check` and reach rustc (E0515), when a named collection stor | raw borrow or lifetime error, and main does not run it either |
| rm-5f0d | 2072 | Correctness: `of_inline_call` maps arguments to the result by comparing instantiated types (`result == self.pa | another raw rustc error, and main does not run it either |
| rm-5f0d | 2072 | Correctness: the catch-all arm of `of_existing` gives `Unknown` to a `try`, so a capturing closure that `try`  | another raw rustc error, and main does not run it either |
| rm-5f0d | 2072 | `ClosureHold` is stored as the index of a `Type::Var` inside an ordinary `Type`, and `marked` decodes it with  | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2072 | `DeclaredHolders::enum_case` duplicates `EnumCases` in `src/types/enum_cases.rs`, which already resolves a var | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2072 | The pull request adds a second search for which closure parameter is passed to which parameter. `CarriedSearch | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2072 | `ClosureValues`, `CarriedSearch` (`carried_search.rs`) and `ClosureUses` (`closure_uses.rs`) carry behavior an | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2086 | Regression: a program with a `local` closure that renames its function parameter runs on main and is refused o | a program that runs on main breaks |
| rm-5f0d | 2086 | Regression: a `local` closure that stores or chooses its function parameter inside a callback that is called m | a program that runs on main breaks |
| rm-5f0d | 2086 | The list of breaks in the description is incomplete. Probe: `(defn ignore (f) 1) (defn both-ways (c f) (if c ( | a program that runs on main breaks |
| rm-5f0d | 2086 | The `front-end instruction counts` job fails on this head (CI run 51295265086), and no accepted decision cover | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2100 | Regression: a function that calls its parameter from two closures and also passes it to something that never c | a program that runs on main breaks |
| rm-5f0d | 2100 | Regression: the same rise to `FnMut` reaches the callers of such a function. With `(defn ignore (f) 1) (defn b | a program that runs on main breaks |
| rm-5f0d | 2100 | Regression: a closure that passes a captured parameter to a `local` closure is not emitted as `mut` when the p | a program that runs on main breaks |
| rm-5f0d | 2100 | The description is not true for the breaks above, so the comparison with main does not hold. `Behavior changes | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2111 | Regression: a closure that calls a captured parameter and also passes it to a `local` closure runs on main and | a program that runs on main breaks |
| rm-5f0d | 2111 | Regression: a function that calls itself again through a `local` closure runs on main and is refused on this h | a program that runs on main breaks |
| rm-5f0d | 2111 | The comparison with main misses the shapes of the two findings above, so criterion 5886 fails: programs that r | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2150 | Regression: a closure that returns a parameter with no written type runs on main when `match` or `try` takes i | a program that runs on main breaks |
| rm-5f0d | 2150 | The comparison with main misses the shape of the finding above, so criterion 5886 fails. `Behavior changes` sa | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2164 | Regression: a closure that matches on a captured value and takes nothing out of it runs on main when `match`,  | a program that runs on main breaks |
| rm-5f0d | 2164 | Regression: a closure that returns a captured value of a type written in Rust runs on main when it is taken ou | a program that runs on main breaks |
| rm-5f0d | 2164 | The comparison with main misses the shapes of the two findings above, so criterion 5886 fails: these programs  | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2183 | Regression: a closure that matches a captured holder of a closure and binds an owned text beside that closure  | a program that runs on main breaks |
| rm-5f0d | 2183 | The same cause removes a correct knave diagnostic, against ruling rm-b540 (a `match` moves the value when a pa | another raw rustc error, and main does not run it either |
| rm-5f0d | 2183 | The comparison with main misses the shape of the first finding, so criterion 5886 fails: these programs run on | code, text, tests, CI, compile time or a diagnostic |
| rm-5f0d | 2217 | Correctness: the catch-all arm of `HeldValues::raise_from_inner` drops the closure kinds of an `Assoc` value,  | another raw rustc error, and main does not run it either |
| rm-5f0d | 2238 | Regression: a function that recurs through a `local` closure, and gives that closure a callback that calls its | a program that runs on main breaks |
| rm-5f0d | 2238 | Criterion 5886 fails: the description says that one kind of program ran on main and is refused here, a closure | code, text, tests, CI, compile time or a diagnostic |
