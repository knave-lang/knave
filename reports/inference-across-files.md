# Models from other languages for inference across files and a fast development mode

Roadmap item rm-40a6. Sources read on 2026-12-23. Knave results come from main `6caac91dc`, and from the prototype of rm-4345 on `b5f1730a3`.

## Result

**Compare three models when item rm-9857 asks the question again:**

1. **Each module settles its own types, and a function stays generic when its body allows it.** OCaml and Haskell hold the module part of this rule. It is the only new rule with a measured cost in Knave.
2. **Each definition settles its own types.** Gleam infers this way, and so does Haskell for functions. The file that holds a function then never matters. Its cost in written types is not measured.
3. **Callers settle types, as today, with the two speed fixes.** The owner chose this for now in decision rm-b867, and postponed the question.

**The order of 1 and 2 depends on one number that nobody has:** how many functions need a written type when a call in the same file no longer settles them. If it is close to the 61 of Kogworks under model 1, model 2 is better, because it has one rule fewer.

**The development mode needs no new model.** RFC 0063 already has the one that OCaml, GHCi and Crystal use: one checker, then an interpreter or a compiler. Two lessons from other languages apply to it:

- Every fast re-check found here keeps state between edits, on disk or in a process that stays open. Knave forbids the disk. So a rule about types makes a re-check fast only inside a process that stays open, and only the prompt is one today.
- Roc built an interpreter that ran before generic code became concrete, and its team reported that this moved much type work to run time. Its interpreter now runs after that step.

rm-b867 was decided after this item was written. This report raises no new decision, and rm-9857 already waits for it.

## One example under each model

`garden.knv` holds two functions, and `main.knv` calls one.

```lisp
; garden.knv
(export garden ->garden double names-of)
(defstruct garden :names (vec string))

(defn double (n) (* n 2))
(defn names-of (place) (vec (ref (:names place))))
```

```lisp
; main.knv
(use garden double)
(defn main ()
  (println (double (the u8 4))))
```

| Model | Type of `double` | `(double (the u8 4))` | A second file calls `(double (the i32 5))` | Type of `names-of` |
| --- | --- | --- | --- | --- |
| Callers settle types (today) | `(fn (u8) u8)` | runs | `L0401`, in a file that nobody edited | `(fn ((ref garden)) (vec (ref (vec str))))` |
| Module, stays generic | `(where ((a number)) (fn (a) a))` | runs | runs | error in `garden.knv`: write its type |
| Module, numbers default | `(fn (int) int)` | `L0401` in `main.knv` | `L0401` there too | error in `garden.knv`: write its type |
| Definition, stays generic | `(where ((a number)) (fn (a) a))` | runs | runs | error in `garden.knv`: write its type |
| Written at the edge | none until written | not reached | not reached | error in `garden.knv`: write its type |
| Each call has its own copy | one for each call | runs | runs | one for each struct passed |

The first row, and the types of rows 2 and 3, are output of the compiler and the prototype. The other cells follow from each rule.

**Today, a new call breaks a file that did not change.** `other.knv` exports the function `shown`, quoted below. A program that calls only `shown` checks. Add `(println (double (the u8 4)))` to `main.knv`, and the error lands in `other.knv`:

```text
error[L0401]: mismatched types
 --> other.knv:5:24
  |
5 | (defn shown () (double (the i32 5)))
  |                        ^^^^^^^^^^^ expected `int`, found `i32`
  |
  = note: `n` defaulted to `int`, because `double` is called with `i32` and with `u8`
  = help: give `double` one parameter type with a `type` signature, such as `(type double (fn (i32) i32))`, and pass that type at every call
```

**When numbers default,** the error is in the caller. This is main's output when `double` has the written type `(fn (int) int)`:

```text
error[L0401]: mismatched types
 --> main.knv:4:20
  |
4 |   (println (double (the u8 4))))
  |                    ^^^^^^^^^^ expected `int`, found `u8`
```

**When `names-of` needs a written type,** no message exists yet. The prototype only records that the type of `:names` stays open. This text is a proposal:

```text
error: the type of `:names` stays open
 --> garden.knv
  = help: write the type of `names-of`: `(type names-of (fn ((ref garden)) (vec (ref (vec string)))))`
```

With that line, main accepts the program.

**A module rule makes the file matter.** Put `double` and its `u8` call in one file, and the prototype gives `(fn (u8) u8)` under both module variants. Move `double` to another file, and it becomes generic, or `int`. A definition rule has no such difference.

**A mistake looks the same in every inferred model.** `(double "4")` is `L0401` at the argument, "expected an integer, found `str`", today and under each rule that types `double` first. When each call has its own copy, the error can land inside `double` instead. Crystal shows this below.

## What each language does

"Inference" marks a conclusion of this report that no source states. "Not confirmed" marks a question that no primary source answered.

### Group 1: inference across the whole program

**Crystal**

- **Who decides:** the callers. A method [is instantiated for each combination of argument types](https://crystal-lang.org/reference/latest/syntax_and_semantics/type_restrictions.html). Instance variables were once inferred from the whole program. Since [0.16.0](https://github.com/crystal-lang/crystal/releases/tag/0.16.0) they need a type, written or found by syntactic rules.
- **Where an error shows:** at the call, with a second location inside the method: ["instantiating 'add(Bool, Bool)'", then "undefined method '+' for Bool"](https://crystal-lang.org/reference/latest/syntax_and_semantics/type_restrictions.html).
- **What an edit checks:** [everything, from scratch, each time](https://dev.to/asterite/incremental-compilation-for-crystal-part-1-414k) (2023).
- **Development mode:** `crystal i` runs [the same semantic analysis, then bytecode in place of LLVM](https://crystal-lang.org/2021/12/29/crystal-i/) (2021).
- **Agreement:** one front end. The team wrote that the two modes [might differ in some aspects, and that it wants few differences](https://crystal-lang.org/2021/12/29/crystal-i/). The [list of missing parts](https://github.com/crystal-lang/crystal/issues/11555) is still open.
- **Problem:** the creator calls [slow compile times](https://dev.to/asterite/incremental-compilation-for-crystal-part-1-414k) the only thing that holds the language back a bit. In 2015 [40,000 lines took 10 s and 940 MB](https://crystal-lang.org/2015/12/24/the-future-of-crystal/). A trial of reuse by file failed because [the standard library's `io.cr` came to depend on the user's file](https://dev.to/asterite/incremental-compilation-for-crystal-part-1-414k), through a call with the user's type. The interpreter's gain is limited too: it starts programs [50 to 75% faster, depending on the time of the shared analysis](https://crystal-lang.org/2021/12/29/crystal-i/).

**Flow before types-first**

- **Who decides:** the file, with [partial annotations at its edge and the rest inferred](https://medium.com/flow-type/types-first-a-scalable-new-architecture-for-flow-3d8c7ba1d4eb). Files in an import cycle were checked together.
- **Where an error shows:** often [in a later file, far from the cause](https://docs.w3cub.com/flow/lang/types-first).
- **What an edit checks:** the file, the files that depend on it, and [the code of its dependencies](https://medium.com/flow-type/types-first-a-scalable-new-architecture-for-flow-3d8c7ba1d4eb).
- **Development mode and agreement:** Flow only checks types, so the question does not apply.
- **Problem:** the authors name memory peaks, little parallel work, and [a blank line that made other files check again](https://medium.com/flow-type/types-first-a-scalable-new-architecture-for-flow-3d8c7ba1d4eb). In 2021 they also named ["action-at-a-distance"](https://medium.com/flow-type/introducing-local-type-inference-for-flow-6af65b7830aa): a harmless change in one place gives an error in another.

### Group 2: types fixed at the module's edge, by inference

**OCaml**

- **Who decides:** the file. Without a written `.mli`, the compiled interface [exports everything the file defines](https://ocaml.org/manual/comp.html), with inferred types. A type that the file leaves open is an error, because [other files could settle it in incompatible ways](https://ocaml.org/manual/polymorphism.html).
- **Where an error shows:** an open type is reported [in the file that defines it](https://ocaml.org/manual/polymorphism.html), and the help is one written type. A wrong use shows in the caller (inference).
- **What an edit checks:** in native code, [every file that depends on the changed one may compile again](https://ocaml.org/manual/comp.html), because of optimization across modules. `-opaque` turns that off for faster feedback.
- **Development mode:** bytecode, or the prompt.
- **Agreement:** the manual says that the same source [should run identically](https://ocaml.org/manual/native.html), and [lists each known difference](https://ocaml.org/manual/native.html): signals, fused multiply-add, removed dead code, and stack overflow before 4.10.
- **Problem:** native optimization works against fast rebuilds, as `-opaque` shows.

**Haskell, with GHC and GHCi**

- **Who decides:** the module. The Haskell 2010 report says that types ["must be determined by that module alone, and not by any modules that import it"](https://www.haskell.org/onlinereport/haskell2010/haskellch4.html). Inside the module, inference goes [group by group, in dependency order](https://www.haskell.org/onlinereport/haskell2010/haskellch4.html), so a function with parameters is generic at its definition. A value with no parameters that stays open takes a default at the end of the module.
- **Where an error shows:** in the importer, when a default does not suit it. The report [gives this case](https://www.haskell.org/onlinereport/haskell2010/haskellch4.html), and its answer is a signature in the first module.
- **What an edit checks:** the modules that used a declaration whose [fingerprint changed](https://downloads.haskell.org/ghc/latest/docs/users_guide/separate_compilation.html). The fingerprints are on disk.
- **Development mode:** GHCi runs bytecode. Compiled code is [about 10 times faster and takes about twice as long to produce](https://downloads.haskell.org/ghc/latest/docs/users_guide/ghci.html), and the two can be mixed.
- **Agreement:** one front end, but not one set of rules. The prompt has [wider defaults](https://downloads.haskell.org/ghc/latest/docs/users_guide/ghci.html), turns off [the monomorphism restriction](https://downloads.haskell.org/ghc/latest/docs/users_guide/exts/monomorphism.html), and [ignores a module's own `default` line](https://downloads.haskell.org/ghc/latest/docs/users_guide/bugs.html), which the manual lists as a bug.
- **Problem:** the same, and an interface that holds inlined code: a change of [a function that another module inlines](https://downloads.haskell.org/ghc/latest/docs/users_guide/separate_compilation.html) reaches its importers.

**F#**

- **Who decides:** the file. At its end, [open types take their defaults, and what stays open is an error](https://fsharp.github.io/fslang-spec/program-structure-and-execution/). A number makes a function concrete: [`let f a b = a + b + 100` takes `int`](https://learn.microsoft.com/en-us/dotnet/fsharp/language-reference/type-inference).
- **Where an error shows:** an open value is reported [when its own file ends](https://fsharp.github.io/fslang-spec/program-structure-and-execution/).
- **What an edit checks:** not confirmed. A build [checked each file in order](https://devblogs.microsoft.com/dotnet/a-new-fsharp-compiler-feature-graphbased-typechecking/) until a graph of files let some run in parallel (2023).
- **Development mode:** F# Interactive [compiles the code and runs it](https://learn.microsoft.com/en-us/dotnet/fsharp/tools/fsharp-interactive/).
- **Agreement:** one compiler, but a program can see its mode through [the symbols `INTERACTIVE` and `COMPILED`](https://learn.microsoft.com/en-us/dotnet/fsharp/tools/fsharp-interactive/).
- **Problem:** the user keeps files in order. Signature files speed up the check, but the author of the graph work calls them [double bookkeeping](https://devblogs.microsoft.com/dotnet/a-new-fsharp-compiler-feature-graphbased-typechecking/).

**Elm**

- **Who decides:** the module. The compiler [infers the types into and out of every function](https://guide.elm-lang.org/types/), and writes an interface for each module.
- **Where an error shows:** [at the call that passes the wrong record](https://guide.elm-lang.org/types/), with the likely spelling.
- **What an edit checks:** the module, then its importers only if [the new interface differs from the one on disk](https://github.com/elm/compiler/blob/master/builder/src/Build.hs).
- **Development mode:** the same compiler. [`--optimize`](https://guide.elm-lang.org/optimization/asset_size.html) shortens field names for release.
- **Agreement:** not confirmed.
- **Problem:** not confirmed from a primary source.

**Gleam**

- **Who decides:** the definition. The compiler infers [definitions that depend on no other first, then those that depend on them](https://github.com/gleam-lang/gleam/blob/main/compiler-core/src/analyse.rs).
- **Where an error shows:** in the caller for a wrong use (inference).
- **What an edit checks:** the module and [every module that depends on it, direct or not](https://github.com/gleam-lang/gleam/blob/main/compiler-core/src/build/package_loader.rs). The code marks each dependent as changed without comparing interfaces.
- **Development mode and agreement:** no separate mode found. It compiles to [Erlang or JavaScript](https://gleam.run/frequently-asked-questions/).
- **Problem:** none confirmed. The team asks users to [annotate every module function](https://gleam.run/documentation/conventions-patterns-and-anti-patterns/) all the same.

### Group 3: types written at the edge

**Rust, with rustc**

- **Who decides:** the author. Parameter types are required, as [a deliberate decision](https://doc.rust-lang.org/book/ch03-03-how-functions-work.html) that gives better errors and few annotations elsewhere.
- **Where an error shows:** a missing type is [`E0121`, at the signature](https://doc.rust-lang.org/error_codes/E0121.html). A wrong use shows at the call (inference).
- **What an edit checks:** the [queries whose inputs changed](https://rustc-dev-guide.rust-lang.org/queries/incremental-compilation.html), with results saved on disk.
- **Development mode:** the same compiler with the `dev` profile.
- **Agreement:** one compiler, but a profile can change behavior: [`overflow-checks`](https://doc.rust-lang.org/cargo/reference/profiles.html) decides whether an overflow panics.
- **Problem:** Roc's author, whose first compiler was in Rust, reports [several seconds to build a single test](https://gist.github.com/rtfeldman/77fb430ee57b42f5f2ca973a3992532f), and code split into crates for build speed rather than for sense (2025).

**Swift**

- **Who decides:** the author. The grammar [requires a type on each parameter](https://github.com/swiftlang/swift-book/blob/main/TSPL.docc/ReferenceManual/Declarations.md), and inference works on [one expression or statement](https://github.com/swiftlang/swift-book/blob/main/TSPL.docc/ReferenceManual/Types.md).
- **Where an error shows:** in the statement (inference).
- **What an edit checks:** the file, and each file that [uses a name the file provides](https://github.com/swiftlang/swift/blob/main/docs/DependencyAnalysis.md).
- **Development mode:** the same compiler [without optimization, one process per file or batch](https://github.com/swiftlang/swift/blob/main/docs/CompilerPerformance.md).
- **Agreement:** one compiler. The type work [does not vary between optimization modes](https://github.com/swiftlang/swift/blob/main/docs/CompilerPerformance.md).
- **Problem:** the compiler's own documentation says that the record of dependencies is approximate, so [more files compile again than should](https://github.com/swiftlang/swift/blob/main/docs/CompilerPerformance.md).

**TypeScript with `isolatedDeclarations`**

- **Who decides:** the author, for [each export whose type is not plain from the text](https://www.typescriptlang.org/docs/handbook/release-notes/typescript-5-5.html). Without the option, TypeScript infers across files.
- **Where an error shows:** [at the export](https://www.typescriptlang.org/docs/handbook/release-notes/typescript-5-5.html), with a quick fix that writes the type.
- **What an edit checks:** the option's purpose is that [each file's declarations need no other file](https://www.typescriptlang.org/docs/handbook/release-notes/typescript-5-5.html), so projects can be checked in parallel. What one edit checks again is not confirmed.
- **Development mode:** the types are removed and the JavaScript runs. By default the compiler [writes output even with errors](https://www.typescriptlang.org/tsconfig/noEmitOnError.html).
- **Agreement:** tools that see one file at a time cannot do everything, so [`isolatedModules`](https://www.typescriptlang.org/tsconfig/isolatedModules.html) refuses code that they would get wrong.
- **Problem:** the release notes themselves call the need to write these types [controversial](https://www.typescriptlang.org/docs/handbook/release-notes/typescript-5-5.html).

**Flow with types-first**

- **Who decides:** the author, at each export. Since 2021 the plan also covers [the parameters of every top-level function](https://medium.com/flow-type/introducing-local-type-inference-for-flow-6af65b7830aa), and [today's documentation requires it](https://flow.org/en/docs/lang/annotation-requirement/).
- **Where an error shows:** [in the file that was checked or a file it depends on](https://medium.com/flow-type/types-first-a-scalable-new-architecture-for-flow-3d8c7ba1d4eb), never in a later file.
- **What an edit checks:** the file, and [the files whose types depend on it](https://medium.com/flow-type/types-first-a-scalable-new-architecture-for-flow-3d8c7ba1d4eb), in parallel. Facebook reported checks about 6 times faster at the 90th percentile (2020).
- **Development mode and agreement:** the question does not apply.
- **Problem:** writing the types. The team shipped [a command that writes the inferred types into the source](https://medium.com/flow-type/types-first-a-scalable-new-architecture-for-flow-3d8c7ba1d4eb), and says that some still need a person.

### Group 4: checks on demand

**rust-analyzer, with salsa**

- **Who decides:** the author, as in Rust. That is what makes the model work: ["typing inside a function's body never invalidates global derived data"](https://rust-analyzer.github.io/book/contributing/architecture.html).
- **Where an error shows:** as in Rust.
- **What an edit checks:** the queries that read the edit, and it [stops where a result stays the same](https://rust-analyzer.github.io/blog/2023/07/24/durable-incrementality.html). All input is [in memory](https://rust-analyzer.github.io/book/contributing/architecture.html).
- **Development mode and agreement:** it runs no program.
- **Problem:** the author lists [extra complexity and slower performance](https://rust-analyzer.github.io/blog/2020/07/20/three-architectures-for-responsive-ide.html), because tracking takes time and memory. The same post says that such tools are fast because they [skip code, not because they are incremental](https://rust-analyzer.github.io/blog/2020/07/20/three-architectures-for-responsive-ide.html).

**Unison**

- **Who decides:** the definition. A signature is [optional](https://www.unison-lang.org/docs/language-reference/type-signatures/), and a definition's [hash fixes its content and everything it uses](https://www.unison-lang.org/docs/the-big-idea/).
- **Where an error shows:** in the dependents. An update [opens every one that no longer checks](https://www.unison-lang.org/docs/usage-topics/workflow-how-tos/update-code/) for the user to repair.
- **What an edit checks:** the new definition and its dependents. A checked definition [is never checked again](https://www.unison-lang.org/docs/the-big-idea/).
- **Development mode:** [an interpreter](https://www.unison-lang.org/docs/usage-topics/general-faqs/). `compile` writes [a file that Unison's own tool runs](https://www.unison-lang.org/docs/usage-topics/running-programs/). The state of a native compiler is not confirmed.
- **Agreement:** not confirmed.
- **Problem:** a larger change [opens indirect dependents too, up the chain of calls](https://www.unison-lang.org/docs/usage-topics/workflow-how-tos/update-code/). The code also lives in a database, and its cache is [part of that format](https://www.unison-lang.org/docs/the-big-idea/).

**Roc**

- **Who decides:** the code itself. Roc [infers the most general type](https://www.roc-lang.org/faq), so a caller has nothing to settle (inference).
- **Where an error shows:** not confirmed for a use in another module.
- **What an edit checks:** the module, and the modules that import it. The [release post](https://rtfeldman.com/roc-0.1.0) measures a changed root module against a changed import. The cache is on disk, and [import cycles are refused](https://github.com/roc-lang/roc/blob/main/docs/langref/modules.md) to keep it useful.
- **Development mode:** [`dev`](https://github.com/roc-lang/roc/blob/main/src/cli/cli_args.zig) is the default of `roc`: machine code without LLVM. An interpreter is a second choice.
- **Agreement:** the backends share every stage up to one low-level form, and a test runner needs [byte-identical output from each of them](https://github.com/roc-lang/roc/blob/main/src/eval/README.md).
- **Problem:** the plan of 2025 was to [replace the development backend with an interpreter](https://gist.github.com/rtfeldman/77fb430ee57b42f5f2ca973a3992532f) that skips the step that makes generic code concrete. In January 2026 a member of the team wrote that [supporting generic code took much type work at run time](https://roc-lang.github.io/zulip-export/stream/395097-compiler-development/topic/Interpreter.20performance.html), as much as the step it skipped. The interpreter now [runs after that step](https://github.com/roc-lang/roc/blob/main/src/eval/README.md).

**Zig**

- **Who decides:** the author, except for [`anytype` parameters](https://ziglang.org/documentation/master/#Function-Parameter-Type-Inference), which each call settles, and [inferred error sets](https://ziglang.org/documentation/master/#Inferred-Error-Sets).
- **Where an error shows:** in the unit that fails. Errors in code that [nothing refers to are ignored](https://mlugg.co.uk/posts/incremental-compilation-internals/).
- **What an edit checks:** the [changed declarations and what used their type or value](https://mlugg.co.uk/posts/incremental-compilation-internals/). Nothing can depend on a function's body.
- **Development mode:** Zig's own backend is [the default for debug builds on x86_64](https://ziglang.org/devlog/2025/). `--watch -fincremental` rebuilds a real program in [50 to 70 ms](https://mlugg.co.uk/posts/incremental-compilation-internals/) in a process that stays open (2026).
- **Agreement:** both backends run [the same behavior tests](https://ziglang.org/devlog/2025/).
- **Problem:** the author says that analysis is [the hardest part](https://mlugg.co.uk/posts/incremental-compilation-internals/), that the language changed to allow it, sometimes with controversy, and that it works well only on x86_64 Linux so far.

### Group 5: development and release modes with one front end

OCaml, GHCi and Roc are above.

**Dart**

- **Who decides:** the author. A type that is left out and that Dart cannot infer nearby [usually becomes `dynamic`](https://dart.dev/effective-dart/design), which turns checks off.
- **Where an error shows:** at the use, or [not at all with `dynamic`](https://dart.dev/effective-dart/design).
- **What an edit checks:** the [libraries that changed](https://github.com/dart-lang/sdk/blob/main/runtime/docs/README.md), in a front-end process that stays open.
- **Development mode:** a [JIT with hot reload, and AOT for release](https://dart.dev/overview).
- **Agreement:** both take [the same intermediate form](https://github.com/dart-lang/sdk/blob/main/runtime/docs/README.md) from one front end.
- **Problem:** hot reload [keeps old state](https://docs.flutter.dev/tools/hot-reload): a changed initializer of a global has no effect until a restart. Numbers [differ between native and web](https://dart.dev/resources/language/number-representation).

**Julia**

- **Who decides:** each call. The compiler [makes a version for the argument types used](https://docs.julialang.org/en/v1/manual/methods/). A function has no single type.
- **Where an error shows:** [at run time](https://docs.julialang.org/en/v1/manual/methods/), as a `MethodError`.
- **What an edit checks:** the compiled versions [that relied on the changed method](https://julialang.org/blog/2020/08/invalidations/).
- **Development mode and agreement:** there is one mode, a compiler that runs with the program.
- **Problem:** the wait for compilation. Loading some packages [discarded more than 10% of the compiled versions](https://julialang.org/blog/2020/08/invalidations/) (2020; the post says 1.6 improved this).

## What this shows

1. **No language here kept inference across the whole program without a price.** Crystal gave up part of it and is still slow. Flow gave it up for speed and for errors near their cause.
2. **Module inference is old and stable.** Its known trouble is a value that stays open. OCaml reports it. Haskell and F# pick a default, and Haskell's own report shows the error that this causes in an importer.
3. **Languages that check fast after an edit have one property in common:** the type of a function does not depend on a function's callers. Written types are the most common way to get it, not the only one.
4. **Agreement comes from one front end and from tests that compare output.** Roc and Zig do both. RFC 0063 plans both. Where the prompt has rules of its own, as in GHCi, the modes differ.
5. **An interpreter does not make a slow check fast.** Crystal's authors say so of theirs.

## What each model means for Knave

Costs marked with * come from `reports/module-settled-types.md` on branch `research-rm-4345`.

### Callers settle types, as today

- **User:** no new written types. A call can change or break another file, as in the example.
- **Checker:** the two speed fixes, rm-29e1 and rm-0245. They cut 66%* of the instructions on Kogworks and 52%* on rmap.
- **Interpreter:** each command checks the whole program, and so does the prompt after each edit.
- **Conflicts:** it is what rm-b867 chose for now. Libraries follow another rule by rm-cb47 and rm-7982, which goes against "Few rules, no exceptions".

### Module settles, stays generic

- **User:** a written type on 61* of 3,577 functions in Kogworks, and on at most 146* of 4,283 in rmap. An error stays in the module that causes it, or in the caller that misuses it. Moving a function between files can change its type.
- **Checker:** it works module by module, in import order, which the ban on import cycles allows. It can check modules in parallel. After an edit that keeps a function's type, one* module needs a check in place of 763*.
- **Interpreter:** more functions are generic, about 5%* change type, and `double` holds a literal whose type only the call knows. The interpreter needs that type at run time, or a step that makes generic code concrete first. RFC 0063 does not say which. Generic functions exist today, so the question exists today too.
- **Conflicts:**
  - rm-b867, until rm-9857 asks again.
  - The rule in `docs/language.md`, Literals, that a call pins a literal parameter.
  - Decisions 8 and 15 of RFC 0078, where callers decide how a stored text parameter and the text in a collection are held.
  - The `copy` rule of section 8.2, where a change in any module decides whether a struct is `copy`.
  - The "readable Rust" rule, a little: the prototype emits `fn double<A: Number>(n: A) -> A` where main emits `fn double(n: u8) -> u8`.

### Module settles, numbers default

- **User:** the same written types in the first count*. A number helper works for `int` only, unless its author writes a type.
- **Checker:** as above.
- **Interpreter:** simpler than above, because fewer functions are generic.
- **Conflicts:** as above, and rm-cb47, which keeps such a function generic in a library.

### Definition settles, stays generic

- **User:** one rule everywhere: a definition's types come from its own code and what it calls. A file, a module or a library makes no difference. More private functions need a written type, because calls in the same file stop helping. The number is not known. Kogworks has about 1,890 private functions, against about 1,300 exported ones.
- **Checker:** it goes through groups of definitions in dependency order, once. Mutually recursive functions stay one group, as they are today. After an edit that keeps a type, one group needs a check.
- **Interpreter:** as for the module model. The prompt could check one definition.
- **Conflicts:** as for the module model, and more of today's pins go away. It fits "Few rules, no exceptions" best of all the models. It goes further than rm-cb47, which lets a library's own calls settle its types.

### Types written at the edge

- **User:** a written type on each export: about 600 functions in Kogworks and 570 in rmap, ten times the module model for Kogworks. In exchange, a reader sees every exported type.
- **Checker:** the simplest and the most parallel. It can read each module's edge without checking its code.
- **Interpreter:** each command could check only the bodies it runs, but then it would not report the same errors as `knave check`.
- **Conflicts:** "User experience first", because the user writes what the compiler already knows. rm-7982 chose to infer first and ask only for what stays open.

### Each call has its own copy

- **User:** no written types, and no conflict between callers. An error can show inside a function that the user did not write, and `infer` has no single type to print.
- **Checker:** it checks a body once for each combination of types. Crystal's trial shows that this ties a library file to its users.
- **Interpreter:** simple, because each copy has concrete types.
- **Conflicts:** rm-cb47, "readable Rust" because one function becomes several, and RFC 0054 and RFC 0089, where `infer` prints one type to paste back.

### Checks on demand

**This is a way to build the checker, not a rule for the user.** It goes with the module or the definition model, and gains little with today's rule, because a caller can change a callee.

- **User:** nothing changes, except speed in the prompt or a watch mode.
- **Checker:** it records what each result used. That is a large change to a checker that works in rounds over the whole program.
- **Interpreter:** useful only where a process stays open.
- **Conflicts:** a saved cache is forbidden, so rustc, Elm, Gleam, Roc and Unison cannot be copied here. rm-104b asks for a decision when a process that stays open is proposed. RFC 0063's targets matter too: 12 MB per session, while one `knave check` of Kogworks peaked at 152 MB with 0.23.1. A process that kept all of it would hold up to 4.6 GB for 30 sessions. What it must keep is not measured.

### Development modes

| Mode | User | Interpreter and checker | Conflict | Fits Knave |
| --- | --- | --- | --- | --- |
| One front end, then an interpreter or a compiler (OCaml, GHCi, Crystal) | same types and errors | RFC 0063 as accepted | none | yes, already chosen |
| A fast machine-code backend (Zig, Roc) | faster heavy runs | a second compiler backend beside the interpreter | "Small compiler", and rustc as the compiler | no |
| A process that patches itself (Dart, Zig) | fastest loop, but old state can stay | a process for each session | the memory targets of RFC 0063 | not now |
| Run in spite of type errors (TypeScript, [GHC on request](https://downloads.haskell.org/ghc/latest/docs/users_guide/exts/defer_type_errors.html)) | runs half-finished code | code for each error | the owner's wish for the same errors | no |

## Ranking

| Rank | Model | Why |
| --- | --- | --- |
| 1 | Module settles, stays generic | A caller can no longer break another file, at a measured cost of 2 to 3 written types for each 100 functions. It is close to the library rule that the owner chose. |
| 2 | Definition settles, stays generic | It gives the same and removes the difference between files. It ranks second only because its cost is unknown. |
| 3 | Callers settle types, with the speed fixes | No written types and most of the speed gain for one command. A caller can still break another file. |
| 4 | Module settles, numbers default | The same cost as rank 1 for less: a number helper loses its other types. |
| 5 | Types written at the edge | About ten times the written types, for a gain that Knave can get by inference. |
| 6 | Each call has its own copy | It loses the single type of a function, and it ties a library to its users. |

**Recommendation: compare ranks 1, 2 and 3 in the decision of rm-9857.** If the owner wants a short form of the choice: does a type come from the callers, from the file, or from the function alone?

**The ranking depends on these numbers, which nobody has measured:**

1. How many functions of Kogworks and rmap need a written type under the definition model. The prototype of rm-4345 can count it with one definition as the unit in place of one module. This decides between ranks 1 and 2.
2. The time of `knave check` after rm-29e1 and rm-0245 land. If it is short enough, rank 3 gains.
3. The time of a checker that works module by module. rm-4345 estimates half of what the fixes leave.
4. The memory of a process that stays open, with only what a re-check needs. This decides whether a fast re-check is possible for 30 sessions.
5. The exact count for rmap under the module model. 146 is an upper bound.
6. The effect of rm-0dde. Until it lands, a written `(ref t)` can refuse a call that the inferred type accepts, so each written type costs more than one line.

**Two ideas fit any model that asks for written types:**

- A command or a lint fix that writes the type, as Flow and TypeScript have. It must serve new code as well, because AGENTS.md allows no aid that only eases a change.
- A list of the known differences between the interpreter and the compiled program, as OCaml's manual has.

## Claims not confirmed from a primary source

- **Elm:** how its two modes stay in agreement, and what its users report as a problem.
- **Gleam:** a problem with its model. Its guide on annotations gives a rule and no reason tied to inference.
- **F#:** what one edit checks again.
- **TypeScript:** what one edit checks again under `isolatedDeclarations`.
- **Unison:** whether a native compiler exists today, and how the modes agree. The page that names the interpreter has no date.
- **Roc:** where an error shows for a wrong use in another module. The account of its interpreter's trouble comes from the team's chat, not from a release document.
- **Rust:** the build time comes from Roc's author, not from the Rust project.
- **Flow:** the two posts of 2020 and 2021 were read as Internet Archive copies, because Medium refused the request. The page on error distance is a mirror of old Flow documentation, no longer on flow.org.
- **Swift, OCaml, Gleam, Roc and rustc:** each line marked "inference" follows from the rule and is not stated by the source.
- **Knave:** the text of the open field error is a proposal. The counts of exported functions come from a script that reads top-level `(defn`, `(type` and `(export` forms, so they are approximate and miss functions that a macro defines. The peak of 152 MB is one run at a load of 75.

Old sources: Crystal's posts are from 2015, 2021 and 2023, Flow's from 2020 and 2021, and Julia's from 2020. The Haskell report is from 2010 and still defines the rule.

## How the Knave results were made

- **Today:** a debug build of `6caac91dc`, with `knave check` and `knave emit`.
- **Module rule:** the patch of rm-4345 on `b5f1730a3`, run with `RULE=a` for defaults and `RULE=b` for generic. It types a program only after today's checker accepts it, so it could not run the case with two callers that disagree. That cell uses main with the written type `(type double (where ((n number)) (fn (n) n)))`, which runs.
- **Exported functions:** Kogworks `e9ac211a` has 1,305 exported of 3,192 top-level `defn`, 603 of them with no written type. rmap `deab656e` has 1,524 of 3,655, with 568.
