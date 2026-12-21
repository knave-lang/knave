## 13. Decisions for the owner

1. **Approve this design** and file the 89 builds of section 11.5 under rm-bebd, in that order. The alternative is another round.
2. **Drop rm-0f84, rm-ffe4, rm-d586 and the seven other design-1 builds as replaced** (section 11.6). The alternative keeps them, and they move code this plan also moves.
3. **The request as the receiver** (section 4.2): `X: Handled<C>` bounds and `X(...).handle(context)` calls, with `Handled<C, R: Request = Self>` to keep the answer usable under rustc #152409.
4. **The group as the receiver of its lending** (section 4.6): `Host` with one provided `lend`, `Lent<H>` per group and host, `HostDispatch` from one blanket impl, and the interpreter generic over its host, measured at −4.51% on `macro_heavy`. The alternative, `&mut dyn HostDispatch`, keeps one interpreter and costs +3.55%.
5. **`Expansion`'s fields private to `expansion/`** in the end state, with the two handoffs `into_groups` and `reading` (section 6). The alternative keeps them `pub(in crate::expand)` and states the rule without the compiler enforcing it.
6. **The layered tree** (sections 4.9 and 8), with `PreludeState` under `state/modules/saved_prelude/` and `SavedPrelude` in `prelude/`.
7. **The state builds and the pulled views inside slice 1** (s01 to s04, v01 to v12), as ruling rm-fd57 records.
8. **A box per declared definition** (section 4.5), so a new kind is one arm.
9. **The session's views** (q01): `session.expression(form)` becomes `session.lowering().expression(form)` at 38 call sites in 12 files of `src/cli/` (`doc_pages.rs` 5, `written_printer.rs` 4, `eval.rs` 5, `doc.rs` 4, `test_runner_program.rs` 3, `task_catalog.rs` 3, `module_alone.rs` 3, `lint_pages.rs` 4, `task_lookup_call.rs` 2, `exported_task_names.rs` 2, `expanded_page.rs` 2, `expansion.rs` 1); reads stay `&self` through `session.reading()`. Also `build.rs` calls `PreludeBuild::saved()` and 19 test sites call `PreludeBuild::state()` in place of `PreludeState::build()`.
10. **`RuleHost` at 18 methods, 16 non-private, counting trait methods** (section 4.6): h01 lowers it from 23 (21) but leaves it over 7, because it implements its four facets itself. Accept it for this plan, or file a lint-side item that gives `RuleHost` stack facets as `MacroHost` has; lint rules do not change either way.
11. **The splits of `GlobalTable` and `ModuleNotes`** (u09, u10).
12. **Names**: the type names of section 9.1, the request names of section 10, `Request`, `Handled`, `ScopeChange`, `Source`, `Current`, `KernelFormKind`, `KernelForms`, `KernelOperation`, `MacroHost`, `HostGroup`, `Lent`, `HostDispatch`, `GroupLending`, `ExpansionGroups`, `ExpansionReading`, `SavedModules`, the group names of section 7.1 and the folder names of section 8.
