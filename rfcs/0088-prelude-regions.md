# RFC 0088: Prelude regions stay in the ownership stage

**Status:** Accepted
**Date:** 2026-12-09

## Problem

Roadmap item 589 asked the build to compute the prelude's regions once, when `knave` is built, and save them with the prelude state. The regions of a function are the sets of its parameters that `RegionRecord::of` records under each `ParameterRole`, such as `FlowsToResult`, `HigherRanked` and `FlowsThroughSharedArguments`. The item expected each run to stop analysing prelude definitions, so that `empty_program` would check in fewer instructions.

The build found three obstacles:

- `build.rs` depends only on `knave-expand`. `RegionRecord::of` reads a `TypedProgram`, which only `src/types` and `src/ownership` in the `knave` crate produce.
- `PreludeState` belongs to the expand stage. Regions are ownership data, so storing them there breaks `DesignRules::STAGE_ORDER`.
- Prelude definitions are type checked with each user program, so their regions might depend on that program.

This RFC answers two questions first. Are a prelude definition's regions the same for every user program? How many instructions would a saved table save? The answer to the second question decides where the regions are computed.

## Findings

### Region analysis already skips the prelude

`OwnershipChecker::record_regions` passes `RegionRecord::of` only the definitions that `ReachSearch::of_main_and_user_definitions` reaches from `main` and from every user definition. `RegionRecord` records regions only for a `fn` definition with parameters and for a recorded closure inside a definition.

The prelude's runtime code is almost all `rust` templates. A template's typed value is a leaf, not a `fn`, so region analysis never records it. A template's borrows come from the types stage, through `template_borrows`. `sum` in `prelude/iterator.knv` is the only runtime prelude function with a Knave body. The other `defn`s under `prelude/` are in docstring examples, or are code that a prelude macro writes into the user's module, where it is a user definition.

A typed program also holds only the prelude definitions that the program reads, because the saved prelude state decodes a binding only when the program reads it.

A throwaway patch printed, for each program, how many prelude definitions the reach search hands to `RegionRecord::of`. It also ran `RegionRecord::of` over every prelude definition in the typed program and printed the regions. Every fixture under `tests/fixtures/corpus`, `run`, `emit`, `check` and `loans` went through `knave check`. That is 2,540 programs, and 1,836 of them reached the ownership stage. Counting each check attempt, there were 2,377 ownership runs:

| Measure | Result |
| --- | --- |
| Prelude definitions in the typed program, per run | 1 to 33 |
| Of those, `fn` definitions | `sum` alone, in 29 runs |
| Prelude definitions that the reach search hands to `RegionRecord::of` | 0 in 2,348 runs, 1 (`sum`) in 29 runs |
| Prelude definitions reached in each corpus entry | 0 |
| Distinct regions of `sum` across its 29 runs | 1: every role empty |

### What `empty_program` spends on regions

CI's callgrind profile of `empty_program` on pull request #822 (run 47404661506) gives these inclusive counts:

| Function | Instructions | Share of `ProgramChecker::check` |
| --- | --- | --- |
| `ProgramChecker::check` | 787,219 | 100% |
| `OwnershipChecker::record_regions` | 5,031 | 0.64% |
| `ReachSearch::of_main_and_user_definitions`, inside it | 2,670 | 0.34% |
| `DefinitionTable::of` and the trait table, inside it | about 1,500 | 0.19% |
| Region analysis of `main`, inside it | under 300 | under 0.04% |

The reach search also produces `program.ownership.reach`, which emission needs, so a saved prelude table would not remove it. `empty_program` hands no prelude definition to region analysis, so a saved table would save `empty_program` 0 check instructions. Even removing `record_regions` entirely would save at most 0.64% of check.

On the larger corpus entries, `record_regions` costs 1.80% of `warehouse` and 2.62% of `evaluator`, and no prelude definition is part of that cost. That work is the user's own definitions.

### Each prelude definition's regions are the same for every user program

For a definition `d`, `RegionRecord::of` reads these inputs:

1. `d`'s typed body after the ownership rewrite.
2. The bodies of the global functions that `d` calls, through `ResultBorrows::callee_lambda`.
3. The struct and enum declarations that `TypedProgram::type_holds_borrow` walks.
4. The `BindingId`s of `d`'s parameters, which key the recorded sets.

For a prelude definition, each of these is fixed:

- **Callees and declarations.** A prelude module imports no user module, so a prelude body cannot name a user function or a user type. A call of a trait method is a `Global` of the trait's method binding. That binding has no `fn` definition in a module, so `callee_lambda` finds no body and never reaches a user `impl`. `type_holds_borrow` returns `false` for every `Type::Generic`, so a type parameter that a user program instantiates with a borrow changes nothing.
- **Binding ids.** The saved prelude state fixes the ids of prelude bindings, and user ids continue after them, as the `user_ids_continue_after_a_loaded_prelude` test checks.
- **Parameter modes.** `ModeInference::run` takes modes from a function's own body and its callees, and then queues the function's callers again. A caller never changes its callee's modes, so a prelude function's modes come from prelude code alone.
- **Generic ids.** These are fresh in every session, so `sum`'s parameter type names a different `GenericId` in different programs. Region analysis never reads a `GenericId`.

One case makes a prelude body depend on the user program:

- **Slice shrinking.** `ShrinkSelection` shrinks a parameter from `(ref (vec a))` to `(ref [a])`, or from `(ref string)` to `(ref str)`. It skips a function that any definition in the program names as a value, user definitions included (`ShrinkSelection::scan`). For an `impl` or default trait method, the shrink also depends on the other `impl`s of the trait. So whether a prelude function's parameter is shrunk depends on the user program.

  The shrink changes regions only through `carries_borrow`, which is `type_holds_borrow(ty) || ty.is_unsized()`. A shrunk parameter is a reference either way, so the parameter itself carries a borrow either way. Only an expression of the referent type differs: `[a]` is unsized and `(vec a)` is not. That expression is a dereference of the parameter, and `BodyFlows::borrowed` follows a dereference to the reference, so the flow lands on the same parameter.

  This argument covers the analysis as it stands. A later change to `BodyFlows` that reads an unsized referent some other way could break it. Today only `sum` could be affected, and its parameter is an iterator, which is never shrunk.

The answer to the first question: today, every prelude definition that region analysis can visit has the same regions in every user program. The one input that varies, slice shrinking, does not reach the regions. The experiment agrees, with one set of regions for `sum` across every program that uses it.

## Options

### A. Keep computing regions in the ownership stage on each run

Change nothing in where regions are computed. `record_regions` keeps analysing only reached definitions, and no table is stored. Add tests that pin the two findings this design rests on.

- Saves 0 check instructions on `empty_program`, which is everything a saved table could save.
- Keeps the stage order and adds no crate, no generated file and no new state.
- Stays correct if the prelude gains Knave bodies whose regions depend on the program, because each run analyses what it reaches.

### B. Move `src/types` and `src/ownership` into a crate that `build.rs` can depend on

`build.rs` type checks the prelude, runs the ownership rewrite and records regions keyed by prelude `BindingId`. An ownership-stage table, not `PreludeState`, holds the result, so the stage order holds.

- Saves 0 instructions on `empty_program` and on every corpus entry, and a few hundred on a program that calls `sum`.
- Moves about 72,900 lines. Every open item that touches `src/types` or `src/ownership` must rebase onto the move.
- `build.rs` would get a second job, against AGENTS.md's rule that it builds only the prelude state, and the saved state would grow.

### C. Write a checked-in regions file with an `xtask` command

An `xtask` command computes the prelude's regions and writes a file that `knave` embeds. A test fails when the file is stale.

- Saves the same 0 instructions as option B.
- Adds a generated file and a staleness test to every prelude change.
- The work is not done when `knave` is built, so it does not meet roadmap item 589 either.

## Recommendation

Option A. A stored table has nothing to save. Region analysis already visits no prelude definition on `empty_program` or on any corpus entry, and the 5,031 instructions that `record_regions` spends on `empty_program` are the reach search, the definition table and `main`. Options B and C pay a large move or a generated file for no measured gain.

Revisit this design if CI's callgrind profile of a corpus entry shows prelude definitions inside `RegionRecord::of` costing more than 1% of check. That would need prelude runtime functions with Knave bodies that common programs call. If it happens, take option B, and store the table in the ownership stage keyed by prelude `BindingId`, never in `PreludeState`.

## Decision

The project owner decided on 2026-12-10 to take option A. Regions stay computed in the ownership stage on each run, and the build-time goal of roadmap item 589 is retired.

## Rejected options and why

- **B. Separate crate for types and ownership:** a move of about 72,900 lines and a second job for `build.rs`, for a saving of 0 instructions on every corpus entry.
- **C. Checked-in regions file:** a generated file and a staleness test for the same saving of 0, and the work still runs outside the build.

## Rule

This design changes no rule of the language. The regions it discusses implement the Borrowed results and Stored borrows bullets of [docs/language.md: Ownership](../docs/language.md#ownership).

## Build items

1. **Region analysis visits no prelude definition on `empty_program`, and `sum`'s regions do not depend on its caller.**
   - Add a unit test in `src/ownership/reach_search.rs`. It checks that `ReachSearch::of_main_and_user_definitions` on `(defn main ())` returns `from_user_definitions` holding `main` alone. This is the "zero for `empty_program`" half of roadmap item 589's test.
   - Add a unit test in `src/ownership/regions/`. It records `sum`'s regions in a program that calls `sum` and in a program that passes `sum` as a value, and checks that the two match. That pins the slice-shrinking argument above.
   - Change no production code.
