## 6. The end state of the roots and the context

```rust
pub struct Expander<'s> {
    expansion: Expansion<'s>,
}

pub struct ExpansionSession<'s> {
    expansion: Expansion<'s>,
    entry: ModuleId,
}

pub struct Expansion<'s> {
    bindings: ProgramBindings,
    macros: MacroRecords,
    values: CompileTimeValues,
    declarations: TypeDeclarations,
    modules: ModuleGraph<'s>,
    reports: Reports,
    failed: FailedDefinitions,
    limits: ExpansionLimits,
    records: SessionRecords,
    context: ExpansionContext,
}

impl<'s> Expansion<'s> {
    pub(in crate::expand) fn new(sources: &'s mut SourceMap, module_sources: ModuleSources) -> Self { /* ... */ }
    pub(in crate::expand) fn into_groups(self) -> ExpansionGroups<'s> { /* ... */ }
    pub(in crate::expand) fn reading(&self) -> ExpansionReading<'_, 's> { /* ... */ }
}
```

| Type | Fields | Inherent methods | Trait methods | Non-private (with trait methods) | Files with inherent impls |
| --- | ---: | --- | --- | ---: | ---: |
| `Expander` today | 25 (+15 in `ExpansionTables`) | 373 | 32: `Host` and eight facets | 95 (127) | 24 |
| `Expander` from s04 to h02 | 2 (`expansion`, `sources` marker) | falling, section 11.5, with the private `over` | 32 until h01, 27 from h01 to h02 | section 11.5 | falling |
| `Expander` after z03 | 1 | 7: `new`, `with_prelude`, `evaluating`, `expand`, `open`, `classify`, `survey` | 0 | 7 (7) | 1 (`mod.rs`) |
| `Expansion` | 10, private to `expansion/` | 3: `new`, `into_groups`, `reading` | 0 | 3 (3) | 1 (`expansion.rs`) |
| `ExpansionSession` after q01 | 2 | 6: `new`, `sources`, `reading`, `lowering`, `entries`, `finish` | 0 | 6 (6) | 1 (`session.rs`) |
| `MacroHost` | 1 | 1: `new` | 3: `Host::lend`, `HostDispatch`'s two | 1 (4) | 1 (`expansion/host.rs`) |

`Expansion` is `pub` and not re-exported: `Expander` is `pub` and names it as its default type parameter during the migration, which a `pub(in crate::expand)` type cannot be, and nothing outside the stage can name it.

**Who reads `Expansion`'s fields.** In the end state the fields have no visibility, so Rust lets only `expansion.rs` and its descendants read them: the 26 handlers, registries, operations, scope and source handlers, the host, its two recursive facets, `GroupLending` and `PreludeInstall`, all in `expansion/`. A root holds an `Expansion` and reaches its state three ways: it asks a request (`Source<T>`, `Current` or any other) with `&mut Expansion`; it consumes a finished expansion through `into_groups`, which hands the nine groups by value to `ProgramAssembly`, `PreludeCapture` and `LonePreludeModule`; or it reads shared borrows through `reading`, which `SessionReading` uses so `session.reading()` stays `&self`. These two handoffs give four roots every group, by value at the end of a run or shared during it: they are how roots read state, stated here as such, and they add no method to a type near a limit. During the migration the fields are `pub(in crate::expand)`, because the unmoved methods of `Expander` in `mod.rs` and its 23 sibling files read `self.expansion.<group>`; z03 moves the last of them and removes the visibility in the same build, so any read left outside `expansion/` fails to compile there.

Each entry point is at most three lines. `expand` is:

```rust
pub fn expand(mut self, path: ModulePath, entry: SourceId) -> Result<Program, Diagnostics> {
    let entry = SourceModuleLoading::of(path, &[entry]).handle(&mut self.expansion);
    ProgramAssembly::new(self.expansion.into_groups()).into_program(entry)
}
```

`Expander::with_prelude(sources, module_sources, prelude)` builds `Expansion::new` and asks `Source<PreludeSnapshot>` to hold the loaded `PreludeState`; the first load of the prelude path hands it to `PreludeInstall`, as today's `saved_prelude.take_if(...)` does, so the install stays lazy and the output does not change.
