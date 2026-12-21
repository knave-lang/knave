# The expansion stage as a north-star object model, round 7 (item rm-3f56)

Measured on main `59561cea0`. This report designs the whole expansion stage, every function of every impl block of `Expander`, as a fresh author would write it, and the migration from today's code to that design. It revises design-expander-6 (rm-e8fb), which decision rm-c91a sent back after an independent audit. It keeps what rm-c91a says holds: `Expansion` implements no trait, each request gets one `handle`, the inventory, the layered tree with every end-state file within 150 lines, and the prototype's shape. It fixes every finding of rm-c91a (section 1) and re-measures the inventory on today's main, which moved 353 commits since round 6's `b6822b834` (section 1.2).

The limits are those of `xtask/src/design.rs`: 20 methods, 7 non-private methods, 10 fields and 1 file with inherent impls per type; 3 arguments besides `self` and no `bool` parameter per function; no free function; no module cycle. The file rule is 150 production lines, as `cargo xtask file-sizes` counts them. Everything this report claims from data can be rerun from the pushed branch `prototype-rm-3f56`:

- `prototypes/expansion-7/` is the prototype (section 4.11).
- `design/rm-3f56/` holds the scripts. `inventory.py` lists every function of `Expander` with its call sites at any commit, `outside_uses.py` lists every use of `Expander` outside its impls, and `field_reads.py` counts its field reads. `design_data.py` reads this report's own tables (sections 8, 9, 10, 11.2, 11.5 and the appendix) as data, and `check_design.py` checks them: the file and sibling-folder graphs, the build order object by object and call by call, and the file sizes. `migration_counts.py` recomputes `Expander`'s counts after every build from the appendix. `appendix.py` and `revise7.py` turn round 6's report into this one, so every table edit is a reviewable line of code.

The commands, from the branch's root, with this report at `R` and a knave checkout at `K`:

```sh
python3 design/rm-3f56/inventory.py $K 59561cea0 inventory.json
python3 design/rm-3f56/check_design.py $R $K 59561cea0
python3 design/rm-3f56/migration_counts.py $R inventory.json
```

## In short

- **`MacroHost` has 4 non-private methods.** `Host` has one provided generic method, `lend::<G>`, and a group is the receiver of its own lending: each of the eight groups implements `Lent<H>` once per host, granting or refusing, as a request implements `Handled<C>` once per context. One blanket impl, `HostDispatch`, states the eight bounds once and gives every host `run_builtin` and `read_global`. Lint rules are unchanged: `RuleHost` grants the four groups it grants today. The prototype compiles all three hosts, and branch `measure-rm-3f56` builds its dispatch into the real interpreter, with `Expander` as the host as in h01, and measures it under callgrind (sections 4.6 and 12).
- **The scripts are pushed.** Every count and check of this report reruns from `design/rm-3f56/` on `prototype-rm-3f56`. The checks now also cover calls: an object moved before a function it calls must reach that function through a request whose temporary handler names what it reaches. They found four order defects in round 6, fixed here (section 1).
- **Every file that touches `Expander` is placed.** Seven production files hold `&mut Expander` without implementing it. From s04 each holds `&mut Expansion` and reaches unmoved methods through `Expander::over` and moved ones through their requests, so `FieldBoundForm` calls `NameResolution` after v01 without reading a field. Twelve test reads of `Expander`'s fields in eight files read through `Source<T>` from s04 (section 7.3).
- **`Expansion`'s fields are private to `expansion/` in the end state.** z03 drops their visibility; Rust then rejects any read outside `expansion.rs` and its descendants. The roots reach state through requests and two handoffs, `into_groups` and `reading`, so `Expansion` has 3 methods (section 6).
- **The migration compiles in order.** 89 builds in 14 slices, slice 1 first with 44 builds, 12 of them pulled views, values and owners (v01 to v12). 0 file cycles, 0 sibling-folder cycles, 0 missing prerequisites and 0 uncovered early calls; `Expander`'s inherent and non-private counts never rise.
- **`Expander` ends as a composition root** with 1 field and 7 public entry points; its inherent methods fall from 373 to 7 and its non-private methods from 95 to 7.

## 1. The audit of decision rm-c91a, finding by finding

| Finding of rm-c91a | Round 6 | This design |
| --- | --- | --- |
| (1) `MacroHost` at 9 non-private methods breaks the 7 limit and is avoidable; put the receiver pattern on `Host`, one generic lending method, each group handled per host, lint rules unchanged, and prototype it | `Host` with eight lending methods | `Host` has one provided method, `lend<G: ?Sized + Lent<Self>, T>`. Each group trait object (`dyn Warnings` and the seven others) implements `Lent<H>` for each host: `MacroHost` lends a facet built on the stack, `RuleHost` and `PartialHost` lend or refuse exactly as they do today, and a refusal is an empty impl whose provided `lend` answers `None`. The refusal still names the built-in (`HostProblems::missing_group_of_builtin`), because `BuiltinHost::granted` words it, not the group. One blanket impl, `impl<H: Host> HostDispatch for H where dyn GlobalValues: Lent<H>, …`, states the eight bounds once and gives each host `run_builtin` and `read_global`. `MacroHost`: `new`, `lend`, `run_builtin`, `read_global`: 4 non-private. The prototype compiles `MacroHost`, a refusing `RuleHost` and a run-time `PartialHost`, and runs the interpreter over each, generic and through `dyn HostDispatch` (section 4.6). |
| (2) Push every design script and cite it | scripts in a scratch folder | Pushed on `prototype-rm-3f56`, folder `design/rm-3f56/`, with the commands to rerun them (header). They read this report's own tables, so a reader checks the report, not a copy of its data. Rerunning them found four order defects in round 6 (section 1.3). |
| (3) s04 and v01 miss production files outside the 24 that hold `&mut Expander`, and tests that read its fields; v01 moves `resolve_use` and `kind` while `FieldBoundForm` still calls them | not listed | Section 7.3 lists every use of `Expander` outside its impls, from `outside_uses.py`: seven holders (`field_bound_form.rs`, `text_view.rs`, `mismatch_help.rs`, `declared_rows.rs`, `expression/collection_lowering.rs`, `type_expr/kernel_application.rs`, `module_body/pending_item.rs`), the static call in `rust_clauses.rs`, and 12 test reads of fields in 8 files (`bindings.rs`, `failed_definition.rs`, `globals.rs`, `lint_records/macro_references.rs`, `notes_module.rs`, `prelude_state.rs`, `saved_values.rs`, `session.rs`), the four rm-c91a names among them. At s04 each holder holds `&mut Expansion` in place of `&mut Expander`; it calls an unmoved method through `Expander::over(self.expansion)` and a moved one through its request. So from v01 `FieldBoundForm` asks `NameResolution.handle(self.expansion).kind(binding)`, and no holder reads a field of `Expander` (rm-9c8c). From s04 each test builds an `Expansion` and reads one owner through `Source<T>`, several through `reading()`, or all of a finished run through `into_groups()`. |
| (4) `Expansion`'s 10 public fields are read directly by about 40 objects | `pub(in crate::expand)` fields | Narrowed. In the end state the fields are private to `expansion.rs`, so only `expansion/` reads them, and Rust enforces it. The roots read through requests and two handoffs: `into_groups(self)` for the three roots that consume a finished expansion, `reading(&self)` for `SessionReading`. During the migration the fields stay `pub(in crate::expand)`, because the unmoved methods of `Expander` read them; z03, which moves the last one, makes them private. 26 objects read them then, all in `expansion/`. The two handoffs hand groups to four roots, and section 6 says so: they are the roots' read path, not a way around a limit (section 6). |
| `granted` has 25 call sites, not 31 | 31 | 25, in `interpret/builtins/mod.rs`; 31 counted the six other uses of the word in `interpret/` (section 4.6). |
| Ruling rm-9559 says 13 pulled builds; the report has 12 | 12 | 12, v01 to v12. This round moves no build into or out of the pulled set, and ruling rm-fd57 supersedes rm-9559 with the count 12. |
| Justify `expansion/runs/` and `requests/operations/` | headings without a reason | Both folders now say what they group and hide (section 8). |
| s02 changes `PreludeState`'s postcard-serialized `tables: ExpansionTables`, unmentioned | unmentioned | s02 replaces the one field with five: `ProgramBindings`, `MacroRecords`, `TypeDeclarations`, `CompileTimeValues` and a new `SavedModules`, serialized in that order. Today's 15 fields of `ExpansionTables` fall into five contiguous runs, one per group, and a field a group holds but the prelude does not save is `#[serde(skip)]` and last. Postcard concatenates struct fields with no framing, so the bytes do not change. s02's criteria add a byte comparison of `$OUT_DIR/prelude-state.bin` before and after, and so does every later build that changes a serialized owner (section 11.2). |
| Measure the generic interpreter's cost now rather than pre-approve a fallback at h01 | not measured | Measured on branch `measure-rm-3f56`, which builds this dispatch into today's interpreter with `Expander` lending itself, the shape of h01; h02's stack facets are measured by h02 in CI (section 12). |

### 1.2 What changed on main since round 6

Main moved from `b6822b834` to `59561cea0`. `inventory.py` reproduces round 6's inventory at `b6822b834` exactly (373 inherent functions, 96 non-private, 32 trait functions, 24 files) and gives at `59561cea0`: 373 inherent, 95 non-private, 32 trait, 24 files. The differences, each placed in this report:

| Change on main | Placement |
| --- | --- |
| `misplaced_definition.rs` became `body_items.rs` and took the body-item functions of `expression.rs` | Each function keeps its round-6 owner; the appendix gives today's file and line |
| `forget_failed_body_definitions` and the field `failed_body_definitions` are gone; `RejectedDefinitions` (field `rejected_definitions`) collects the `def` forms a body rejects, and `RestOfBody` records the failed bindings it forgets | `FailedBodyNames` is gone. `RejectedDefinitions` is an existing owner in `state/failed/`, held by `FailedDefinitions` from s03; `Body` and `ExpressionSelection` ask `Source<RejectedDefinitions>` |
| `misplaced_def_parts` is gone; `DefParts` reads a `def` form | `DefParts` moves to `shape/` in s03 |
| New `bind_rejected_definitions` and `bind_failed_body_values` | `FailedBodyDefinitions`, n02 |
| `into_program` builds `ShadowedNames` over a `TopLevelLookup` | Both move to `assembly/` with `ProgramAssembly` in z01 |
| `recover` became `pub(super)` with one argument; `holds_definition` became private; `lower_spliced_do` takes 3 arguments | Owners unchanged; the non-private count starts at 95; no signature exceeds 3 |
| Call sites: `placeholder` +1, `scoped` −1, the two new functions +3, the two removed −2 | 902 call sites in all |
| `Expander`'s field reads: 396 (394) | Section 7.2 |

### 1.3 Order defects the scripts found in round 6

`check_design.py` checks every call from an object moved before the function it calls. Round 6's order had four such calls with no request to carry them; each would not compile at its build.

| Round 6 | Why it fails | This design |
| --- | --- | --- |
| p02 moves `PatternArguments`, which calls `written_field_keyword` and `keyword_label`; `FieldKeyword` takes them in e04 | a generic form cannot call an `Expander` method | `FieldKeyword` moves in p01 |
| v01 moves `UnboundName`, which calls `introduced_name`; `OriginQueries` takes it in v06 | a view cannot call an `Expander` method | `OriginQueries` moves in v01; `NameViewHandlers` builds it into `UnboundName` |
| m02 moves `TypeName`, which calls `head_name`; `HeadForm` takes it in v09 | a generic form cannot call an `Expander` method | `TypeName` moves in m03, after v09 |
| v03 gives the owner `AnsweringMacros` `record_answering_macros`, which runs `answered_function`, a trial expansion | an owner cannot ask a request | `record_answering_macros` moves to `ModuleBodyExpansion` in m28 and asks `MacroAnswer` for each row; `note_global` moves to `NameDefiner` in n05. `AnsweringMacros` keeps the rows |

### 1.4 The audit of decision rm-be46, kept from round 6

Round 6's answers to rm-be46 hold, as rm-c91a states. The table is round 6's, unchanged; the scripts it names (`check6.py`, `migrate6.py`) were never pushed, and `check_design.py` and `migration_counts.py` replace them.

| Finding of rm-be46 | Round 5 | This design |
| --- | --- | --- |
| (1) The hub a third time: `impl<R: Handled<Self>> Answers<R> for Expansion` gives `Expansion` about 60 `answer` methods plus 3 `within`; the rule that a generic method counts once is round 4's move again; rule 4 is broken | 4 methods claimed | `Expansion` implements no trait: 1 inherent method (`new`) in round 6, 3 in round 7 (section 6), 0 trait methods. The request is the receiver: `trait Handled<C, R: Request = Self> { fn handle(self, context: &mut C) -> R::Answer<'_>; }`, implemented by each request type for the concrete `Expansion`. Each request type receives exactly one method per context it is handled for, `Expansion` in production and a fixture context in a test. A scope change is a value with its own `within` (`ScopeChange<C>`), implemented for `Expansion` in `ScopeHandlers`; no impl gives `Expansion` a method. Section 2 states the count per type. |
| (2) m02 needs temporary `NameResolution` and `NameDefinition` handlers whose traits arrive at s05; m01 to m03 called stateless; the order does not compile | traits at s05, after m01 to m03 | The traits come at s04, the first build that needs them, before any form moves. A view request cannot have a temporary handler, because its answer is the view, so every view, value and owner a module-body form uses is pulled ahead of that form (v01 to v12). `migrate6.py` checks, build by build, that every object, view, view request and lent owner a build names exists at that build or earlier: 0 violations (section 11.4). |
| (3) Folder cycles: handlers naming `Expansion` in `macros/`, `modules/`, `names/`, `compile_time/` while `expansion.rs` holds groups whose owners live there; `Expansion` said "Uses: nothing" | handlers beside their forms | Every impl that names `Expansion` is in `expansion/`: the request handlers, the five registries and `KernelForms`, `ScopeHandlers`, `SourceHandlers`, `PreludeInstall`, `MacroHost` and its two recursive facets. The state is in `state/`, below the views, requests and forms. `check6.py` finds 0 file cycles and 0 cycles among the siblings of every folder (section 4.9). `Expansion`'s entry lists the ten groups it uses. |
| (4) From s05 to z03 about 60 handlers outside `Expander` read `Expander` fields, then z03 rewrites all at once | `Expander` was the context until z03 | `Expansion` takes the ten groups at s04, before any handler exists, and every handler is written for `Expansion` once. `Expander` holds the `Expansion` and its unmoved methods reach state through `self.expansion`, inside `Expander`'s own impl. A temporary handler calls `Expander::over(expansion).method(...)`, a constructor and a call, and reads no field. No build rewrites the handlers (section 11.2). |
| (5) `BodyItemKind::of` names every `ExpressionForm` and `DefinitionForm` variant, so a new form or kind edits two arms | `BodyItemKind` | Gone. `KernelForms` is the only match over the leaf variants. A form's body behavior is a method of `KernelFormKind` with a default (lower as an expression), which `DoForm`, `ValueDefinition`, `StructDefinition` and `Let` override. `BodyItemSelection` matches the classified head and hands every kernel form to `KernelForms` with `InBody` (section 4.5). |
| rm-fded rule 2 applied to view requests (found in this round's own review) | `NameDefinition` answered `NameDefiner`, which held `&mut` to five owners | A view that writes more than one owner never leaves its handler: `NameDefinition`, `ImportBinding` and `StructuralTraitChecking` are operation requests that answer a value, and their handlers build `NameDefiner`, `ImportBinder` and `StructuralTraits` inside. Every request now answers a value, one owner (`Source<T>`), `&ExpansionContext`, or a view holding at most one `&mut` owner (section 4.2). |
| (6) Stale round-4 text | | Every entry is regenerated from the design data, and the report was searched for each stale name: `ScopedExpansion`, `&mut Names`, the handler of `Origins`, `PreludeCapture` over a fresh `Expander`, `PreludeSnapshot::install(parts)` and `Expander::assembly` occur only in this row. `SessionLowering`, `SessionEntries`, `InputClassification`, `SurveyedInputs`, `PreludeCapture`, `LonePreludeModule`, `ProgramAssembly` and the two recursive facets say they hold an `Expansion` and depend on it; they live in `session/`, `prelude/`, `assembly/` and `expansion/host/`, above `expansion.rs`. `UnboundName` is a view with no bound. `term_binding` and `namespace_binding` go to `TermLookup` in both section 7.3 and the appendix. |
| `session.rs:186` and `:220` missing from 7.3 | 16 rows | Section 7.3 lists all 18 production accesses of `session.rs`, with 186 and 220: 30 outside `Expander` in all. |
| `DefinitionDeclaring`'s answer named an unbound `C` | `Box<dyn DeclaredDefinition<C>>` | `DefinitionDeclaring<'f, C>` carries `PhantomData<fn(&mut C)>`, and its answer is `Result<TopLevelItem<C>, Diagnostic>`; the prototype compiles it. |
| SOLID lines boilerplate: 129 identical L lines; 50 "Used by: the roots" | one template per kind | Each line is built from the object's own data: O names the registry arm that reaches a kernel form, or its count against its limit; L names the trait it stands behind or the fixture bounds that substitute for the context; I lists its requests; D lists what it depends on. "Used by" is computed from every other object's uses, bounds, asks and state. |
| `NameResolver` kept `Bindings` fields against section 1 | contradiction | `Bindings` is today's read view over the table, the arena and the phase, and it stays. `NameResolver` composes it with `UnboundName`. Section 1 and the entries agree. |
| `TraitPaths::other_trait` arguments disagreed | two signatures | One signature: `other_trait(binding, path: &RustTraitPath, visible: VisibleTraits)`. |
| `sources` reads mapped to `Source<SourceFiles>`, which does not hold the `SourceMap` | wrong owner | The map stays the `ModuleGraph`'s field `sources: &'s mut SourceMap`. `Source<SourceMap>` reborrows it (`SourceMap` has no lifetime, so `T: 'static` holds). `SourceFiles` keeps the module sources and text modules, and its methods take the map as an argument. |
| `&self` session queries became `&mut` (`src/cli/doc_pages.rs:184`, `src/cli/eval.rs:351`) | `names(&mut self)` | `ExpansionSession::reading(&self)` hands out `SessionReading` over `&Expansion`: `read`, `loads`, `defines`, `module_value` and `binding` stay `&self`. |
| 4.1 kinds summed to 266, not 238; `names.rs` listed twice | | Every request value is an object of its own. The kinds table is computed from the object list and summed to 303 in round 6; 311 in round 7. No file is listed twice. |
| Box per host call unmeasured | | Measured: 618,007 host calls on `macro_heavy` cost 88.7 million more instructions with a box (+6.8%), 39.3 million on `call_chain` (+3.6%). The design lends a stack facet instead (section 4.6). |
| Suspected file cycle `expansion.rs` → `prelude.rs` → `prelude_capture.rs` → `expansion.rs` | `Expansion::restored` | `Expansion` knows nothing of the prelude. The saved prelude is data in `state/saved/`; `PreludeInstall` in `expansion/` writes it into the groups; `PreludeCapture` and `PreludeBuild` in `prelude/` sit above `expansion/`. |
| Appendix: `project_modules` [ModuleQueries] counted 7 call sites | 906 call sites | Five of the seven were `Program::project_modules` in `src/lint/`, another function of the same name. The facet method has 2 (the `host_queries.rs` wrapper and its builtin dispatch), as the other host rows count: 901 in all. |
| The prototype worktree no longer exists | | The prototype is committed on the pushed branch `prototype-rm-e8fb` (`5a9b8f87c`); `cargo xtask prepush` passed on both of its commits. |

## 2. How methods are counted

- A type's methods are its inherent methods plus every method of every trait it implements, counted once per trait instantiation, whether the impl names the type or is a blanket impl that covers it (rm-fded). A generic method of one trait instantiation counts once, like `Iterator::map`.
- `Expansion` implements no trait. Its methods: `new`, `into_groups`, `reading`. Its fields: the nine groups and `ExpansionContext`, private to `expansion.rs` and its descendants from z03.
- A host implements `Host`, whose one method `lend` is provided, and receives `HostDispatch`'s `run_builtin` and `read_global` from one blanket impl: 3 trait methods. A group trait object (`dyn Warnings` and the seven others) implements `HostGroup` (an associated type, no method) and `Lent<H>` once per host: one `lend` per host, 3 in all. Section 4.6 gives every host's counts.
- A request type `R` implements `Request` (no method) and `Handled<Expansion>` (one method, `handle`), plus `Handled<Fixture>` in a unit test. It receives one method per context; no blanket impl gives it more. `Source<T>` is one generic type with one handler per owner, so each `Source<T>` instantiation receives one `handle`, and `Source::new`.
- `Handled<C, R: Request = Self>` names the request twice on purpose: a bound `X: Handled<C>` then does not elaborate `X: Request` into the form's environment, so `X::Answer` normalizes through `X`'s own impl. With `Request` as a supertrait, rustc lets the bound shadow the impl and the answer type cannot be used (rust-lang/rust#152409); the prototype hit this and compiles with the parameter. The source file states it in a comment, the one justified comment of `requests/handled.rs`.
- A kernel form is a unit type that implements `KernelFormKind<C>` (three associated functions, `in_expression`, `in_body`, `at_top_level`, with defaults) by an impl over `C` bounded by its own requests. In production `C` is only `Expansion`, so each kernel form receives three trait methods; a definition kind also implements `DeclaredDefinition<C>` (`round`, `lower`) for the declared state its `at_top_level` boxes: five. A scope value (`ExpansionContext`, `SourceFormScope`, `TypeNoteScope`) receives `within`. Section 9.1 counts every one of these.
- Non-private methods are those with a visibility, as `cargo xtask design-rules` reads them, plus every trait method. Sections 6 and 9 give both counts.
- Blanket impls in this design: `impl<C> KernelFormKind<C> for F where …` and `impl<C> DeclaredDefinition<C> for K where …` for each form and kind (counted above), and `impl<T: 'static> Request for Source<T>` and `impl<C> Request for DefinitionDeclaring<'_, C>`, which give no method. None covers `Expansion`.

## 3. The responsibilities of the stage

| # | Responsibility | Changes when | Folder |
| --- | --- | --- | --- |
| R1 | Offer the stage: expand a program, open a session, evaluate, classify and survey REPL input | the public API changes | `mod.rs`, `session/`, `assembly/` |
| R2 | Build the saved prelude when `knave` is built | the prelude's build changes | `prelude/` |
| R3 | Keep what expansion records, grouped by handoff | what is recorded changes | `state/` |
| R4 | Read and write the state for one call | a question over the state is added | `views/` |
| R5 | Say what a form may ask | a request is added | `requests/` |
| R6 | Lower expressions, body items, patterns and written types | a form is added | `expression/`, `body/`, `pattern/`, `types/`, `rust/` |
| R7 | Run a macro: prepare, run, admit, place; trial and head expansion; compile a macro on first use | the macro step changes | `macros/` |
| R8 | Expand a module body in two passes, one kind per definition | a definition kind is added | `module_body/` |
| R9 | Load modules and import their names; bind the names of failed definitions | loading or failure recovery changes | `modules/`, `failed/` |
| R10 | Lower and evaluate compile-time globals, check macro code and documented terms | compile-time evaluation changes | `compile_time/` |
| R11 | Answer each request for the one context, dispatch kernel forms by position, host the interpreter | a request or a position is added | `expansion/` |
| R12 | Word every diagnostic, read written syntax | wording or syntax changes | `problems/`, `shape/` |

## 4. The object model

### 4.1 Kinds of object

| Kind | Count |
| --- | ---: |
| form | 82 |
| request | 43 |
| value | 33 |
| view | 28 |
| existing | 20 |
| problems | 17 |
| owner | 15 |
| handlers | 13 |
| group | 11 |
| kind | 12 |
| facet | 8 |
| registry | 6 |
| trait | 6 |
| session view | 5 |
| operation | 3 |
| root | 3 |
| root view | 3 |
| context | 1 |
| host | 1 |
| temporary | 1 |
| total | 311 |

A **group** is plain data with public fields and no method but a constructor (rule 4). The **context**, `Expansion`, holds the groups with private fields and has its constructor and two handoffs (section 6). An **owner** keeps its fields private and has at most 7 non-private methods (rule 3). A **view** is built for one call from the fields it reads (rule 1) and never asks a request. A **form** or **kind** holds only its parts and is generic over its context, reaching the stage only through the requests in its bounds. A **request** is a value whose type is what a form may ask. **Handlers**, **registries** and **operations** are the impls written for the concrete `Expansion`. A **session view** or **root view** is built by a root over `&Expansion` or `&mut Expansion`. **Temporary** objects exist only during the migration.

### 4.2 The context and the requests

Lowering a form can apply a macro. The macro runs in the interpreter, whose code may expand a form, read a global or load a module, which expands that module's body. Whatever lowers a form must therefore pass mutable access to the whole state down one frame at a time, holding no borrow across the call. Design 1 chose forms generic over a context `C` that reach the stage only through what their bounds name. This design keeps that and makes the request the receiver, so the context carries nothing:

```rust
// requests/request.rs, requests/handled.rs, requests/scope_change.rs
pub(in crate::expand) trait Request {
    type Answer<'a>;
}

pub(in crate::expand) trait Handled<C, R: Request = Self> {
    fn handle(self, context: &mut C) -> R::Answer<'_>;
}

pub(in crate::expand) trait ScopeChange<C> {
    fn within<T>(self, context: &mut C, body: impl FnOnce(&mut C) -> T) -> T;
}

// expansion.rs, during the migration; section 6 gives the end state, with private fields
pub struct Expansion<'s> {
    pub(in crate::expand) bindings: ProgramBindings,
    pub(in crate::expand) macros: MacroRecords,
    pub(in crate::expand) values: CompileTimeValues,
    pub(in crate::expand) declarations: TypeDeclarations,
    pub(in crate::expand) modules: ModuleGraph<'s>,
    pub(in crate::expand) reports: Reports,
    pub(in crate::expand) failed: FailedDefinitions,
    pub(in crate::expand) limits: ExpansionLimits,
    pub(in crate::expand) records: SessionRecords,
    pub(in crate::expand) context: ExpansionContext,
}

// expansion/lowering/expression_selection.rs
impl<'s> Handled<Expansion<'s>> for ExpressionLowering<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) -> Result<Expr, Diagnostic> {
        // classify the head; a kernel head runs KernelForms with InExpression
    }
}
```

A form names what it asks and nothing else, and a unit test drives it with a fixture context that handles only those requests (the prototype's `NumberContext` drives `IfForm`):

```rust
impl<C> KernelFormKind<C> for IfForm
where
    for<'f> RecoveredLowering<'f>: Handled<C>,
{
    fn in_expression(shape: &Shape, context: &mut C) -> Result<ExprKind, Diagnostic> {
        let condition = RecoveredLowering(shape.item(1)?).handle(context)?;
        // ...
    }
}
```

43 requests, by sort (three of them operations) (7 view requests, the generic `Source<T>`, `Current`, and recursive requests):

- **Recursive requests**: a value in `requests/<sort>/` (`TypeLowering(form)`, `MacroApplication(call)`, `ModuleLoading(path, span)`, `Interpretation(call)`), answering a `Result` of what it lowers, loads or runs. Its handler in `expansion/` builds the form or registry and runs it with the concrete context. The value depends only on its answer type.
- **View requests**: a unit value beside its view in `views/` (`NameResolution`, answering `NameResolver<'a>`). Its handler in `expansion/views/` is one struct literal over the groups' fields. The view holds the logic and never asks a request. A view a request hands out holds at most one `&mut` owner (`MacroInput`: `Scopes`; `MacroOutput`: `BudgetArena`; `ExpansionPlacement`: `MacroOrigins`); the others hold shared borrows only.
- **Operation requests**: `NameDefinition`, `ImportBinding` and `StructuralTraitChecking` in `requests/operations/`. Each answers a value (`Result<BindingId, Diagnostic>` or `Result<(), Diagnostic>`); its handler builds a view that writes several owners (`NameDefiner`, `ImportBinder`, `StructuralTraits`) and uses it inside the handler, so no request hands out `&mut` to more than one owner (rm-2fc2). Like a recursive request, an operation request can have a temporary handler during the migration.
- **`Source<T>`** answers `&mut T` for one owner `T` (section 4.3). **`Current`** answers `&ExpansionContext`.

`Interpretation` is new: the macro step, a global's evaluation and a documented term's accessor each run the interpreter, which needs the concrete host; round 5 left those forms no way to build one. Its handler `InterpreterRun` builds a `MacroHost` over the context.

### 4.3 Sources: one owner per request

`Source<T>` is one generic request; its 21 handlers in `expansion/sources.rs` are each one line naming one field of one group. No source lends a group, a map or a vector. Some owners are objects of this design (section 9); the others are today's types (`BindingArena`, `Scopes`, `ModuleRegistry`, `ProblemReport`, `TypeNote`, `SourceMap`), which this plan does not change.

```rust
impl<T: 'static> Request for Source<T> {
    type Answer<'a> = &'a mut T;
}

impl<'s> Handled<Expansion<'s>> for Source<ProblemReport> {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a mut ProblemReport {
        &mut expansion.reports.problems
    }
}

impl<'s> Handled<Expansion<'s>> for Source<SourceMap> {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a mut SourceMap {
        expansion.modules.sources
    }
}
```

| Owner | Group field | Users |
| --- | --- | ---: |
| `AnsweringMacros` | MacroRecords | 2 |
| `BindingArena` | ProgramBindings | 3 |
| `BudgetArena` | ExpansionLimits | 6 |
| `DeclaredEnums` | TypeDeclarations | 3 |
| `DeclaredNames` | FailedDefinitions | 4 |
| `DeclaredTraits` | TypeDeclarations | 4 |
| `EvaluatedForms` | SessionRecords | 3 |
| `ExpandedModules` | ModuleGraph | 2 |
| `RejectedDefinitions` | FailedDefinitions | 2 |
| `GlobalTable` | CompileTimeValues | 4 |
| `MacroTable` | MacroRecords | 5 |
| `ModuleNotes` | ModuleGraph | 3 |
| `ModuleRegistry` | ModuleGraph | 6 |
| `ProblemReport` | Reports | 14 |
| `RecordedInputs` | SessionRecords | 4 |
| `Scopes` | ProgramBindings | 10 |
| `SourceFiles` | ModuleGraph | 3 |
| `SourceMap` | ModuleGraph (`sources: &'s mut SourceMap`, reborrowed) | 3 |
| `TraitPaths` | TypeDeclarations | 1 |
| `TypeNote` | Reports | 4 |
| `PreludeSnapshot` | ModuleGraph | 1 (`Expander`, holding the loaded prelude) |

### 4.4 Scope changes

Three values change part of the state around a body and undo the change after it. Each implements `ScopeChange<Expansion>` in `expansion/scopes.rs`; a form names `SourceFormScope: ScopeChange<C>` and calls `scope.within(context, |context| ...)`, so no form writes a restore by hand (today eight do).

| Scope change | Enters | Leaves | Users |
| --- | --- | --- | ---: |
| `ExpansionContext` | replaces the context (module, phase, macro depth, nesting, introductions) with the given one | puts the old context back | 8 plus the handlers |
| `SourceFormScope` | opens a top-level form's or a source form's budget and marks the recovered errors | settles the recovered errors and closes the budget | 4 |
| `TypeNoteScope` | hides or freshens the "this names a type" note | restores the note | 5 |

A form gets the next context from the current one: `let inner = Current.handle(context).in_module(module); inner.within(context, |context| ...)`.

### 4.5 Registries: one arm per new case, no catch-all

`KernelForms` is the one match over kernel forms. It has 29 arms, one per leaf variant of `KernelForm` (`Borrow(_)` and `Collection(_)` bind their inner kind, which the form reads from its shape), naming 28 types: `RowDefinition<MismatchHelpForm>` and `RowDefinition<TextViewForm>` share the generic kind. It runs the position's operation on the form's type:

```rust
pub(in crate::expand) trait KernelOperation<'s> {
    type Output;
    fn run<K: KernelFormKind<Expansion<'s>>>(self) -> Self::Output;
}

impl KernelForms {
    pub(in crate::expand) fn run<'s, O: KernelOperation<'s>>(kernel: KernelForm, operation: O) -> O::Output {
        match kernel {
            KernelForm::Expression(ExpressionForm::Control(ControlForm::If)) => operation.run::<IfForm>(),
            KernelForm::Definition(DefinitionForm::Def) => operation.run::<ValueDefinition>(),
            KernelForm::Local => operation.run::<Let>(),
            // one arm per variant, no `_`
        }
    }
}

pub(in crate::expand) trait KernelFormKind<C> {
    fn in_expression(shape: &Shape, context: &mut C) -> Result<ExprKind, Diagnostic>;
    fn in_body(shape: &Shape, place: BodyPlace<'_>, context: &mut C) -> Result<Vec<BodyItem>, Diagnostic>;
    fn at_top_level(written: WrittenDefinition, context: &mut C) -> Result<TopLevelItem<C>, Diagnostic>;
}
```

Each method has a default: `in_expression` reports a misplaced form, `in_body` lowers the form as one expression item, `at_top_level` answers `TopLevelItem::NotADefinition`. The defaults name no request, so the trait carries no bound. `BodyPlace` (the rest of the body and the use sites), `WrittenDefinition`, `TopLevelItem` and `LoweringRound` sit in `requests/` beside the trait, below every form. The positions are the operations `InExpression`, `InBody` and `AtTopLevel`. Their registries match only the classified head, never a leaf variant: `ExpressionSelection` (symbol, literal, field keyword, kernel form, call), `BodyItemSelection` (kernel form or not) and `TopLevelSelection` (kernel form or not). `PatternSelection` and `TypeSelection` match the pattern head and the written type head, one arm per variant. So:

- a new kernel expression form, definition kind or module item is its file and one arm of `KernelForms`;
- a new written type or pattern is its file and one arm of `TypeSelection` or `PatternSelection`;
- a new position is a new operation and a new method of `KernelFormKind` with a default.

A declared definition needs no second match. A kind's `at_top_level` builds the kind's own value with the parts it declared and answers `TopLevelItem::Declared(Box<dyn DeclaredDefinition<C>>)`; the kind implements `DeclaredDefinition<C>`, and `ModuleBody` lowers each in `LoweringRound::ORDER` by asking its round. The box is one allocation per top-level definition: at most 468 per corpus entry, about 67,000 instructions at the 143 measured per box, against about a billion per entry.

### 4.6 The interpreter's host

Today `Host` has eight getters, each returning `Option<&mut dyn Facet>`, which forces one value to implement every facet; `MacroHost` would carry all eight, 9 non-private methods with `new`. This design puts the request-as-receiver pattern on the host as well. `Host` has one method, generic over the group, and each group handles its own lending per host, the way the Rust compiler's proc-macro bridge dispatches each typed request to the server method for it:

```rust
// interpret/host_group.rs, interpret/lent.rs, interpret/host.rs
pub trait HostGroup {
    type Facet<'f>: ?Sized;
}

impl HostGroup for dyn Warnings {
    type Facet<'f> = dyn Warnings + 'f;
}

pub trait Lent<H>: HostGroup {
    fn lend<T>(_host: &mut H, _use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T) -> Option<T> {
        None
    }
}

pub trait Host: Sized {
    fn lend<G: ?Sized + Lent<Self>, T>(&mut self, use_group: impl for<'f> FnOnce(&'f mut G::Facet<'f>) -> T) -> Option<T> {
        G::lend(self, use_group)
    }
}

// expansion/host/group_lending.rs
impl<'h, 's> Lent<MacroHost<'h, 's>> for dyn Warnings {
    fn lend<T>(host: &mut MacroHost<'h, 's>, use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T) -> Option<T> {
        Some(use_group(&mut WarningsFacet::new(&mut host.expansion.reports.problems)))
    }
}

// src/lint/rule_host.rs: a group the lint does not grant
impl Lent<RuleHost<'_>> for dyn ModuleQueries {}
```

`HostGroup`'s facet type carries the borrow's lifetime: `dyn Warnings` alone is `dyn Warnings + 'static`, and a facet that borrows the host is not `'static`. A built-in asks with `host.granted::<dyn Warnings, _>(|group| operations.warning.report(group))?`; `BuiltinHost::granted` turns `None` into today's refusal, which names the built-in. The 25 call sites of `granted` in `interpret/builtins/mod.rs` change that way in h01.

The eight bounds `dyn G: Lent<H>` are stated once. The built-in table becomes `BuiltinTable<H>`, whose rows are an associated constant of one impl bounded by the seven groups the built-ins use; one blanket impl gives every host the two calls the interpreter makes:

```rust
// interpret/host_dispatch.rs
pub trait HostDispatch {
    fn run_builtin(&mut self, call: BuiltinCall<'_>) -> Result<Value, Diagnostic>;
    fn read_global(&mut self, binding: BindingId, span: Span) -> Result<Value, Diagnostic>;
}

impl<H: Host> HostDispatch for H
where
    BuiltinTable<H>: BuiltinRows<H>,
    dyn GlobalValues: Lent<H>,
{ /* ... */ }
```

`Interpreter<'h, H: HostDispatch>` holds `&'h mut H`, so the interpreter is compiled once per host: `MacroHost`, `RuleHost`, and `PartialHost` in tests. Holding `&mut dyn HostDispatch` instead keeps one copy; branch `measure-rm-3f56` builds both into today's code, with `Expander` lending itself as h01 does, and section 12 gives the counts. The prototype writes the closure as `impl FnOnce(&mut Self::Facet<'_>)`, which elides to the same higher-ranked bound; the branch spells it out. The generic interpreter runs 4.5% fewer instructions on `macro_heavy` than main and the `dyn` one 3.6% more, so the design takes the generic one.

| Host | Methods today (non-private) | After h01 and h02 (non-private) |
| --- | ---: | ---: |
| `MacroHost` (round 6) | 9 (9) | 4 (4): `new`, `lend`, `run_builtin`, `read_global` |
| `RuleHost` | 23 (21): 7 inherent, `Host`'s 8, its four facets' 8 | 18 (16): 7 inherent, 3, the same facets' 8 |
| `PartialHost` (test) | 12 | 7 |
| `Expander` until h02 | 32 trait functions | 27: 3 plus the 24 facet functions it implements until h02 |

`RuleHost` implements its four facets itself, as today, and grants exactly the groups it grants today: global values, name comparison, source queries and warnings. Its 16 non-private methods are today's 21 less five, still over 7 when trait methods count; it implements its four facets itself, as today, and section 13 asks whether a lint-side item should split it. Lint rules are unchanged.

`MacroHost` holds `&mut Expansion` and nothing else. Six facets read the state without recursing and live in `views/facets/`; `GlobalValuesFacet` and `ExpansionCallbacksFacet` hold `&mut Expansion` and ask `EvaluatedGlobal`, `ModuleLoading`, `TrialExpansion` and `NameResolution`, so they live in `expansion/host/`, with the eight `Lent<MacroHost>` impls of `GroupLending`.

### 4.7 Recursion without a solver cycle

No request has a blanket handler, and `Expansion` implements no trait. To check `TypeLowering<'f>: Handled<Expansion>` the solver finds an impl with no where clause. The form that impl calls is generic, and it is instantiated with the concrete `Expansion`, so its bounds are checked the same way, each against an impl with no where clause. Kernel forms are `impl<C> KernelFormKind<C> for F where <F's requests>: Handled<C>`; proving `F: KernelFormKind<Expansion>` checks `F`'s requests against concrete handlers and stops. No proof leads back to itself, so there is no E0275, as in the type checker's concrete `ChildTyping` impl.

The prototype exercises four recursions through one context: a macro whose code expands a call to another macro (expression → `CallForm` → `MacroApplication` → interpreter → `MacroHost` → `ExpansionCallbacks::expand_call` → `MacroApplication`); a global read (macro → interpreter → `GlobalValues::global_value` → `EvaluatedGlobal` → interpreter); a module required from macro code (macro → `ExpansionCallbacks::require_module` → `ModuleLoading` → module body → `DefinitionDeclaring` → `ExpressionLowering`); and the migration path (`ExpressionLowering` → `CallForm` → `TypeLowering`, handled by a temporary handler → `Expander::over` → an unmoved method → a moved generic form → `ExpressionLowering`).

### 4.8 Lifetimes

`Expansion<'s>` owns its groups; only `ModuleGraph<'s>` holds the borrowed `&'s mut SourceMap`. A handler takes `&'a mut Expansion<'s>` and returns `Answer<'a>`. No answer names `'s`: `Source<T>` requires `T: 'static`, and `SourceMap` has no lifetime, so `Source<SourceMap>` reborrows the field for `'a`. `DefinitionDeclaring<'f, C>` holds `PhantomData<fn(&mut C)>`, and its answer `TopLevelItem<C>` holds `Box<dyn DeclaredDefinition<C>>` with the default `'static` object bound. `MacroHost<'h, 's>` holds `&'h mut Expansion<'s>`; a facet borrows from it for one call. During the migration `Expander<'s, E = Expansion<'s>>` holds `expansion: E` and `sources: PhantomData<&'s mut SourceMap>`; `Expander::over(&'e mut Expansion<'s>)` builds `Expander<'s, &'e mut Expansion<'s>>`, and field access through `self.expansion` auto-derefs. The prototype compiles these signatures at toy scale (section 4.11).

### 4.9 The layers and why no folder cycle

The stage root's folders form layers; each depends only on the ones before it:

1. `shape/` (written syntax) and `problems/` (wording);
2. `state/`: the groups and their owners, the saved prelude as data;
3. `requests/`: the traits (`Request`, `Handled`, `ScopeChange`, `KernelFormKind`, `DeclaredDefinition`), the types their signatures and the recursive and operation requests' answers name (`WrittenDefinition`, `BodyPlace`, `RestOfBody`, `DefinitionContext`, `TopLevelItem`, `LoweringRound`, `DefinitionHead`), and the request values;
4. `views/`: names, heads, macro views, declarations, modules, facets, with the view requests that implement `Request`; a view reads state and never asks;
5. the forms: `types/`, `rust/`, `body/`, `pattern/`, `expression/`, `macros/`, `failed/`, `modules/`, `compile_time/`, `module_body/`;
6. `expansion/`: `Expansion`, every handler, every registry, the scope changes, the sources, the host, the prelude install;
7. the roots: `mod.rs`, `session/`, `assembly/`, `prelude/`.

A recursive request breaks what would be a cycle: a form depends on the request value, the handler in `expansion/` depends on the form, and the run-time call back into the form goes through the trait impl, which no file names by path. `check_design.py` builds the file graph from every object's uses, bounds and asks in section 9.2, from each request's answer type in section 10, from each trait a kind of object implements (`Request`, `Handled`) and from today's imports of every file that stays, then checks the file graph and, at every folder, the graph of its child folders and files.

`check_design.py` reruns this check on the report's own tables and today's imports (`TodayImports` maps each kept file's `use` lines onto the tree, after dropping what only `impl Expander` blocks use). It drops imports of `Expander`, `ExpansionTables` and `PendingItem` from files that are not roots, because s02, s04 and m26 remove those names, and it prints each file it drops one from. Result on this report: 0 file cycles and 0 sibling-folder cycles at every one of the 57 folder levels.

Modelling `PreludeState`'s real dependencies, the groups it serializes, showed a sibling cycle round 6's data hid: `ModuleGraph` holds the pending prelude while the prelude names the graph's tables, and the groups hold read-back types from the same `state/saved/` folder. This design puts `PreludeState` and the tables it serializes in `state/modules/saved_prelude/`, under the graph that holds it, leaves the read-back types the groups keep in `state/saved/`, and moves `SavedPrelude`, which builds the prelude for `build.rs`, to `prelude/`.

### 4.10 Why no object is a god object

- `Expander` holds an `Expansion` and offers seven entry points of at most three lines. It decides nothing.
- `Expansion` holds the nine groups and the context value and has three methods: its constructor and the two handoffs. Only `expansion/` reads its fields.
- The most named request, `NameResolution`, is named by 35 of 311 objects; the median request by 2. The most named type is the trait `Handled`, in the bounds of 109 objects; it has one method and no state. The most used object that is not a trait, `Source`, is used by 47.
- Only `expansion/` and the roots name `Expansion`, and only `expansion/` reads its fields; no form, kind, view or owner does.
- Every group has public fields and only its constructor; every owner has private fields and at most 7 non-private methods.

### 4.11 The prototype

Branch `prototype-rm-3f56`, folder `prototypes/expansion-7/`: round 6's standalone crate (its own `[workspace]`) with this round's changes. `cargo test` runs 19 tests, `cargo clippy --all-targets` is clean under the repository's `clippy.toml`, and its file-graph check (`deps.py`) finds no file cycle and no sibling-folder cycle. Beyond what round 6 compiled, it compiles:

- the host of section 4.6: `HostGroup`, `Lent<H>` with a provided refusing `lend`, `Host` with one provided method, and `HostDispatch` with one blanket impl that states the bounds once; `MacroHost` lending stack facets in `expansion/host/group_lending.rs`; `RuleHost` granting warnings and refusing the other groups with empty impls; `PartialHost` deciding at run time; the interpreter run over each, generic and through `&mut dyn HostDispatch`, and a refusal that names the built-in;
- `Expansion` with private fields, read only inside `expansion/`, and the roots reaching state through `Source<T>`, `into_groups` and `reading`;
- a migration holder, `FieldBoundForm` over `&mut Expansion`, that asks a moved view (`NameResolution`) and calls an unmoved method through `Expander::over`, and a test that reads state through `Source<T>` in place of a field.

Round 6's recursions (section 4.7) still run through the new host. The holder is `#[cfg(test)]` in the prototype, because no prototype path builds it. Branch `measure-rm-3f56` (`3de567973`, `37ecaf446`) builds h01's shape into today's interpreter, lint and `Expander`, with `Expander` lending itself and no stack facets, which come in h02: it passes the 126 `interpret` unit tests, the 99 `lint` unit tests and clippy, and `impl Lent<RuleHost<'_>> for dyn Warnings` compiles across the crate boundary.

## 5. The checks

Every row reruns from `design/rm-3f56/` on `prototype-rm-3f56` (header).

| Check | Result | Script |
| --- | --- | --- |
| Functions of `Expander` placed | 405 of 405 (373 inherent, 32 trait) on `59561cea0`, 0 missing, 0 duplicate | `inventory.py`, `design_data.py` |
| Call sites counted | 902 | appendix |
| Field reads and writes | 396 inside `Expander`'s functions; 30 outside them in production, 28 found by `outside_uses.py` and 2 multi-line reads it misses (`session.rs:186`, `:220`), found by reading; 12 in tests (section 7) | `field_reads.py`, `outside_uses.py` |
| File cycles; sibling-folder cycles | 0; 0 | `check_design.py` |
| Methods `Expansion` receives | 3 (`new`, `into_groups`, `reading`); no trait impl | |
| Objects that read `Expansion`'s fields in the end state | 26, all in `expansion/` | |
| Requests that hand out `&mut` to more than one owner | 0 | |
| Objects over 20 methods or 10 fields, counting trait methods | 0 | section 9.1 |
| Objects over 7 non-private methods counting trait methods | 0 (`MacroHost` 4) | section 9.1 |
| Requests named by more than half of the objects | 0 | |
| End-state files over 150 production lines | 0 (largest `expansion/lowering/expression_selection.rs`, 145) | `check_design.py` |
| Folders with fewer than two files | 0 | `check_design.py` |
| Builds naming an object built later, outside a rule of section 11.4 | 0 of 89 (124 under a rule, listed by rule) | `check_design.py` |
| Calls from an object moved before the function it calls, with no request to carry them | 0 of 73 | `check_design.py` |
| Builds where `Expander`'s fields or inherent or non-private methods rise | 0 | `migration_counts.py` |
| Temporary handlers | 25 requests; at most 21 live; none after l03 | `migration_counts.py` |
| Functions over 3 arguments after their build | 0 (section 11.3) | |

The counts of each object are proposals its build confirms with `cargo xtask design-rules`, as in design-typechecker-3. The scripts check this report's data, not compiled code.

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

## 7. The state and every read of it

### 7.1 The groups, named for their handoffs

| Field of `Expansion` | Group | Holds | Written by | Handed to |
| --- | --- | --- | --- | --- |
| `bindings` | `ProgramBindings` | `Scopes`, `BindingTable`, `BindingArena` | definition and import, in both passes of every module | `ProgramAssembly` (the `Program`'s bindings and scopes, the lint's macro references and used imports) and `PreludeCapture` |
| `macros` | `MacroRecords` | `MacroTable`, `MacroOrigins`, `AnsweringMacros`, `SavedValues<Closure>` | the registration pass and every macro step | `ProgramAssembly` (call origins, ready macros) and `PreludeCapture` |
| `values` | `CompileTimeValues` | `GlobalTable`, `CompileTimeChecks`, `FailedGlobals`, `SavedDefinitions`, `SavedValues<Value>` | the registration pass and compile-time evaluation | `ProgramAssembly` (compile-time roots, pending definitions) and `PreludeCapture` |
| `declarations` | `TypeDeclarations` | `DeclaredTraits`, `DeclaredEnums`, `TraitPaths`, `StructuralPathClaims` | the registration pass of `trait`, `enum`, `struct` and `rust-trait` | the lowering pass, `ProgramAssembly` (the lint's member tables) and `PreludeCapture` |
| `modules` | `ModuleGraph<'s>` | `&'s mut SourceMap`, `ModuleRegistry`, `SourceFiles`, `ModuleNotes`, `ExpandedModules`, `HiddenModuleWarnings`, `PreludeSnapshot` | module loading and the end of each module body | `ProgramAssembly` (modules in load order), the session and `PreludeCapture` |
| `reports` | `Reports` | `ProblemReport`, `RecoveredErrors`, `TypeNote` | every form that fails or warns | `DiagnosticHandOver` (the diagnostics of every entry point and the program's warnings) |
| `failed` | `FailedDefinitions` | `DeclaredNames`, `RejectedDefinitions`, `DuplicateDefinitions` | the macro step (`declare-definition`) and failed definitions | name definition in the same module body, and `DocumentedTermCheck` |
| `limits` | `ExpansionLimits` | `BudgetArena` and the lowered-form count | every top-level form and macro step | `ProgramAssembly` (`ExpansionWork`) |
| `records` | `SessionRecords` | `RecordedInputs`, `EvaluatedForms` | definition of names and evaluation of written forms | the session's views and `classify` and `survey` |
| `context` | `ExpansionContext` | module, phase, macro depth, nesting depth, introductions | its `ScopeChange` impl, around one frame | every handler, read through `Current` |

The groups stay mutable for the whole run because modules load lazily: a `use` inside one module body loads and expands another, so registration and lowering interleave across modules and no group is frozen between two passes.

### 7.2 The reads inside `Expander`'s functions

The stage's functions read `Expander`'s fields 396 times on `59561cea0` (394 on round 6's `b6822b834`; `field_reads.py` counts both) (a read is `self.<field>` or `self.tables.<table>`, including the calls of the field's own methods). After the migration the only code that names a field of a group is in `expansion/` and the roots; every form, kind, view and owner reaches state through a request in its bounds or the dependencies its builder passed.

| Field today | Reads | Group | Owner | Reached through |
| --- | ---: | --- | --- | --- |
| `tables.bindings` | 54 | `bindings` | `BindingArena` | `Source<BindingArena>`; the views and handlers `BuiltinModule`, `DefiningCall`, `EnumRustClause`, `GlobalValuesFacet`, `ImportBinder`, `ImportedName` and others |
| `modules` | 38 | `modules` | `ModuleRegistry` | `Source<ModuleRegistry>`; the views and handlers `BuiltinModule`, `DefinitionScopes`, `ExpansionCallbacksFacet`, `ImportedName`, `ImportingModule`, `MacroInput` and others |
| `problems` | 31 | `reports` | `ProblemReport` | `Source<ProblemReport>`; the views and handlers `DiagnosticHandOver`, `HiddenModuleWarnings`, `ImportBinder`, `NameDefiner`, `ProgramAssembly`, `SourceFiles` and others |
| `tables.scopes` | 26 | `bindings` | `Scopes` | `Source<Scopes>`; the views and handlers `AnsweringMacros`, `BuiltinModule`, `ImportBinder`, `MacroInput`, `NameDefiner`, `PreludeCapture` and others |
| `tables` | 25 | split across the groups | split | the groups it splits into, in s02; the views and handlers `AnsweringMacros`, `ExpandedModules`, `FailedMacroUse`, `ImportBinder`, `ImportedName`, `NameDefiner` and others |
| `sources` | 20 | `modules` | `SourceMap` (the `ModuleGraph`'s borrowed field) | `Source<SourceMap>` for `MacroStep`, `ModuleLoad` and `Import`; `SourceFiles` takes the map as an argument; the views `DefiningCall`, `DiagnosticHandOver`, `ImportBinder`, `NameDefiner` and `SourceQueriesFacet` get `&SourceMap` from their builder; the roots `PreludeCapture` and `ProgramAssembly` read the field |
| `form_budgets` | 16 | `limits` | `BudgetArena` | `Source<BudgetArena>`; the views and handlers `ExpansionCallbacksFacet`, `MacroOutput` |
| `tables.globals` | 16 | `values` | `GlobalTable` | `Source<GlobalTable>`; the views and handlers `DefinitionOverFailed`, `FailedMacroUse`, `PatternHead`, `PreludeCapture`, `ProgramAssembly` |
| `tables.macro_origins` | 13 | `macros` | `MacroOrigins` | the views and handlers `ExpansionPlacement`, `ImportBinder`, `NameDefiner`, `OriginQueries`, `PreludeCapture`, `ProgramAssembly` and others |
| `phase` | 13 | `context` | `Current` | `Current` (read), the `ExpansionContext` scope change; the views and handlers `ExpansionCallbacksFacet`, `NameDefiner`, `NameResolver`, `TraitPaths` |
| `recovered` | 12 | `reports` | `RecoveredErrors` | the views and handlers `DiagnosticHandOver` |
| `tables.table` | 13 | `bindings` | `BindingTable` | the views and handlers `DefinitionOverFailed`, `ExpansionCallbacksFacet`, `ImportedName`, `NameComparisonFacet`, `NameResolver`, `PreludeCapture` and others |
| `tables.module_notes` | 12 | `modules` | `ModuleNotes` | `Source<ModuleNotes>`; the views and handlers `ModuleNotesFacet`, `PreludeCapture`, `ProgramAssembly` |
| `evaluated_forms` | 9 | `records` | `EvaluatedForms` | `Source<EvaluatedForms>` |
| `recorded_inputs` | 9 | `records` | `RecordedInputs` | `Source<RecordedInputs>`; the views and handlers `ImportBinder`, `NameDefiner` |
| `module_sources` | 9 | `modules` | `SourceFiles` | `Source<SourceFiles>`; the views `HiddenModuleWarnings`, `ImportingModule`, `SourceQueriesFacet`, `UsePath` |
| `declared_definitions` | 8 | `failed` | `DeclaredNames` | `Source<DeclaredNames>`; the views and handlers `BodyItemSelection`, `DeclaredNames`, `ExpansionCallbacksFacet` |
| `tables.macros` | 7 | `macros` | `MacroTable` | `Source<MacroTable>`; the views and handlers `MacroTable`, `PreludeCapture`, `ProgramAssembly` |
| `tables.trait_methods` | 6 | `declarations` | `DeclaredTraits` | `Source<DeclaredTraits>`; the views and handlers `ImportedName`, `ProgramAssembly` |
| `type_note` | 5 | `reports` | `TypeNote` | `Source<TypeNote>` |
| `text_modules` | 5 | `modules` | `SourceFiles` | `Source<SourceFiles>`; the views and handlers `ImportingModule`, `MacroInput`, `ModuleQueriesFacet` |
| `expansion_depth` | 5 | `context` | `Current` | `Current` (read), the `ExpansionContext` scope change |
| `current_module` | 5 | `context` | `Current` | `Current` (read), the `ExpansionContext` scope change; the views and handlers `ImportingModule`, `UnboundName` |
| `tables.variant_fields` | 4 | `declarations` | `DeclaredEnums` | `Source<DeclaredEnums>`; the views and handlers `DeclaredEnums` |
| `tables.expanded` | 4 | `modules` | `ExpandedModules` | `Source<ExpandedModules>`; the views and handlers `ExpandedModules`, `RustLeafClauses` |
| `reported_hidden_modules` | 4 | `modules` | `HiddenModuleWarnings` | the views and handlers `HiddenModuleWarnings` |
| `nesting_depth` | 3 | `context` | `Current` | `Current` (read), the `ExpansionContext` scope change; the views and handlers `ExpressionSelection` |
| `rejected_definitions` | 3 | `failed` | `RejectedDefinitions` | `Source<RejectedDefinitions>`, asked by `Body` and `ExpressionSelection` |
| `tables.global_macros` | 3 | `macros` | `AnsweringMacros` | `Source<AnsweringMacros>`; the views and handlers `AnsweringMacros` |
| `tables.trait_paths` | 3 | `declarations` | `TraitPaths` | `Source<TraitPaths>`; the views and handlers `TraitPaths` |
| `expansion` | 2 | `limits` | `BudgetArena` | `Source<BudgetArena>`; the views and handlers `ExpressionSelection`, `ProgramAssembly` |
| `saved_definitions` | 2 | `values` | `SavedDefinitions` (field `saved_definitions`) | the roots `ProgramAssembly` (pending definitions) and `PreludeInstall` read the field |
| `introductions` | 2 | `context` | `Current` | `Current` (read), the `ExpansionContext` scope change |
| `tables.order` | 2 | `modules` | `ExpandedModules` | `Source<ExpandedModules>`; the views and handlers `ProgramAssembly` |
| `duplicate_definitions` | 2 | `failed` | `DuplicateDefinitions` | the views and handlers `DuplicateNote` |
| `tables.enum_variants` | 2 | `declarations` | `DeclaredEnums` | `Source<DeclaredEnums>` |
| `saved_globals` | 1 | `values` | `SavedValues<Value>` (field `saved_values`) | `GlobalEvaluation` reads it through `CompileTimeHandlers`, which passes it with the `GlobalTable` |
| `saved_macros` | 1 | `macros` | `SavedValues<Closure>` (field `saved`) | `MacroClosureLookup` reads it through `MacroHandlers`, which passes it with the `MacroTable` |
| `tables.structural_path_claims` | 1 | `declarations` | `StructuralPathClaims` | the views and handlers `StructuralTraitChecking` |
| total | 396 | | | |

### 7.3 The reads, writes and calls outside `Expander`'s functions (rm-9c8c)

Three files besides `Expander`'s own read or write its fields in production code, 30 times. Every one goes in s04, when the groups move into `Expansion`: from then on each file holds an `Expansion` and reads its groups as a root, or goes through a request; no code outside `Expander` reads an `Expander` field at any later build.

| File | Line | Access today | At s04 | End state |
| --- | ---: | --- | --- | --- |
| `session.rs` | 43 | `sources.add` | `self.expansion.modules.sources.add` | `SessionSources::add` (q01) |
| `session.rs` | 52 | `sources.add_inside` | the same field | `SessionSources::add_inside` (q01) |
| `session.rs` | 56 | `sources.file` | the same field | `SessionReading::read`, over `&Expansion` (q01) |
| `session.rs` | 99 | `sources.file(...).text()` | the same field | `SessionEntries::runner_forms`, through `Source<SourceMap>` (q01) |
| `session.rs` | 109 | `modules.get` | `self.expansion.modules.registry.get` | `EntryScope::of(record)` (q01) |
| `session.rs` | 126 | `modules.get` | the same field | `EntryScope::of(record)` (q01) |
| `session.rs` | 140 | `modules.find` | the same field | `SessionReading::loads` (q01) |
| `session.rs` | 149 | `tables.module_notes.log().checkpoint()` | `self.expansion.modules.notes` | `SessionEntries::entry_lowered_in`, through `Source<ModuleNotes>` (q01) |
| `session.rs` | 175 | `modules.get` | the registry field | `EntryScope::of(record)` (q01) |
| `session.rs` | 181 | `evaluated_forms.is_definition` | `self.expansion.records.evaluated` | `SessionReading::defines` (q01) |
| `session.rs` | 185 | `modules.find` | the registry field | `SessionReading::module_value` (q01) |
| `session.rs` | 186 | `modules.get(module).exported` | the registry field | `SessionReading::module_value` (q01) |
| `session.rs` | 202 | `tables.scopes.fresh` | `self.expansion.bindings.scopes` | `SessionLowering::hide_type`, through `Source<Scopes>` (q01) |
| `session.rs` | 220 | `modules.find` (the prelude) | the registry field | `SessionLowering::prelude` (q01) |
| `session.rs` | 232 | `modules.get` | the registry field | `EntryScope::of(record)` (q01) |
| `session.rs` | 253 | `current_module.replace` (write) | the `ExpansionContext` scope change | the same, in `SessionLowering` (q01) |
| `session.rs` | 255 | `current_module =` (write) | the same `within`, which restores it | the same |
| `session.rs` | 265 | `tables.bindings.add`, `set_origin` | `self.expansion.bindings.arena` | `SessionEntries::introduced_global`, through `Source<BindingArena>` (q01) |
| `prelude_state.rs` | 139 | `modules` (install records) (write) | `PreludeInstall` writes `expansion.modules.registry` | `PreludeInstall` |
| `prelude_state.rs` | 140 | `saved_definitions =` (write) | `PreludeInstall`: `values.saved_definitions` | `PreludeInstall` |
| `prelude_state.rs` | 141 | `saved_macros =` (write) | `PreludeInstall`: `macros.saved` | `PreludeInstall` |
| `prelude_state.rs` | 142 | `saved_globals =` (write) | `PreludeInstall`: `values.saved_values` | `PreludeInstall` |
| `prelude_state.rs` | 143 | `tables =` (write) | `PreludeInstall`: each group from its own saved part | `PreludeInstall` |
| `prelude_state.rs` | 144 | `tables.module_notes.adopt` (write) | `ModuleNotes::adopt` in `PreludeInstall` | `PreludeInstall` |
| `prelude_state.rs` | 145 | `tables.bindings.adopt_saved` (write) | `BindingArena::adopt_saved` in `PreludeInstall` | `PreludeInstall` |
| `prelude_state.rs` | 146 | `tables.table.adopt_saved` (write) | `BindingTable::adopt_saved` in `PreludeInstall` | `PreludeInstall` |
| `prelude_state.rs` | 147 | `tables.macro_origins =` (write) | `PreludeInstall`: `macros.origins` | `PreludeInstall` |
| `prelude_state.rs` | 148 | `tables.restore_lowered_globals()` (write) | `GlobalTable::restore_lowered` in `PreludeInstall` | `PreludeInstall` |
| `saved_prelude/lone_prelude_module.rs` | 55 | `expander.problems.take_warnings()` | `expansion.reports.problems` | `DiagnosticHandOver` (z01) |
| `saved_prelude/lone_prelude_module.rs` | 63 | `mem::take(&mut expander.tables)` | the module keeps the `Expansion` | `LonePreludeModule` reads its groups |

The `Expander` methods their production code calls today, 23 calls of 14 methods: from s04 each goes through `Expander::over(&mut self.expansion)` until the method moves, then through its request.

| Caller | Method today | Calls | After |
| --- | --- | ---: | --- |
| `session.rs` `open` | `load_source_module` | 1 | `SourceModuleLoading` |
| `session.rs` `open`, `collect_diagnostics` | `take_diagnostics` | 2 | `DiagnosticHandOver` |
| `session.rs` `expression`, `expression_in`, `prelude_expression` | `lower_expr` | 3 | `ExpressionLowering`, from `SessionLowering` |
| `session.rs` `task_runner_entry`, `entry_lowered_in` | `lower_body` | 2 | `BodyLowering`, from `SessionEntries` |
| `session.rs` `runner_forms`, `expression_in` | `load_module` | 2 | `ModuleLoading`, from `SessionEntries` and `SessionLowering` |
| `session.rs` `expression_in` | `within_top_level_form` | 1 | the `SourceFormScope` scope change |
| `session.rs` `check_library_examples` | `load_source_module` | 1 | `SourceModuleLoading`, from `SessionEntries` |
| `session.rs` `entry_lowered_in` | `check_documented_terms` | 1 | `DocumentedTermChecking` |
| `session.rs` `binding` | `term_binding` | 1 | `TermLookup`, from `SessionReading` |
| `session.rs` `names_a_value_and_a_type` | `namespace_binding` | 1 | `TermLookup`, from `SessionLowering` |
| `session.rs` `hide_type` | `define_local` | 1 | `NameDefinition`, from `SessionLowering` |
| `session.rs` `finish` | `into_program` | 1 | `ProgramAssembly` |
| `prelude_state.rs` `build` | `new`, `capture_prelude` | 2 | `PreludeBuild::state`: `Expansion::new`, then `PreludeCapture` |
| `prelude_state.rs` `install` | `add_prelude_sources` | 1 | `SourceFiles::add_prelude_sources`, in `PreludeInstall` |
| `saved_prelude/lone_prelude_module.rs` `expansion` | `new`, `load_module`, `take_diagnostics` | 3 | `Expansion::new`, `ModuleLoading`, `DiagnosticHandOver` |

The session's public API moves to views (q01): `session.expression(form)` becomes `session.lowering().expression(form)`. The read-only queries stay `&self`: `session.reading().loads(path)` at `src/cli/doc_pages.rs:184` and `session.reading().defines(span)` at `src/cli/eval.rs:351` keep a shared session.

#### Files that hold `&mut Expander` without implementing it

`outside_uses.py` lists every production use of `Expander` outside its impls. Besides `session.rs`, `prelude_state.rs` and `lone_prelude_module.rs` above, seven files hold an `Expander` and call its methods, and one calls a static method. An `Expander` method builds each holder from itself (`TextViewForm::new(self, form)`). From s04 each holder holds `&'e mut Expansion<'s>` in place of `&'e mut Expander<'s>`, and the `Expander` method that builds it passes `&mut *self.expansion`, inside `Expander`'s own impl. The holder then reaches a method that has not moved through `Expander::over(self.expansion).method(...)`, and a moved one through its request, so it never reads a field of `Expander`.

| File | Holder (its build) | Calls today, line: method (build that moves it) | From that build the holder calls |
| --- | --- | --- | --- |
| `field_bound_form.rs` | `FieldBoundForm` (t03) | 26: `kind` (v01); 46: `lower_type` (t03) | v01: `NameResolution.handle(self.expansion).kind(binding)`; t03 is its own build: a generic form with `TypeLowering` in its bounds |
| `text_view.rs` | `TextViewForm` (m15) | 29, 30: `lower_type` (t03) | m15 is its own build: a generic form asking `TypeLowering`, temporarily handled until t03 |
| `mismatch_help.rs` | `MismatchHelpForm` (m15) | 28, 29: `lower_type` (t03) | as `TextViewForm` |
| `declared_rows.rs` | `RowForm` (m15) | none; it passes the `Expander` to the two forms above | m15: generic over `C`, passing the context |
| `expression/collection_lowering.rs` | `CollectionLowering` (e03) | 33, 44, 51, 52, 62: `lower_expr` (e06) | e03 is its own build: a generic form asking `ExpressionLowering`, temporarily handled until e06 |
| `type_expr/kernel_application.rs` | `KernelApplication` (t01) | 23: `lower_function_type`, 24: `lower_reference_type`, 25: `lower_where`, 26: `lower_with_type` (all t01); 41: `lower_type` (t03) | t01 is its own build: it calls the four type forms it moves with and asks `TypeLowering` |
| `module_body/pending_item.rs` | `PendingItem::lower` (replaced in m26) | 69: `lower_struct` (m18), 70: `lower_enum` (m20), 71: `lower_trait` (m22), 72: `lower_rust_trait` (m25), 73: `lower_rust_type` (v10) | v10: the rust-type arm calls `RustTypeLowering` with the expansion; m18, m20, m22 and m25 each remove their arm (section 11.2) |
| `rust_clauses.rs` | the clause code that stays in the file | 71: `Expander::where_binders` (r01) | r01 moves the function and the calling code into `RustLeafClauses` together |

#### Tests that read `Expander`'s fields

Twelve test lines in eight files read a field of an `Expander`. From s04 each test builds an `Expansion`, loads through `Expander::over(&mut expansion)` until l02 and through `SourceModuleLoading` after, and reads one owner through `Source<T>`, several through `reading()`, or the whole finished run through `into_groups()`. No test reads a field of `Expander` after s04.

| Test line | Reads today | From s04 |
| --- | --- | --- |
| `bindings.rs:126` | `expander.modules.get(module)` | `Source::<ModuleRegistry>` |
| `failed_definition.rs:253` | `expander.tables.globals` | `Source::<GlobalTable>` |
| `globals.rs:306` | `expander.tables.bindings` | `expansion.reading().bindings.arena` |
| `globals.rs:310`, `:311` | `expander.tables.globals.states`, `.values` | `Source::<GlobalTable>` (the test is in `GlobalTable`'s module) |
| `lint_records/macro_references.rs:177` | `&expander.tables` (table, arena, expanded, macros) | `expansion.into_groups()` |
| `notes_module.rs:64` | `&expander.modules` | `expansion.reading().modules.registry` |
| `prelude_state.rs:296` | `expander.tables.module_notes` | `Source::<ModuleNotes>` |
| `prelude_state.rs:304` | `&expander.modules` | `expansion.reading().modules.registry` |
| `prelude_state.rs:320` | `expander.tables.table` | `expansion.reading().bindings.table` |
| `saved_values.rs:124` | `expander.tables.macros` | `Source::<MacroTable>` |
| `session.rs:340` | `session.expander.modules` | `Source::<ModuleRegistry>` over `session.expansion` (q01: `session.reading()`) |

The test helpers that call `Expander` methods on an owned `Expander` (`bindings.rs`, `documented_terms.rs`, `globals.rs`, `host.rs`, `macro_value_limits.rs`, `notes_module.rs`, `prelude_state.rs`, `saved_values.rs`, `session.rs`, `classified_form.rs`, `module_survey.rs`, `top_level_form.rs`, `saved_definitions.rs`) call them through `Expander::over(&mut expansion)` from s04 and through requests once each method moves; `macro_call.rs`'s `Expander::point_at_call` tests move with x01. h01 rewrites `host.rs`'s getter tests to `lend::<dyn X, _>`, as branch `measure-rm-3f56` does.

## 8. The module tree

Every path is under `expand/src/expand/`. A folder groups objects that change together and hides what only they need; its module file holds the group or root of the folder, or only its `mod` lines. "Lines" are the production lines the file will hold: the objects' estimates plus what today's file keeps after its `Expander` impls and carved-out objects leave. Visibility: an item a sibling folder uses is `pub(in crate::expand)`; one only its parent uses is `pub(super)`; `mod.rs` re-exports the stage's public API (`Expander`, `ExpansionSession` and its views, `Program`, `PreludeState`, `SavedPrelude`, `PreludeBuild`, the classified and surveyed types).

Files that end because every function in them moves: `names.rs` (to the name views), `macro_function.rs` (`MacroAsFunction`, `MacroValue`), `module_loading.rs` (the loading and import forms), `introduced.rs` (`OriginQueries` and the name views), `top_level_form.rs` (`SourceFormScope`, `HeadExpansionRun`), `body_items.rs` (today's name of round 6's `misplaced_definition.rs`, which also took the body-item functions of `expression.rs`: `Body`, `BodyItemSelection`, `MisplacedDef`, `MisplacedStruct`, `SplicedDo`; its `module_level_problems.rs` moves to `problems/`), `module_body/pending_item.rs` (replaced by `TopLevelItem` and `Box<dyn DeclaredDefinition<C>>`), `expression.rs`, `type_expr.rs` and `compile_time_check.rs` (their `Expander` impls; the paths stay as module files).

**`expand/src/expand/`** groups the stage. Its module files declare the layers below: `problems/` and `shape/` (wording and written syntax), `state/` (what expansion records), `views/` (read and write views over the state, built for one call), `requests/` (what a form may ask), the form folders (`expression/`, `body/`, `pattern/`, `types/`, `rust/`, `macros/`, `failed/`, `modules/`, `compile_time/`, `module_body/`), `expansion/` (the context and every handler) and the roots (`mod.rs`, `session/`, `assembly/`, `prelude/`). A folder depends only on folders listed before it.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `assembly.rs` | module declarations | nothing | 0 |
| `body.rs` | module declarations | nothing | 0 |
| `compile_time.rs` | module declarations | nothing | 0 |
| `expansion.rs` | `Expansion`, module declarations | `Expansion` pub(in crate::expand); its fields private to `expansion/` | 95 |
| `expression.rs` | module declarations | nothing | 0 |
| `failed.rs` | module declarations | nothing | 0 |
| `macros.rs` | module declarations | nothing | 0 |
| `mod.rs` | `Expander` | `Expander` pub (the crate's API) | 95 |
| `module_body.rs` | `ModuleBody`, existing `module_body.rs`, module declarations | `ModuleBody` pub(in crate::expand) | 125 |
| `modules.rs` | module declarations | nothing | 0 |
| `pattern.rs` | module declarations | nothing | 0 |
| `prelude.rs` | module declarations | nothing | 0 |
| `problems.rs` | existing `problems.rs`, module declarations | nothing | 0 |
| `requests.rs` | module declarations | nothing | 0 |
| `rust.rs` | module declarations | nothing | 0 |
| `session.rs` | `ExpansionSession`, module declarations | `ExpansionSession` pub (the crate's API) | 45 |
| `shape.rs` | existing `shape.rs`, module declarations | nothing | 54 |
| `state.rs` | module declarations | nothing | 0 |
| `types.rs` | module declarations | nothing | 0 |
| `views.rs` | module declarations | nothing | 0 |

**`assembly/`** groups turning a finished `Expansion` into a `Program`.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `program.rs` | `Program`, from today's `mod.rs`, `ExpansionWork`, from today's `mod.rs` | nothing | 65 |
| `program_assembly.rs` | `ProgramAssembly` | `ProgramAssembly` pub(in crate::expand) | 31 |
| `program_entry.rs` | existing `program_entry.rs` | nothing | 6 |
| `shadowed_names.rs` | existing `shadowed_names.rs` | `ShadowedNames` pub (the crate's API, through `mod.rs`) | 47 |
| `top_level_lookup.rs` | existing `top_level_lookup.rs` | nothing | 42 |

**`body/`** groups body position: the body, a binder and `local`. It hides the rest-of-body cursor.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `body.rs` | `Body` | `Body` pub(in crate::expand) | 29 |
| `let_form.rs` | `Let` | `Let` pub(in crate::expand) | 15 |
| `written_binder.rs` | `WrittenBinder` | `WrittenBinder` pub(in crate::expand) | 21 |

**`compile_time/`** groups lowering, evaluating and checking compile-time globals.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `compile_time_check.rs` | `CompileTimeCheck`, existing `compile_time_check.rs` | `CompileTimeCheck` pub(in crate::expand) | 132 |
| `documented_terms.rs` | existing `documented_terms.rs`, module declarations | nothing | 82 |
| `global_evaluation.rs` | `GlobalEvaluation` | `GlobalEvaluation` pub(in crate::expand) | 27 |
| `global_lowering.rs` | `GlobalLowering` | `GlobalLowering` pub(in crate::expand) | 74 |

**`compile_time/documented_terms/`** groups checking the terms docstrings name.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `docstring_notes.rs` | existing `docstring_notes.rs` | nothing | 37 |
| `docstring_notes_lookup.rs` | `DocstringNotesLookup` | nothing | 13 |
| `documented_term_check.rs` | `DocumentedTermCheck` | `DocumentedTermCheck` pub(in crate::expand) | 31 |
| `noted_term.rs` | existing `noted_term.rs` | nothing | 7 |
| `noted_term_reading.rs` | `NotedTermReading` | nothing | 12 |
| `noted_terms.rs` | existing `noted_terms.rs` | nothing | 39 |
| `notes_module.rs` | existing `notes_module.rs` | nothing | 33 |

**`expansion/`** groups the context and every impl that reads its fields: the handlers of every request, the registries, the scope changes, the sources, the host and the prelude install. It hides the context's fields: they are private to `expansion.rs`, so only this folder reads them, and the roots get the groups only through `Expansion::into_groups` and `Expansion::reading`. Nothing outside the roots names this folder.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `groups.rs` | `ExpansionGroups` | `ExpansionGroups` pub(in crate::expand) | 25 |
| `host.rs` | `MacroHost`, module declarations | `MacroHost` pub(in crate::expand::expansion) | 20 |
| `lowering.rs` | module declarations | nothing | 0 |
| `reading.rs` | `ExpansionReading` | `ExpansionReading` pub(in crate::expand) | 15 |
| `runs.rs` | module declarations | nothing | 0 |
| `scopes.rs` | `ScopeHandlers` | `ScopeHandlers` pub(in crate::expand) | 45 |
| `sources.rs` | `SourceHandlers` | nothing | 131 |
| `views.rs` | module declarations | nothing | 0 |

**`expansion/host/`** groups the host's recursive facets, the eight `Lent<MacroHost>` impls and the interpreter run. It hides how each group's facet is built: the interpreter sees only `Host::lend`.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `expansion_callbacks_facet.rs` | `ExpansionCallbacksFacet` | `ExpansionCallbacksFacet` pub(in crate::expand::expansion) | 41 |
| `global_values_facet.rs` | `GlobalValuesFacet` | `GlobalValuesFacet` pub(in crate::expand::expansion) | 10 |
| `group_lending.rs` | `GroupLending` | nothing | 75 |
| `interpreter_run.rs` | `InterpreterRun` | nothing | 30 |

**`expansion/lowering/`** groups the position registries and the handlers that lower one form.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `body_item_selection.rs` | `BodyItemSelection`, `InBody` | nothing | 68 |
| `expression_selection.rs` | `ExpressionSelection`, `InExpression` | nothing | 145 |
| `kernel_forms.rs` | `KernelForms` | nothing | 48 |
| `kernel_operation.rs` | `KernelOperation` | nothing | 10 |
| `lowering_handlers.rs` | `LoweringHandlers` | nothing | 82 |
| `pattern_selection.rs` | `PatternSelection` | nothing | 26 |
| `top_level_selection.rs` | `AtTopLevel`, `TopLevelSelection` | nothing | 42 |
| `type_selection.rs` | `TypeSelection` | nothing | 11 |

**`expansion/runs/`** groups the handlers of the requests that run one step of the stage, a macro application, a module load, a failed definition's names, a compile-time evaluation, and the prelude install. Each builds the form its request names and runs it with the context; they change together when such a step is added. It hides which form answers each request. They are apart from `expansion/lowering/`, whose registries choose a form by its head.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `compile_time_handlers.rs` | `CompileTimeHandlers` | nothing | 52 |
| `failure_handlers.rs` | `FailureHandlers` | nothing | 32 |
| `macro_handlers.rs` | `MacroHandlers` | nothing | 82 |
| `module_handlers.rs` | `ModuleHandlers` | nothing | 52 |
| `prelude_install.rs` | `PreludeInstall` | nothing | 40 |

**`expansion/views/`** groups the handlers that build a view for one call.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `declarations.rs` | `DeclarationViewHandlers` | nothing | 42 |
| `macros.rs` | `MacroViewHandlers` | nothing | 52 |
| `names.rs` | `NameViewHandlers` | nothing | 42 |

**`expression/`** groups expression position. Its subfolders hide every form; `ExpressionSelection` in `expansion/lowering/` names them.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `call.rs` | module declarations | nothing | 0 |
| `kernel.rs` | module declarations | nothing | 0 |

**`expression/call/`** groups forms whose head is resolved: calls, variants, symbols, field keywords, macro values.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `call.rs` | `Call` | `Call` pub(in crate::expand) | 24 |
| `call_arguments.rs` | `CallArguments` | nothing | 25 |
| `field_keyword_call.rs` | `FieldKeywordCall` | `FieldKeywordCall` pub(in crate::expand) | 13 |
| `field_reader.rs` | `FieldReader` | `FieldReader` pub(in crate::expand) | 19 |
| `macro_value.rs` | `MacroValue` | nothing | 19 |
| `symbol_reference.rs` | `SymbolReference` | `SymbolReference` pub(in crate::expand) | 31 |
| `variant_call.rs` | `VariantCall` | nothing | 54 |

**`expression/kernel/`** groups the kernel expression forms, one file each, with the recur and try checks and the spliced `do`.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `borrow_form.rs` | `BorrowForm` | `BorrowForm` pub(in crate::expand) | 5 |
| `collection_lowering.rs` | `CollectionLowering`, existing `expression/collection_lowering.rs` | `CollectionLowering` pub(in crate::expand) | 65 |
| `deref_form.rs` | `DerefForm` | `DerefForm` pub(in crate::expand) | 5 |
| `do_form.rs` | `DoForm` | `DoForm` pub(in crate::expand) | 4 |
| `field_access_form.rs` | `FieldAccessForm` | `FieldAccessForm` pub(in crate::expand) | 8 |
| `field_label.rs` | `FieldLabel` | `FieldLabel` pub(in crate::expand) | 7 |
| `function_form.rs` | `FunctionForm` | `FunctionForm` pub(in crate::expand) | 27 |
| `if_form.rs` | `IfForm` | `IfForm` pub(in crate::expand) | 16 |
| `infer_form.rs` | `InferForm` | `InferForm` pub(in crate::expand) | 5 |
| `macro_form.rs` | `MacroForm` | `MacroForm` pub(in crate::expand) | 14 |
| `match_form.rs` | `MatchForm` | `MatchForm` pub(in crate::expand) | 25 |
| `new_form.rs` | `NewForm` | `NewForm` pub(in crate::expand) | 62 |
| `quote_form.rs` | `QuoteForm` | `QuoteForm` pub(in crate::expand) | 4 |
| `recur_arguments.rs` | `RecurArguments` | nothing | 55 |
| `recur_check.rs` | existing `recur_check.rs` | nothing | 112 |
| `recur_form.rs` | `RecurForm` | `RecurForm` pub(in crate::expand) | 7 |
| `rust_leaf_form.rs` | `RustLeafForm` | `RustLeafForm` pub(in crate::expand) | 14 |
| `spliced_do.rs` | `SplicedDo` | nothing | 11 |
| `try_check.rs` | existing `try_check.rs` | nothing | 41 |
| `try_form.rs` | `TryForm` | `TryForm` pub(in crate::expand) | 5 |

**`failed/`** groups the forms that bind the names of a failed definition or body item.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `failed_body_definitions.rs` | `FailedBodyDefinitions` | `FailedBodyDefinitions` pub(in crate::expand) | 65 |
| `failed_definers.rs` | `FailedDefiners` | `FailedDefiners` pub(in crate::expand) | 59 |

**`macros/`** groups the macro step's forms: the step, the application, trial and head expansion, compiling a macro, macros as functions.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `answering_macro_search.rs` | `AnsweringMacroSearch` | `AnsweringMacroSearch` pub(in crate::expand) | 17 |
| `expansion_checkpoint.rs` | `ExpansionCheckpoint` | nothing | 20 |
| `head_expansion_run.rs` | `HeadExpansionRun` | `HeadExpansionRun` pub(in crate::expand) | 37 |
| `macro_application_run.rs` | `MacroApplicationRun` | `MacroApplicationRun` pub(in crate::expand) | 28 |
| `macro_as_function.rs` | `MacroAsFunction` | `MacroAsFunction` pub(in crate::expand) | 44 |
| `macro_call.rs` | `MacroCall`, existing `macro_call.rs` | nothing | 86 |
| `macro_closure_lookup.rs` | `MacroClosureLookup` | `MacroClosureLookup` pub(in crate::expand) | 25 |
| `macro_compilation.rs` | `MacroCompilation` | `MacroCompilation` pub(in crate::expand) | 47 |
| `macro_step.rs` | `MacroStep` | nothing | 63 |
| `macro_value_limits.rs` | existing `macro_value_limits.rs` (test only) | nothing | 0 |
| `returned_arguments.rs` | existing `returned_arguments.rs` | nothing | 78 |
| `trial_expansion_run.rs` | `TrialExpansionRun` | `TrialExpansionRun` pub(in crate::expand) | 29 |

**`module_body/`** groups a module body's two passes. It hides the passes.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `kinds.rs` | module declarations | nothing | 0 |
| `module_body_expansion.rs` | `ModuleBodyExpansion` | `ModuleBodyExpansion` pub(in crate::expand) | 17 |
| `parts.rs` | module declarations | nothing | 0 |
| `sourced_items.rs` | existing `sourced_items.rs` | nothing | 58 |
| `spliced_forms.rs` | existing `spliced_forms.rs` | nothing | 81 |
| `top_level_check.rs` | existing `top_level_check.rs` | nothing | 18 |
| `written_form_registration.rs` | `WrittenFormRegistration` | `WrittenFormRegistration` pub(in crate::expand) | 98 |

**`module_body/kinds/`** groups one file per definition kind and the two misplaced-definition forms of a body. Only `KernelForms` names a kind.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `derive_definition.rs` | `DeriveDefinition` | `DeriveDefinition` pub(in crate::expand) | 44 |
| `enum_definition.rs` | `EnumDefinition` | `EnumDefinition` pub(in crate::expand) | 94 |
| `export_definition.rs` | `ExportDefinition` | `ExportDefinition` pub(in crate::expand) | 81 |
| `impl.rs` | module declarations | nothing | 0 |
| `misplaced_def.rs` | `MisplacedDef` | nothing | 35 |
| `misplaced_struct.rs` | `MisplacedStruct` | nothing | 30 |
| `row_definition.rs` | `RowDefinition` | `RowDefinition` pub(in crate::expand) | 40 |
| `rows.rs` | module declarations | nothing | 0 |
| `rust_trait.rs` | module declarations | nothing | 0 |
| `rust_type_definition.rs` | `RustTypeDefinition` | `RustTypeDefinition` pub(in crate::expand) | 10 |
| `struct_definition.rs` | `StructDefinition` | `StructDefinition` pub(in crate::expand) | 39 |
| `trait.rs` | module declarations | nothing | 0 |
| `type_signature.rs` | `TypeSignature` | `TypeSignature` pub(in crate::expand) | 35 |
| `use_definition.rs` | `UseDefinition` | `UseDefinition` pub(in crate::expand) | 25 |
| `value_definition.rs` | `ValueDefinition` | `ValueDefinition` pub(in crate::expand) | 53 |

**`module_body/kinds/impl/`** groups the impl kind and its helpers.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `impl_associated_types.rs` | `ImplAssociatedTypes` | nothing | 75 |
| `impl_definition.rs` | `ImplDefinition` | `ImplDefinition` pub(in crate::expand) | 106 |
| `impl_methods.rs` | `ImplMethods` | nothing | 110 |

**`module_body/kinds/rows/`** groups the row forms of `RowDefinition`.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `mismatch_help_form.rs` | `MismatchHelpForm`, existing `mismatch_help.rs` | `MismatchHelpForm` pub(in crate::expand) | 39 |
| `row_form.rs` | `RowForm`, existing `declared_rows.rs` | `RowForm` pub(in crate::expand::module_body::kinds) | 36 |
| `text_view_form.rs` | `TextViewForm`, existing `text_view.rs` | `TextViewForm` pub(in crate::expand) | 47 |

**`module_body/kinds/rust_trait/`** groups the rust-trait kind and its entry lowering.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `rust_trait_clauses.rs` | `RustTraitClauses` | nothing | 67 |
| `rust_trait_definition.rs` | `RustTraitDefinition` | `RustTraitDefinition` pub(in crate::expand) | 99 |
| `rust_trait_entries.rs` | `RustTraitEntries` | nothing | 84 |
| `rust_trait_entry_kind.rs` | `RustTraitEntryKind` | nothing | 22 |

**`module_body/kinds/trait/`** groups the trait kind and its helpers.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `method_receiver.rs` | `MethodReceiver` | nothing | 12 |
| `trait_default.rs` | `TraitDefault` | nothing | 42 |
| `trait_definition.rs` | `TraitDefinition` | `TraitDefinition` pub(in crate::expand) | 97 |
| `trait_header.rs` | `TraitHeader` | nothing | 42 |
| `trait_method_lowering.rs` | `TraitMethodLowering` | nothing | 102 |

**`module_body/parts/`** groups written parts several kinds share.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `associated_type_entry.rs` | `AssociatedTypeEntry` | `AssociatedTypeEntry` pub(in crate::expand::module_body) | 7 |
| `enum_constructor_name.rs` | `EnumConstructorName` | `EnumConstructorName` pub(in crate::expand::module_body) | 43 |
| `enum_rust_clause.rs` | `EnumRustClause` | `EnumRustClause` pub(in crate::expand::module_body) | 94 |
| `enum_variant.rs` | `EnumVariant` | `EnumVariant` pub(in crate::expand::module_body) | 76 |
| `field_declaration.rs` | `FieldDeclaration` | `FieldDeclaration` pub(in crate::expand::module_body) | 13 |
| `type_name.rs` | `TypeName` | `TypeName` pub(in crate::expand::module_body) | 10 |

**`modules/`** groups loading a module and importing its names.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `import.rs` | `Import` | `Import` pub(in crate::expand) | 73 |
| `local_file_diagnosis.rs` | existing `local_file_diagnosis.rs` | nothing | 28 |
| `module_load.rs` | `ModuleLoad` | `ModuleLoad` pub(in crate::expand) | 76 |
| `source_module_load.rs` | `SourceModuleLoad` | `SourceModuleLoad` pub(in crate::expand) | 44 |

**`pattern/`** groups the pattern forms.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `name_pattern.rs` | `NamePattern` | `NamePattern` pub(in crate::expand) | 47 |
| `pattern_arguments.rs` | `PatternArguments` | `PatternArguments` pub(in crate::expand) | 28 |
| `struct_pattern.rs` | `StructPattern` | `StructPattern` pub(in crate::expand) | 10 |
| `variant_pattern.rs` | `VariantPattern` | `VariantPattern` pub(in crate::expand) | 26 |

**`prelude/`** groups building the saved prelude when `knave` is built: capture, the lone and project-file modules, the bytes `build.rs` writes.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `expanded_module.rs` | existing `expanded_module.rs` (test only) | nothing | 0 |
| `lone_prelude_module.rs` | `LonePreludeModule`, existing `saved_prelude/lone_prelude_module.rs` | nothing | 97 |
| `prelude_build.rs` | `PreludeBuild` | `PreludeBuild` pub (the crate's API) | 40 |
| `prelude_capture.rs` | `PreludeCapture` | nothing | 41 |
| `saved_prelude.rs` | `SavedPrelude`, existing `saved_prelude.rs` | `SavedPrelude` pub (the crate's API) | 54 |
| `project_file_module.rs` | `ProjectFileModule`, existing `saved_prelude/project_file_module.rs` | nothing | 37 |

**`problems/`** groups the wording of every diagnostic of the stage, one type per topic. It hides nothing: each type exposes its constructors to the stage.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `associated_type_problems.rs` | `AssociatedTypeProblems` | `AssociatedTypeProblems` pub(in crate::expand) | 43 |
| `clause_chooser_problems.rs` | existing `clause_chooser_problems.rs` | nothing | 29 |
| `clause_passing_problems.rs` | existing `clause_passing_problems.rs` | nothing | 82 |
| `compile_time_problems.rs` | `CompileTimeProblems` | `CompileTimeProblems` pub(in crate::expand) | 97 |
| `conversion_problems.rs` | existing `conversion_problems.rs` | nothing | 24 |
| `field_keyword_problems.rs` | `FieldKeywordProblems` | `FieldKeywordProblems` pub(in crate::expand) | 50 |
| `form_placement_problems.rs` | `FormPlacementProblems` | `FormPlacementProblems` pub(in crate::expand) | 64 |
| `impl_problems.rs` | `ImplProblems` | `ImplProblems` pub(in crate::expand) | 76 |
| `kernel_form_problems.rs` | existing `compile_time_check/kernel_form_problems.rs` | nothing | 16 |
| `local_module_problems.rs` | `LocalModuleProblems` | `LocalModuleProblems` pub(in crate::expand) | 83 |
| `macro_limit_problems.rs` | `MacroLimitProblems` | `MacroLimitProblems` pub(in crate::expand) | 72 |
| `module_level_problems.rs` | existing `body_items/module_level_problems.rs` | nothing | 21 |
| `module_path_problems.rs` | existing `module_path_problems.rs` | nothing | 100 |
| `module_problems.rs` | `ModuleProblems` | `ModuleProblems` pub(in crate::expand) | 94 |
| `name_problems.rs` | `NameProblems` | `NameProblems` pub(in crate::expand) | 113 |
| `namespace_problems.rs` | existing `namespace_problems.rs` | nothing | 128 |
| `recur_problems.rs` | `RecurProblems` | nothing | 53 |
| `rust_template_problems.rs` | `RustTemplateProblems` | `RustTemplateProblems` pub(in crate::expand) | 59 |
| `set_aside_notes.rs` | `SetAsideNotes` | `SetAsideNotes` pub (the crate's API) | 24 |
| `structural_clause_problems.rs` | `StructuralClauseProblems` | `StructuralClauseProblems` pub(in crate::expand) | 120 |
| `structural_key_problems.rs` | `StructuralKeyProblems` | nothing | 69 |
| `taken_module_problems.rs` | existing `taken_module_problems.rs` | nothing | 32 |
| `type_placeholder_problems.rs` | `TypePlaceholderProblems`, existing `type_placeholder_problems.rs` | `TypePlaceholderProblems` pub(in crate::expand) | 103 |
| `value_position_problems.rs` | `ValuePositionProblems` | `ValuePositionProblems` pub(in crate::expand) | 56 |
| `written_type_problems.rs` | `WrittenTypeProblems` | `WrittenTypeProblems` pub(in crate::expand) | 68 |

**`requests/`** groups what a form can ask: the traits `Request`, `Handled` and `ScopeChange`, `KernelFormKind`, the declared-definition trait, `Source`, `Current`, and the recursive request values by sort. A request value depends only on its answer type.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `body_place.rs` | `BodyPlace` | nothing | 15 |
| `compile_time.rs` | module declarations | nothing | 0 |
| `current.rs` | `Current` | `Current` pub(in crate::expand) | 8 |
| `declared_definition.rs` | `DeclaredDefinition` | `DeclaredDefinition` pub(in crate::expand) | 8 |
| `definition_context.rs` | `DefinitionContext`, existing `context.rs` | `DefinitionContext` pub(in crate::expand) | 25 |
| `failed.rs` | module declarations | nothing | 0 |
| `handled.rs` | `Handled` | `Handled` pub(in crate::expand) | 8 |
| `kernel_form_kind.rs` | `KernelFormKind` | `KernelFormKind` pub(in crate::expand) | 40 |
| `lowering.rs` | module declarations | nothing | 0 |
| `lowering_round.rs` | `LoweringRound` | `LoweringRound` pub(in crate::expand) | 15 |
| `macros.rs` | module declarations | nothing | 0 |
| `modules.rs` | module declarations | nothing | 0 |
| `operations.rs` | module declarations | nothing | 0 |
| `request.rs` | `Request` | `Request` pub(in crate::expand) | 8 |
| `rest_of_body.rs` | `RestOfBody`, existing `rest_of_body.rs` | nothing | 46 |
| `scope_change.rs` | `ScopeChange` | `ScopeChange` pub(in crate::expand) | 10 |
| `source.rs` | `Source` | `Source` pub(in crate::expand) | 20 |
| `top_level_item.rs` | `TopLevelItem` | `TopLevelItem` pub(in crate::expand) | 12 |
| `written_definition.rs` | `WrittenDefinition` | `WrittenDefinition` pub(in crate::expand) | 20 |

**`requests/compile_time/`** groups the requests that lower, evaluate and check compile-time code.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `compile_time_checking.rs` | `CompileTimeChecking` | `CompileTimeChecking` pub(in crate::expand) | 14 |
| `documented_term_checking.rs` | `DocumentedTermChecking` | `DocumentedTermChecking` pub(in crate::expand) | 14 |
| `evaluated_global.rs` | `EvaluatedGlobal` | `EvaluatedGlobal` pub(in crate::expand) | 14 |
| `lowered_global.rs` | `LoweredGlobal` | `LoweredGlobal` pub(in crate::expand) | 14 |

**`requests/failed/`** groups the requests that bind the names of a failed definition or body item.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `failed_body_binding.rs` | `FailedBodyBinding` | `FailedBodyBinding` pub(in crate::expand) | 14 |
| `failed_definition_binding.rs` | `FailedDefinitionBinding` | `FailedDefinitionBinding` pub(in crate::expand) | 14 |

**`requests/lowering/`** groups the requests that lower a form in one position.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `binder_lowering.rs` | `BinderLowering` | `BinderLowering` pub(in crate::expand) | 14 |
| `body_item_lowering.rs` | `BodyItemLowering` | `BodyItemLowering` pub(in crate::expand) | 14 |
| `body_lowering.rs` | `BodyLowering` | `BodyLowering` pub(in crate::expand) | 14 |
| `bound_lowering.rs` | `BoundLowering` | `BoundLowering` pub(in crate::expand) | 14 |
| `definition_head.rs` | `DefinitionHead` | `DefinitionHead` pub(in crate::expand) | 25 |
| `expression_lowering.rs` | `ExpressionLowering` | `ExpressionLowering` pub(in crate::expand) | 14 |
| `head_lowering.rs` | `HeadLowering` | `HeadLowering` pub(in crate::expand) | 14 |
| `implementor_lowering.rs` | `ImplementorLowering` | `ImplementorLowering` pub(in crate::expand) | 14 |
| `lambda_lowering.rs` | `LambdaLowering` | `LambdaLowering` pub(in crate::expand) | 14 |
| `pattern_lowering.rs` | `PatternLowering` | `PatternLowering` pub(in crate::expand) | 14 |
| `recovered_lowering.rs` | `RecoveredLowering` | `RecoveredLowering` pub(in crate::expand) | 14 |
| `type_lowering.rs` | `TypeLowering` | `TypeLowering` pub(in crate::expand) | 14 |
| `type_parameter_lowering.rs` | `TypeParameterLowering` | `TypeParameterLowering` pub(in crate::expand) | 14 |

**`requests/macros/`** groups the requests of the macro step and the interpreter.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `expansion_lowering.rs` | `ExpansionLowering` | `ExpansionLowering` pub(in crate::expand) | 14 |
| `head_expansion.rs` | `HeadExpansion` | `HeadExpansion` pub(in crate::expand) | 14 |
| `interpretation.rs` | `Interpretation` | `Interpretation` pub(in crate::expand) | 14 |
| `macro_answer.rs` | `MacroAnswer` | `MacroAnswer` pub(in crate::expand) | 14 |
| `macro_application.rs` | `MacroApplication` | `MacroApplication` pub(in crate::expand) | 14 |
| `macro_closure_request.rs` | `MacroClosureRequest` | `MacroClosureRequest` pub(in crate::expand) | 14 |
| `pending_macro_compilation.rs` | `PendingMacroCompilation` | `PendingMacroCompilation` pub(in crate::expand) | 14 |
| `trial_expansion.rs` | `TrialExpansion` | `TrialExpansion` pub(in crate::expand) | 14 |

**`requests/modules/`** groups the requests that load, import, declare and expand modules.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `definition_declaring.rs` | `DefinitionDeclaring` | `DefinitionDeclaring` pub(in crate::expand) | 14 |
| `importing.rs` | `Importing` | `Importing` pub(in crate::expand) | 14 |
| `module_body_request.rs` | `ModuleBodyRequest` | `ModuleBodyRequest` pub(in crate::expand) | 14 |
| `module_loading.rs` | `ModuleLoading` | `ModuleLoading` pub(in crate::expand) | 14 |
| `source_module_loading.rs` | `SourceModuleLoading` | `SourceModuleLoading` pub(in crate::expand) | 14 |

**`requests/operations/`** groups the three operation requests, whose handlers build a view that writes more than one owner and keep it inside the handler (rm-2fc2). They change together when that rule changes, and the folder keeps them apart from the view requests of `views/`, whose answers leave the handler. It hides nothing beyond their values.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `import_binding.rs` | `ImportBinding` | `ImportBinding` pub(in crate::expand) | 16 |
| `name_definition.rs` | `NameDefinition` | `NameDefinition` pub(in crate::expand) | 16 |
| `structural_trait_checking.rs` | `StructuralTraitChecking` | `StructuralTraitChecking` pub(in crate::expand) | 16 |

**`rust/`** groups Rust templates: leaves, rust-type definitions, enum rust clauses. It hides template parsing.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `enum_rust_template.rs` | `EnumRustTemplate` | `EnumRustTemplate` pub(in crate::expand) | 69 |
| `print_format_clause.rs` | existing `rust_type.rs` | nothing | 47 |
| `rust_clauses.rs` | existing `rust_clauses.rs` | nothing | 115 |
| `rust_leaf_clauses.rs` | `RustLeafClauses` | `RustLeafClauses` pub(in crate::expand) | 93 |
| `rust_type_lowering.rs` | `RustTypeLowering` | `RustTypeLowering` pub(in crate::expand) | 102 |
| `type_placeholders.rs` | `TypePlaceholders` | `TypePlaceholders` pub(in crate::expand) | 39 |
| `type_template.rs` | `TypeTemplate` | nothing | 30 |
| `unsized_parameters.rs` | `UnsizedParameters` | nothing | 24 |

**`session/`** groups the REPL, doc and test session, its views, and the classification and survey of input.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `classified_form.rs` | existing `classified_form.rs` | nothing | 16 |
| `entry_scope.rs` | `EntryScope` | nothing | 20 |
| `generated_entry.rs` | existing `generated_entry.rs` | nothing | 88 |
| `input_classification.rs` | `InputClassification` | `InputClassification` pub(in crate::expand) | 30 |
| `module_survey.rs` | existing `module_survey.rs` | nothing | 14 |
| `result_printer.rs` | existing `result_printer.rs` | nothing | 63 |
| `session_entries.rs` | `SessionEntries` | `SessionEntries` pub (the crate's API) | 110 |
| `session_lowering.rs` | `SessionLowering` | `SessionLowering` pub (the crate's API) | 65 |
| `session_reading.rs` | `SessionReading` | `SessionReading` pub (the crate's API) | 55 |
| `session_sources.rs` | `SessionSources` | `SessionSources` pub (the crate's API) | 30 |
| `set_aside_input.rs` | existing `set_aside_input.rs` | nothing | 5 |
| `set_aside_problems.rs` | existing `set_aside_problems.rs` | nothing | 117 |
| `surveyed_inputs.rs` | `SurveyedInputs` | `SurveyedInputs` pub(in crate::expand) | 25 |

**`shape/`** groups how a written form is read: its shape and origin, binder parts, field keywords, numeric bounds and template spelling. It depends on nothing in the stage.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `binder_form.rs` | existing `binder_form.rs` | nothing | 22 |
| `binder_reach.rs` | existing `binder_reach.rs` | nothing | 28 |
| `binder_site.rs` | existing `binder_site.rs` | nothing | 26 |
| `def_parts.rs` | existing `def_parts.rs` | `DefParts` pub(in crate::expand) | 23 |
| `numeric_bound.rs` | existing `numeric_bound.rs` | nothing | 129 |
| `shape_origin.rs` | `ShapeOrigin` | nothing | 90 |
| `shape_problems.rs` | `ShapeProblems` | nothing | 30 |
| `template_spelling.rs` | `TemplateSpelling` | nothing | 25 |

**`state/`** groups what one expansion records, by the group `Expansion` holds it in. It hides every owner's maps behind at most 7 methods.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `declarations.rs` | `TypeDeclarations`, module declarations | `TypeDeclarations` pub(in crate::expand) | 14 |
| `expansion_context.rs` | `ExpansionContext` | `ExpansionContext` pub(in crate::expand) | 40 |
| `failed.rs` | `FailedDefinitions`, module declarations | `FailedDefinitions` pub(in crate::expand) | 12 |
| `limits.rs` | `ExpansionLimits`, module declarations | `ExpansionLimits` pub(in crate::expand) | 10 |
| `macros.rs` | `MacroRecords`, module declarations | `MacroRecords` pub(in crate::expand) | 14 |
| `modules.rs` | `ModuleGraph`, module declarations | `ModuleGraph` pub(in crate::expand) | 20 |
| `program_bindings.rs` | `ProgramBindings` | `ProgramBindings` pub(in crate::expand) | 12 |
| `records.rs` | `SessionRecords`, module declarations | `SessionRecords` pub(in crate::expand) | 10 |
| `reports.rs` | `Reports`, module declarations | `Reports` pub(in crate::expand) | 12 |
| `saved.rs` | module declarations | nothing | 0 |
| `saved_index.rs` | existing `saved_index.rs` | nothing | 99 |
| `values.rs` | `CompileTimeValues`, module declarations | `CompileTimeValues` pub(in crate::expand) | 16 |

**`state/declarations/`** groups what definitions declared for later definitions: traits, enums, Rust trait paths, structural path claims. It hides the maps.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `copy_implementors.rs` | existing `copy_implementors.rs` | nothing | 33 |
| `declared_enums.rs` | `DeclaredEnums` | `DeclaredEnums` pub(in crate::expand) | 18 |
| `declared_trait.rs` | existing `declared_trait.rs` | nothing | 10 |
| `declared_traits.rs` | `DeclaredTraits` | `DeclaredTraits` pub(in crate::expand) | 40 |
| `structural_path_claim.rs` | existing `structural_path_claim.rs` | nothing | 22 |
| `structural_path_claims.rs` | existing `structural_path_claims.rs` | nothing | 27 |
| `trait_methods.rs` | `TraitMethods`, existing `trait_methods.rs` | nothing | 15 |
| `trait_paths.rs` | `TraitPaths` | `TraitPaths` pub(in crate::expand) | 17 |

**`state/failed/`** groups the names of failed definitions and the duplicates. It hides the failure records.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `declared_name.rs` | existing `failed_definition.rs` | nothing | 35 |
| `declared_names.rs` | `DeclaredNames` | `DeclaredNames` pub(in crate::expand) | 7 |
| `duplicate_definitions.rs` | `DuplicateDefinitions`, existing `duplicate_definitions.rs` | `DuplicateDefinitions` pub(in crate::expand::state) | 22 |
| `rejected_definitions.rs` | existing `rejected_definitions.rs` | `RejectedDefinitions` pub(in crate::expand) | 29 |

**`state/limits/`** groups budgets, the work count and the source-form scope value. It hides budget arithmetic.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `budget_arena.rs` | existing `budget_arena.rs` | nothing | 39 |
| `expansion_limit.rs` | existing `expansion_limit.rs` | nothing | 35 |
| `form_budget.rs` | existing `form_budget.rs` | nothing | 50 |
| `source_form_scope.rs` | `SourceFormScope` | `SourceFormScope` pub(in crate::expand) | 37 |

**`state/macros/`** groups the macro records: the macro table, the answering macros and the origins. It hides the macro states.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `answering_macros.rs` | `AnsweringMacros` | `AnsweringMacros` pub(in crate::expand) | 20 |
| `macro_table.rs` | `MacroTable` | `MacroTable` pub(in crate::expand) | 6 |
| `origins.rs` | existing `macro_origins.rs`, module declarations | nothing | 47 |

**`state/macros/origins/`** groups where expansions came from: call origins and introduced names, saved and own. It hides the saved and own layers.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `call_origins.rs` | existing `call_origins.rs` | nothing | 61 |
| `enclosing_index.rs` | existing `enclosing_index.rs` | nothing | 59 |
| `expanded_call.rs` | existing `expanded_call.rs` | nothing | 9 |
| `introduced_name.rs` | existing `introduced_name.rs` | nothing | 7 |
| `introduced_names.rs` | existing `introduced_names.rs` | nothing | 49 |
| `introducing_macros.rs` | existing `introducing_macros.rs` | nothing | 83 |
| `macro_call_lookup.rs` | existing `macro_call_lookup.rs` | nothing | 28 |
| `macro_origin.rs` | existing `macro_origin.rs` | nothing | 13 |
| `origin_row.rs` | existing `origin_row.rs` | nothing | 8 |
| `origin_tables.rs` | existing `origin_tables.rs` | nothing | 33 |
| `origins_fixture.rs` | existing `origins_fixture.rs` (test only) | nothing | 0 |
| `own_call_origins.rs` | existing `own_call_origins.rs` | nothing | 48 |
| `own_introductions.rs` | existing `own_introductions.rs` | nothing | 41 |
| `saved_call_origins.rs` | existing `saved_call_origins.rs` | nothing | 29 |
| `saved_introductions.rs` | existing `saved_introductions.rs` | nothing | 20 |
| `saved_origin_rows.rs` | existing `saved_origin_rows.rs` | nothing | 88 |
| `saved_origins.rs` | existing `saved_origins.rs` | nothing | 24 |

**`state/modules/`** groups the module graph: source files, loaded text modules, expanded modules, notes, hidden-module warnings, the pending saved prelude. It hides the records.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `expanded_modules.rs` | `ExpandedModules` | `ExpandedModules` pub(in crate::expand) | 7 |
| `hidden_module_warnings.rs` | `HiddenModuleWarnings` | `HiddenModuleWarnings` pub(in crate::expand) | 32 |
| `imported_members.rs` | existing `imported_members.rs` | nothing | 76 |
| `loaded_text_modules.rs` | existing `loaded_text_modules.rs` | nothing | 79 |
| `module_load_site.rs` | existing `module_load_site.rs` | nothing | 12 |
| `module_notes.rs` | existing `module_notes.rs` | nothing | 23 |
| `notes_log.rs` | existing `module_notes/notes_log.rs` | nothing | 40 |
| `prelude_notes.rs` | `PreludeNotes` | `PreludeNotes` pub(in crate::expand) | 25 |
| `prelude_snapshot.rs` | `PreludeSnapshot` | `PreludeSnapshot` pub(in crate::expand::state) | 20 |
| `second_module_path.rs` | existing `second_module_path.rs` | nothing | 54 |
| `source_files.rs` | `SourceFiles` | `SourceFiles` pub(in crate::expand) | 29 |
| `text_module_load.rs` | existing `text_module_load.rs` | nothing | 9 |
| `text_module_record.rs` | existing `text_module_record.rs` | nothing | 11 |
| `written_notes.rs` | `WrittenNotes` | `WrittenNotes` pub(in crate::expand) | 55 |

**`state/modules/saved_prelude/`** groups the saved prelude a run is given: its state, the tables it serializes and the error of reading it. It sits under the module graph because the graph holds the pending prelude until the prelude path first loads, and it names the groups it serializes, which name nothing of the module graph; the read-back layers the groups keep (`SavedDefinitions`, `SavedValues`) stay in `state/saved/`. It hides the serialized layout.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `prelude_state.rs` | `PreludeState`, existing `prelude_state.rs` | `PreludeState` pub (the crate's API) | 99 |
| `prelude_tables.rs` | `PreludeTables` | `PreludeTables` pub(in crate::expand) | 40 |
| `saved_modules.rs` | `SavedModules` | `SavedModules` pub(in crate::expand) | 14 |
| `unreadable_prelude.rs` | `UnreadablePrelude` | `UnreadablePrelude` pub (the crate's API) | 15 |

**`state/records/`** groups what tools read from an expansion. It hides the record layouts.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `evaluated_forms.rs` | existing `evaluated_forms.rs` | nothing | 71 |
| `input_terms.rs` | existing `input_terms.rs` | nothing | 45 |
| `lint_records.rs` | existing `lint_records.rs`, module declarations | nothing | 14 |
| `recorded_inputs.rs` | existing `recorded_inputs.rs` | nothing | 113 |

**`state/records/lint_records/`** groups what the linter reads. It hides nothing beyond `state/records/`.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `compile_time_roots.rs` | existing `lint_records/compile_time_roots.rs` | nothing | 22 |
| `lint_hand_off.rs` | `LintHandOff`, existing `lint_records/lint_hand_off.rs` | `LintHandOff` pub(in crate::expand) | 44 |
| `macro_references.rs` | existing `lint_records/macro_references.rs` | nothing | 130 |
| `notes_by_module.rs` | existing `lint_records/notes_by_module.rs` | nothing | 25 |
| `use_form_text.rs` | existing `lint_records/use_form_text.rs` | nothing | 21 |
| `used_imports.rs` | existing `lint_records/used_imports.rs` | nothing | 101 |

**`state/reports/`** groups what expansion reports and recovers, with the type-note scope value. It hides the marks.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `placeholder.rs` | `Placeholder` | `Placeholder` pub(in crate::expand) | 3 |
| `problem_mark.rs` | existing `problem_mark.rs` | nothing | 45 |
| `problem_report.rs` | existing `problem_report.rs` | nothing | 61 |
| `recovered_errors.rs` | `RecoveredErrors`, existing `recovered_errors.rs` | `RecoveredErrors` pub(in crate::expand) | 83 |
| `type_note.rs` | existing `type_note.rs` | nothing | 23 |
| `type_note_scope.rs` | `TypeNoteScope` | `TypeNoteScope` pub(in crate::expand) | 19 |

**`state/saved/`** groups the saved prelude as data: its state, tables, definitions and values, and how they are read back. It hides the serialized layout; nothing here runs an expansion.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `definition_saver.rs` | `DefinitionSaver` | nothing | 120 |
| `emptied_modules.rs` | existing `emptied_modules.rs` | nothing | 86 |
| `load_order.rs` | existing `load_order.rs` | nothing | 52 |
| `pending_definitions.rs` | `PendingDefinitions` | `PendingDefinitions` pub (the crate's API) | 65 |
| `saved_definitions.rs` | `SavedDefinitions`, existing `saved_definitions.rs` | `SavedDefinitions` pub(in crate::expand::state) | 124 |
| `saved_notes.rs` | existing `saved_notes.rs` | nothing | 63 |
| `saved_tables.rs` | `SavedTables` | `SavedTables` pub(in crate::expand) | 12 |
| `saved_values.rs` | existing `saved_values.rs` | nothing | 83 |

**`state/values/`** groups the compile-time values: the global table, the compile-time checks and the failed globals. It hides the global states.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `compile_time_checks.rs` | `CompileTimeChecks` | `CompileTimeChecks` pub(in crate::expand) | 35 |
| `failed_globals.rs` | `FailedGlobals` | `FailedGlobals` pub(in crate::expand) | 45 |
| `global_table.rs` | existing `globals.rs` | nothing | 79 |

**`types/`** groups the written type forms, heads and parameters.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `bound_selection.rs` | `BoundSelection` | `BoundSelection` pub(in crate::expand) | 26 |
| `field_bound_form.rs` | `FieldBoundForm`, existing `field_bound_form.rs` | nothing | 52 |
| `function_type.rs` | `FunctionType` | `FunctionType` pub(in crate::expand) | 18 |
| `head_form.rs` | `HeadForm` | `HeadForm` pub(in crate::expand) | 39 |
| `kernel_application.rs` | `KernelApplication`, existing `type_expr/kernel_application.rs` | nothing | 48 |
| `named_type.rs` | `NamedType` | `NamedType` pub(in crate::expand) | 39 |
| `parameterized.rs` | existing `type_parameters.rs` | nothing | 15 |
| `reference_type.rs` | `ReferenceType` | `ReferenceType` pub(in crate::expand) | 24 |
| `rust_trait_implementor.rs` | `RustTraitImplementor` | `RustTraitImplementor` pub(in crate::expand) | 61 |
| `type_application.rs` | `TypeApplication` | `TypeApplication` pub(in crate::expand) | 48 |
| `type_parameters.rs` | `TypeParameters` | `TypeParameters` pub(in crate::expand) | 41 |
| `where_type.rs` | `WhereType` | `WhereType` pub(in crate::expand) | 12 |
| `with_type.rs` | `WithType` | `WithType` pub(in crate::expand) | 14 |
| `written_type_binder.rs` | `WrittenTypeBinder` | `WrittenTypeBinder` pub(in crate::expand) | 36 |

**`views/`** groups the views built for one call from the fields of the groups: names, heads, macro step, declarations, modules, the host's facets and the diagnostic hand-over. A view never asks a request.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `declarations.rs` | module declarations | nothing | 0 |
| `diagnostic_hand_over.rs` | `DiagnosticHandOver` | `DiagnosticHandOver` pub(in crate::expand) | 24 |
| `facets.rs` | module declarations | nothing | 0 |
| `heads.rs` | module declarations | nothing | 0 |
| `macros.rs` | module declarations | nothing | 0 |
| `modules.rs` | module declarations | nothing | 0 |
| `names.rs` | module declarations | nothing | 0 |

**`views/declarations/`** groups the views over declarations and their view requests: structural traits, clause reading, implementor binders, written type variables.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `clause_reading.rs` | `ClauseReading` | nothing | 100 |
| `implementor_binders.rs` | `ImplementorBinders` | `ImplementorBinders` pub(in crate::expand) | 34 |
| `implementor_binding.rs` | `ImplementorBinding` | `ImplementorBinding` pub(in crate::expand) | 8 |
| `includes_clause.rs` | `IncludesClause`, existing `includes_clause.rs` | `IncludesClause` pub(in crate::expand) | 128 |
| `structural_traits.rs` | `StructuralTraits`, existing `structural_traits.rs` | `StructuralTraits` pub(in crate::expand) | 134 |
| `type_variable_reading.rs` | `TypeVariableReading` | `TypeVariableReading` pub(in crate::expand) | 8 |
| `written_type_variables.rs` | `WrittenTypeVariables` | `WrittenTypeVariables` pub(in crate::expand) | 40 |

**`views/facets/`** groups the interpreter's facets that read the state without recursing, and the lookups only they make. `MacroHost` builds each on the stack.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `defining_call.rs` | `DefiningCall`, existing `defining_call.rs` | nothing | 19 |
| `definition_queries_facet.rs` | `DefinitionQueriesFacet` | `DefinitionQueriesFacet` pub(in crate::expand) | 23 |
| `definition_scopes.rs` | `DefinitionScopes` | nothing | 18 |
| `module_notes_facet.rs` | `ModuleNotesFacet` | `ModuleNotesFacet` pub(in crate::expand) | 11 |
| `module_queries_facet.rs` | `ModuleQueriesFacet` | `ModuleQueriesFacet` pub(in crate::expand) | 56 |
| `name_comparison_facet.rs` | `NameComparisonFacet`, existing `host.rs` | `NameComparisonFacet` pub(in crate::expand) | 82 |
| `source_queries_facet.rs` | `SourceQueriesFacet` | `SourceQueriesFacet` pub(in crate::expand) | 30 |
| `warnings_facet.rs` | `WarningsFacet` | `WarningsFacet` pub(in crate::expand) | 3 |
| `written_module_path.rs` | `WrittenModulePath` | nothing | 17 |

**`views/heads/`** groups classifying a form by its head from a `NameResolver`: kernel or macro head, pattern head, a use of a failed macro.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `failed_macro_use.rs` | `FailedMacroUse` | `FailedMacroUse` pub(in crate::expand) | 11 |
| `form_head.rs` | `FormHead` | `FormHead` pub(in crate::expand) | 39 |
| `macro_head.rs` | `MacroHead` | `MacroHead` pub(in crate::expand) | 5 |
| `pattern_head.rs` | `PatternHead` | `PatternHead` pub(in crate::expand) | 20 |

**`views/macros/`** groups the macro step's views over the macro records and their view requests: input, output, placement, origins.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `expansion_placement.rs` | `ExpansionPlacement` | `ExpansionPlacement` pub(in crate::expand) | 23 |
| `expansion_placing.rs` | `ExpansionPlacing` | `ExpansionPlacing` pub(in crate::expand) | 8 |
| `macro_input.rs` | `MacroInput` | `MacroInput` pub(in crate::expand) | 33 |
| `macro_input_reading.rs` | `MacroInputReading` | `MacroInputReading` pub(in crate::expand) | 8 |
| `macro_output.rs` | `MacroOutput` | `MacroOutput` pub(in crate::expand) | 62 |
| `macro_output_admission.rs` | `MacroOutputAdmission` | `MacroOutputAdmission` pub(in crate::expand) | 8 |
| `origin_lookup.rs` | `OriginLookup` | `OriginLookup` pub(in crate::expand) | 8 |
| `origin_queries.rs` | `OriginQueries` | `OriginQueries` pub(in crate::expand) | 32 |

**`views/modules/`** groups the views over the module graph that importing uses: built-in modules and exports, imported names, missing exports, use paths.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `builtin_export.rs` | `BuiltinExport`, existing `builtin_export.rs` | nothing | 38 |
| `builtin_module.rs` | `BuiltinModule` | `BuiltinModule` pub(in crate::expand) | 36 |
| `imported_name.rs` | `ImportedName` | `ImportedName` pub(in crate::expand) | 61 |
| `missing_export.rs` | `MissingExport` | nothing | 42 |
| `module_note_lookup.rs` | `ModuleNoteLookup` | `ModuleNoteLookup` pub(in crate::expand) | 20 |
| `use_path.rs` | `UsePath` | `UsePath` pub(in crate::expand) | 28 |

**`views/names/`** groups resolving and defining names over the binding table and arena, and the view requests that answer them. It hides the table and arena behind views.

| File | Holds | Exposed beyond the folder | Lines |
| --- | --- | --- | ---: |
| `bindings.rs` | `Bindings`, existing `bindings.rs` | `Bindings` pub(in crate::expand) | 85 |
| `definition_over_failed.rs` | `DefinitionOverFailed` | nothing | 19 |
| `duplicate_note.rs` | `DuplicateNote` | nothing | 5 |
| `field_keyword.rs` | `FieldKeyword`, existing `field_keyword.rs` | `FieldKeyword` pub(in crate::expand) | 42 |
| `hidden_kernel_type.rs` | `HiddenKernelType`, existing `hidden_kernel_type.rs` | nothing | 32 |
| `hidden_type_warning.rs` | `HiddenTypeWarning` | nothing | 25 |
| `import_binder.rs` | `ImportBinder` | `ImportBinder` pub(in crate::expand) | 37 |
| `importing_module.rs` | `ImportingModule` | `ImportingModule` pub(in crate::expand) | 15 |
| `name_definer.rs` | `NameDefiner` | `NameDefiner` pub(in crate::expand) | 84 |
| `name_resolution.rs` | `NameResolution` | `NameResolution` pub(in crate::expand) | 8 |
| `name_resolver.rs` | `NameResolver` | `NameResolver` pub(in crate::expand) | 34 |
| `term_lookup.rs` | `TermLookup` | `TermLookup` pub(in crate::expand) | 23 |
| `unbound_name.rs` | `UnboundName` | `UnboundName` pub(in crate::expand) | 30 |


## 9. The objects

### 9.1 Every object

Counts are proposals each build confirms with `cargo xtask design-rules`. "Non-private" counts trait methods.

| Build | Object | Kind | File | Fields | Methods | Trait methods | Non-private | Lines |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| s01 | `ExpansionContext` | value | `state/expansion_context.rs` | 5 | 5 | 1 | 6 | 40 |
| s02 | `SavedModules` | value | `state/modules/saved_prelude/saved_modules.rs` | 2 | 0 | 0 | 0 | 14 |
| s02 | `CompileTimeValues` | group | `state/values.rs` | 5 | 1 | 0 | 1 | 16 |
| s02 | `ExpandedModules` | owner | `state/modules/expanded_modules.rs` | 2 | 5 | 0 | 5 | 7 |
| s02 | `MacroRecords` | group | `state/macros.rs` | 4 | 1 | 0 | 1 | 14 |
| s02 | `ModuleGraph` | group | `state/modules.rs` | 7 | 1 | 0 | 1 | 20 |
| s02 | `ProgramBindings` | group | `state/program_bindings.rs` | 3 | 1 | 0 | 1 | 12 |
| s02 | `TypeDeclarations` | group | `state/declarations.rs` | 4 | 1 | 0 | 1 | 14 |
| s03 | `ExpansionLimits` | group | `state/limits.rs` | 2 | 1 | 0 | 1 | 10 |
| s03 | `DefParts` | existing | `shape/def_parts.rs` | 0 | 0 | 0 | 0 | 0 |
| s03 | `RejectedDefinitions` | existing | `state/failed/rejected_definitions.rs` | 0 | 0 | 0 | 0 | 0 |
| s03 | `FailedDefinitions` | group | `state/failed.rs` | 3 | 1 | 0 | 1 | 12 |
| s03 | `Reports` | group | `state/reports.rs` | 3 | 1 | 0 | 1 | 12 |
| s03 | `SessionRecords` | group | `state/records.rs` | 2 | 1 | 0 | 1 | 10 |
| s04 | `Current` | request | `requests/current.rs` | 0 | 0 | 1 | 1 | 8 |
| s04 | `Expansion` | context | `expansion.rs` | 10 | 3 | 0 | 3 | 95 |
| s04 | `ExpansionReading` | group | `expansion/reading.rs` | 4 | 0 | 0 | 0 | 15 |
| s04 | `ExpansionGroups` | group | `expansion/groups.rs` | 9 | 0 | 0 | 0 | 25 |
| s04 | `Handled` | trait | `requests/handled.rs` | 0 | 0 | 0 | 0 | 8 |
| s04 | `LonePreludeModule` | root view | `prelude/lone_prelude_module.rs` | 3 | 4 | 0 | 3 | 0 |
| s04 | `ModuleLoading` | request | `requests/modules/module_loading.rs` | 1 | 1 | 1 | 2 | 14 |
| s04 | `PreludeBuild` | root | `prelude/prelude_build.rs` | 0 | 3 | 0 | 2 | 40 |
| s04 | `PreludeCapture` | root view | `prelude/prelude_capture.rs` | 1 | 3 | 0 | 2 | 41 |
| s04 | `PreludeInstall` | handlers | `expansion/runs/prelude_install.rs` | 1 | 2 | 0 | 1 | 40 |
| s04 | `PreludeSnapshot` | owner | `state/modules/prelude_snapshot.rs` | 1 | 3 | 0 | 3 | 20 |
| s04 | `PreludeState` | existing | `state/modules/saved_prelude/prelude_state.rs` | 0 | 0 | 0 | 0 | 0 |
| s04 | `ProjectFileModule` | existing | `prelude/project_file_module.rs` | 0 | 0 | 0 | 0 | 0 |
| s04 | `Request` | trait | `requests/request.rs` | 0 | 0 | 0 | 0 | 8 |
| s04 | `SavedPrelude` | existing | `prelude/saved_prelude.rs` | 0 | 0 | 0 | 0 | 0 |
| s04 | `ScopeChange` | trait | `requests/scope_change.rs` | 0 | 0 | 0 | 0 | 10 |
| s04 | `ScopeHandlers` | handlers | `expansion/scopes.rs` | 0 | 0 | 0 | 0 | 45 |
| s04 | `Source` | request | `requests/source.rs` | 0 | 1 | 1 | 2 | 20 |
| s04 | `SourceHandlers` | handlers | `expansion/sources.rs` | 0 | 0 | 0 | 0 | 125 |
| s04 | `SourceModuleLoading` | request | `requests/modules/source_module_loading.rs` | 1 | 1 | 1 | 2 | 14 |
| v01 | `Bindings` | existing | `views/names/bindings.rs` | 0 | 0 | 0 | 0 | 0 |
| v01 | `NameResolution` | request | `views/names/name_resolution.rs` | 0 | 0 | 1 | 1 | 8 |
| v01 | `NameResolver` | view | `views/names/name_resolver.rs` | 2 | 7 | 0 | 7 | 34 |
| v01 | `NameViewHandlers` | handlers | `expansion/views/names.rs` | 0 | 0 | 0 | 0 | 42 |
| v01 | `UnboundName` | view | `views/names/unbound_name.rs` | 4 | 3 | 0 | 2 | 30 |
| v02 | `DuplicateDefinitions` | existing | `state/failed/duplicate_definitions.rs` | 0 | 0 | 0 | 0 | 0 |
| v02 | `FailedMacroUse` | value | `views/heads/failed_macro_use.rs` | 1 | 2 | 0 | 2 | 11 |
| v02 | `HiddenKernelType` | existing | `views/names/hidden_kernel_type.rs` | 0 | 0 | 0 | 0 | 0 |
| v03 | `AnsweringMacros` | owner | `state/macros/answering_macros.rs` | 1 | 3 | 0 | 3 | 20 |
| v04 | `TypePlaceholders` | value | `rust/type_placeholders.rs` | 2 | 3 | 0 | 2 | 39 |
| v05 | `EnumRustTemplate` | value | `rust/enum_rust_template.rs` | 2 | 6 | 0 | 3 | 69 |
| v05 | `TypeTemplate` | value | `rust/type_template.rs` | 1 | 2 | 0 | 2 | 30 |
| v05 | `UnsizedParameters` | value | `rust/unsized_parameters.rs` | 1 | 3 | 0 | 2 | 24 |
| v06 | `MacroHead` | value | `views/heads/macro_head.rs` | 1 | 2 | 0 | 2 | 5 |
| v06 | `MacroTable` | owner | `state/macros/macro_table.rs` | 1 | 7 | 0 | 7 | 6 |
| v06 | `MacroViewHandlers` | handlers | `expansion/views/macros.rs` | 0 | 0 | 0 | 0 | 52 |
| v06 | `OriginLookup` | request | `views/macros/origin_lookup.rs` | 0 | 0 | 1 | 1 | 8 |
| v01 | `OriginQueries` | view | `views/macros/origin_queries.rs` | 1 | 6 | 0 | 6 | 32 |
| v07 | `SourceFormScope` | value | `state/limits/source_form_scope.rs` | 1 | 5 | 1 | 5 | 37 |
| v08 | `SourceFiles` | owner | `state/modules/source_files.rs` | 2 | 7 | 0 | 6 | 29 |
| m01 | `RustTraitEntryKind` | value | `module_body/kinds/rust_trait/rust_trait_entry_kind.rs` | 0 | 2 | 0 | 1 | 22 |
| m02 | `AssociatedTypeEntry` | value | `module_body/parts/associated_type_entry.rs` | 0 | 1 | 0 | 1 | 7 |
| m02 | `DefinitionHead` | value | `requests/lowering/definition_head.rs` | 3 | 3 | 0 | 3 | 25 |
| m02 | `EnumConstructorName` | form | `module_body/parts/enum_constructor_name.rs` | 1 | 3 | 0 | 3 | 43 |
| m02 | `NameDefinition` | request | `requests/operations/name_definition.rs` | 3 | 1 | 1 | 2 | 16 |
| m03 | `TypeName` | form | `module_body/parts/type_name.rs` | 2 | 3 | 0 | 3 | 10 |
| v09 | `BoundLowering` | request | `requests/lowering/bound_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| v09 | `HeadForm` | form | `types/head_form.rs` | 2 | 6 | 0 | 5 | 39 |
| v09 | `TypeParameterLowering` | request | `requests/lowering/type_parameter_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| v09 | `WrittenTypeBinder` | form | `types/written_type_binder.rs` | 1 | 3 | 0 | 2 | 36 |
| v10 | `HeadLowering` | request | `requests/lowering/head_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| v10 | `RustTypeLowering` | form | `rust/rust_type_lowering.rs` | 2 | 5 | 0 | 2 | 102 |
| v10 | `TypeLowering` | request | `requests/lowering/type_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| m03 | `EnumRustClause` | value | `module_body/parts/enum_rust_clause.rs` | 2 | 5 | 0 | 2 | 94 |
| m04 | `DeclaredTraits` | owner | `state/declarations/declared_traits.rs` | 1 | 5 | 0 | 5 | 40 |
| m04 | `TraitMethods` | existing | `state/declarations/trait_methods.rs` | 0 | 0 | 0 | 0 | 0 |
| m05 | `DeclaredEnums` | owner | `state/declarations/declared_enums.rs` | 2 | 7 | 0 | 5 | 18 |
| v11 | `FormHead` | value | `views/heads/form_head.rs` | 1 | 7 | 0 | 7 | 39 |
| v11 | `Placeholder` | value | `state/reports/placeholder.rs` | 0 | 1 | 0 | 1 | 3 |
| v12 | `BinderLowering` | request | `requests/lowering/binder_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| v12 | `MisplacedDef` | form | `module_body/kinds/misplaced_def.rs` | 1 | 4 | 0 | 2 | 35 |
| v12 | `MisplacedStruct` | form | `module_body/kinds/misplaced_struct.rs` | 1 | 2 | 0 | 2 | 30 |
| v12 | `RecoveredLowering` | request | `requests/lowering/recovered_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| v12 | `WrittenBinder` | form | `body/written_binder.rs` | 1 | 3 | 0 | 2 | 21 |
| m06 | `IncludesClause` | existing | `views/declarations/includes_clause.rs` | 2 | 3 | 0 | 3 | 0 |
| m06 | `TraitPaths` | owner | `state/declarations/trait_paths.rs` | 1 | 4 | 0 | 4 | 17 |
| m07 | `FieldDeclaration` | form | `module_body/parts/field_declaration.rs` | 2 | 2 | 0 | 2 | 13 |
| m07 | `FieldLabel` | value | `expression/kernel/field_label.rs` | 3 | 2 | 0 | 2 | 7 |
| m08 | `EnumVariant` | form | `module_body/parts/enum_variant.rs` | 2 | 7 | 0 | 5 | 76 |
| m09 | `DeclarationViewHandlers` | handlers | `expansion/views/declarations.rs` | 0 | 0 | 0 | 0 | 42 |
| m09 | `ImplementorBinders` | view | `views/declarations/implementor_binders.rs` | 1 | 4 | 0 | 3 | 34 |
| m09 | `ImplementorBinding` | request | `views/declarations/implementor_binding.rs` | 0 | 0 | 1 | 1 | 8 |
| m09 | `TypeVariableReading` | request | `views/declarations/type_variable_reading.rs` | 0 | 0 | 1 | 1 | 8 |
| m09 | `WrittenTypeVariables` | view | `views/declarations/written_type_variables.rs` | 3 | 7 | 0 | 3 | 40 |
| m10 | `ImplementorLowering` | request | `requests/lowering/implementor_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| m10 | `RustTraitClauses` | form | `module_body/kinds/rust_trait/rust_trait_clauses.rs` | 2 | 5 | 0 | 2 | 67 |
| m10 | `RustTraitEntries` | form | `module_body/kinds/rust_trait/rust_trait_entries.rs` | 3 | 5 | 0 | 2 | 84 |
| m11 | `BodyPlace` | value | `requests/body_place.rs` | 2 | 1 | 0 | 1 | 15 |
| m11 | `DeclaredDefinition` | trait | `requests/declared_definition.rs` | 0 | 0 | 0 | 0 | 8 |
| m11 | `DefinitionContext` | existing | `requests/definition_context.rs` | 0 | 0 | 0 | 0 | 0 |
| m11 | `KernelFormKind` | trait | `requests/kernel_form_kind.rs` | 0 | 0 | 0 | 0 | 40 |
| m11 | `LoweringRound` | value | `requests/lowering_round.rs` | 0 | 1 | 0 | 1 | 15 |
| m11 | `TopLevelItem` | value | `requests/top_level_item.rs` | 0 | 0 | 0 | 0 | 12 |
| m11 | `WrittenDefinition` | value | `requests/written_definition.rs` | 3 | 2 | 0 | 2 | 20 |
| m12 | `MacroAnswer` | request | `requests/macros/macro_answer.rs` | 1 | 1 | 1 | 2 | 14 |
| m12 | `TypeSignature` | kind | `module_body/kinds/type_signature.rs` | 0 | 1 | 5 | 5 | 35 |
| m13 | `LoweredGlobal` | request | `requests/compile_time/lowered_global.rs` | 1 | 1 | 1 | 2 | 14 |
| m13 | `ValueDefinition` | kind | `module_body/kinds/value_definition.rs` | 0 | 0 | 5 | 5 | 53 |
| m14 | `DeriveDefinition` | kind | `module_body/kinds/derive_definition.rs` | 0 | 1 | 5 | 5 | 44 |
| m15 | `BodyLowering` | request | `requests/lowering/body_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| m15 | `ExpressionLowering` | request | `requests/lowering/expression_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| m15 | `MismatchHelpForm` | form | `module_body/kinds/rows/mismatch_help_form.rs` | 1 | 2 | 1 | 3 | 0 |
| m15 | `RowDefinition` | kind | `module_body/kinds/row_definition.rs` | 0 | 0 | 5 | 5 | 40 |
| m15 | `RowForm` | existing | `module_body/kinds/rows/row_form.rs` | 2 | 2 | 0 | 2 | 0 |
| m15 | `TextViewForm` | form | `module_body/kinds/rows/text_view_form.rs` | 1 | 2 | 1 | 3 | 0 |
| m16 | `Importing` | request | `requests/modules/importing.rs` | 1 | 1 | 1 | 2 | 14 |
| m16 | `UseDefinition` | kind | `module_body/kinds/use_definition.rs` | 0 | 0 | 5 | 5 | 25 |
| m17 | `ExportDefinition` | kind | `module_body/kinds/export_definition.rs` | 0 | 3 | 5 | 5 | 81 |
| m18 | `ImportBinding` | request | `requests/operations/import_binding.rs` | 3 | 1 | 1 | 2 | 16 |
| m18 | `StructDefinition` | kind | `module_body/kinds/struct_definition.rs` | 0 | 0 | 5 | 5 | 39 |
| m19 | `RustTypeDefinition` | kind | `module_body/kinds/rust_type_definition.rs` | 0 | 0 | 5 | 5 | 10 |
| m20 | `EnumDefinition` | kind | `module_body/kinds/enum_definition.rs` | 0 | 2 | 5 | 5 | 94 |
| m21 | `LambdaLowering` | request | `requests/lowering/lambda_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| m21 | `MethodReceiver` | value | `module_body/kinds/trait/method_receiver.rs` | 1 | 2 | 0 | 2 | 12 |
| m21 | `TraitDefault` | form | `module_body/kinds/trait/trait_default.rs` | 1 | 2 | 0 | 2 | 42 |
| m21 | `TraitHeader` | form | `module_body/kinds/trait/trait_header.rs` | 2 | 3 | 0 | 2 | 42 |
| m22 | `TraitDefinition` | kind | `module_body/kinds/trait/trait_definition.rs` | 0 | 1 | 5 | 5 | 97 |
| m22 | `TraitMethodLowering` | form | `module_body/kinds/trait/trait_method_lowering.rs` | 1 | 5 | 0 | 2 | 102 |
| m23 | `ImplAssociatedTypes` | form | `module_body/kinds/impl/impl_associated_types.rs` | 1 | 3 | 0 | 2 | 75 |
| m23 | `ImplMethods` | form | `module_body/kinds/impl/impl_methods.rs` | 2 | 4 | 0 | 2 | 110 |
| m24 | `ImplDefinition` | kind | `module_body/kinds/impl/impl_definition.rs` | 0 | 4 | 5 | 5 | 106 |
| m25 | `RustTraitDefinition` | kind | `module_body/kinds/rust_trait/rust_trait_definition.rs` | 0 | 2 | 5 | 5 | 99 |
| m25 | `StructuralTraitChecking` | request | `requests/operations/structural_trait_checking.rs` | 3 | 1 | 1 | 2 | 16 |
| m25 | `StructuralTraits` | existing | `views/declarations/structural_traits.rs` | 0 | 0 | 0 | 0 | 0 |
| m26 | `AtTopLevel` | operation | `expansion/lowering/top_level_selection.rs` | 3 | 0 | 1 | 1 | 12 |
| m26 | `DefinitionDeclaring` | request | `requests/modules/definition_declaring.rs` | 1 | 1 | 1 | 2 | 14 |
| m26 | `DoForm` | form | `expression/kernel/do_form.rs` | 0 | 1 | 3 | 4 | 4 |
| m26 | `FailedDefinitionBinding` | request | `requests/failed/failed_definition_binding.rs` | 1 | 1 | 1 | 2 | 14 |
| m26 | `HeadExpansion` | request | `requests/macros/head_expansion.rs` | 1 | 1 | 1 | 2 | 14 |
| m26 | `KernelForms` | registry | `expansion/lowering/kernel_forms.rs` | 0 | 1 | 0 | 1 | 48 |
| m26 | `KernelOperation` | trait | `expansion/lowering/kernel_operation.rs` | 0 | 0 | 0 | 0 | 10 |
| m26 | `SplicedDo` | form | `expression/kernel/spliced_do.rs` | 1 | 2 | 0 | 2 | 11 |
| m26 | `TopLevelSelection` | registry | `expansion/lowering/top_level_selection.rs` | 0 | 0 | 0 | 0 | 30 |
| m26 | `UnmovedKernelForm` | temporary | `expression.rs` | 0 | 0 | 0 | 0 | 20 |
| m26 | `WrittenFormRegistration` | form | `module_body/written_form_registration.rs` | 3 | 7 | 0 | 2 | 98 |
| m27 | `ModuleBody` | form | `module_body.rs` | 3 | 6 | 0 | 3 | 59 |
| m28 | `DocumentedTermChecking` | request | `requests/compile_time/documented_term_checking.rs` | 1 | 1 | 1 | 2 | 14 |
| m28 | `ModuleBodyExpansion` | form | `module_body/module_body_expansion.rs` | 1 | 2 | 0 | 2 | 17 |
| m28 | `ModuleBodyRequest` | request | `requests/modules/module_body_request.rs` | 1 | 1 | 1 | 2 | 14 |
| m28 | `ModuleHandlers` | handlers | `expansion/runs/module_handlers.rs` | 0 | 0 | 0 | 0 | 52 |
| m28 | `PendingMacroCompilation` | request | `requests/macros/pending_macro_compilation.rs` | 1 | 1 | 1 | 2 | 14 |
| n01 | `DeclaredNames` | owner | `state/failed/declared_names.rs` | 1 | 6 | 0 | 6 | 7 |
| n02 | `FailedBodyBinding` | request | `requests/failed/failed_body_binding.rs` | 1 | 1 | 1 | 2 | 14 |
| n02 | `FailedBodyDefinitions` | form | `failed/failed_body_definitions.rs` | 1 | 5 | 0 | 3 | 65 |
| n02 | `FailedDefiners` | form | `failed/failed_definers.rs` | 2 | 7 | 0 | 3 | 59 |
| n02 | `FailureHandlers` | handlers | `expansion/runs/failure_handlers.rs` | 0 | 0 | 0 | 0 | 32 |
| n02 | `MacroApplication` | request | `requests/macros/macro_application.rs` | 1 | 1 | 1 | 2 | 14 |
| n03 | `AnsweringMacroSearch` | form | `macros/answering_macro_search.rs` | 2 | 3 | 0 | 2 | 17 |
| n03 | `MacroHandlers` | handlers | `expansion/runs/macro_handlers.rs` | 0 | 0 | 0 | 0 | 82 |
| n03 | `TrialExpansion` | request | `requests/macros/trial_expansion.rs` | 1 | 1 | 1 | 2 | 14 |
| n04 | `DefiningCall` | view | `views/facets/defining_call.rs` | 3 | 3 | 0 | 2 | 13 |
| n04 | `DefinitionScopes` | view | `views/facets/definition_scopes.rs` | 2 | 3 | 0 | 2 | 18 |
| n04 | `TermLookup` | view | `views/names/term_lookup.rs` | 2 | 4 | 0 | 3 | 23 |
| n04 | `WrittenModulePath` | view | `views/facets/written_module_path.rs` | 3 | 2 | 0 | 2 | 17 |
| t01 | `FunctionType` | form | `types/function_type.rs` | 1 | 2 | 0 | 2 | 18 |
| t01 | `KernelApplication` | form | `types/kernel_application.rs` | 0 | 3 | 0 | 2 | 0 |
| t01 | `NamedType` | form | `types/named_type.rs` | 1 | 4 | 0 | 2 | 39 |
| t01 | `ReferenceType` | form | `types/reference_type.rs` | 1 | 2 | 0 | 2 | 24 |
| t01 | `TypeApplication` | form | `types/type_application.rs` | 1 | 4 | 0 | 2 | 48 |
| t01 | `WhereType` | form | `types/where_type.rs` | 1 | 2 | 0 | 2 | 12 |
| t01 | `WithType` | form | `types/with_type.rs` | 1 | 2 | 0 | 2 | 14 |
| t02 | `LoweringHandlers` | handlers | `expansion/lowering/lowering_handlers.rs` | 0 | 0 | 0 | 0 | 82 |
| t02 | `RustTraitImplementor` | form | `types/rust_trait_implementor.rs` | 1 | 5 | 0 | 2 | 61 |
| t03 | `BoundSelection` | form | `types/bound_selection.rs` | 1 | 2 | 0 | 2 | 26 |
| t03 | `FieldBoundForm` | form | `types/field_bound_form.rs` | 0 | 2 | 0 | 2 | 0 |
| t03 | `TypeParameters` | form | `types/type_parameters.rs` | 1 | 3 | 0 | 2 | 41 |
| t03 | `TypeSelection` | registry | `expansion/lowering/type_selection.rs` | 0 | 2 | 0 | 1 | 11 |
| r01 | `RustLeafClauses` | form | `rust/rust_leaf_clauses.rs` | 2 | 5 | 0 | 3 | 93 |
| p01 | `NamePattern` | form | `pattern/name_pattern.rs` | 1 | 3 | 0 | 2 | 47 |
| p01 | `PatternHead` | value | `views/heads/pattern_head.rs` | 1 | 4 | 0 | 4 | 20 |
| p02 | `PatternArguments` | form | `pattern/pattern_arguments.rs` | 1 | 3 | 0 | 2 | 28 |
| p02 | `PatternLowering` | request | `requests/lowering/pattern_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| p02 | `PatternSelection` | registry | `expansion/lowering/pattern_selection.rs` | 0 | 2 | 0 | 1 | 26 |
| p02 | `StructPattern` | form | `pattern/struct_pattern.rs` | 2 | 2 | 0 | 2 | 10 |
| p02 | `VariantPattern` | form | `pattern/variant_pattern.rs` | 2 | 3 | 0 | 2 | 26 |
| e01 | `RecoveredErrors` | existing | `state/reports/recovered_errors.rs` | 0 | 0 | 0 | 0 | 4 |
| e02 | `BorrowForm` | form | `expression/kernel/borrow_form.rs` | 0 | 1 | 3 | 4 | 5 |
| e02 | `DerefForm` | form | `expression/kernel/deref_form.rs` | 0 | 1 | 3 | 4 | 5 |
| e02 | `IfForm` | form | `expression/kernel/if_form.rs` | 0 | 1 | 3 | 4 | 16 |
| e02 | `InferForm` | form | `expression/kernel/infer_form.rs` | 0 | 1 | 3 | 4 | 5 |
| e02 | `MacroForm` | form | `expression/kernel/macro_form.rs` | 0 | 0 | 3 | 3 | 14 |
| e02 | `QuoteForm` | form | `expression/kernel/quote_form.rs` | 0 | 1 | 3 | 4 | 4 |
| e02 | `RecurForm` | form | `expression/kernel/recur_form.rs` | 0 | 1 | 3 | 4 | 7 |
| e02 | `TryForm` | form | `expression/kernel/try_form.rs` | 0 | 1 | 3 | 4 | 5 |
| e03 | `CollectionLowering` | form | `expression/kernel/collection_lowering.rs` | 0 | 6 | 3 | 5 | 0 |
| e03 | `FunctionForm` | form | `expression/kernel/function_form.rs` | 0 | 2 | 3 | 4 | 27 |
| e03 | `MatchForm` | form | `expression/kernel/match_form.rs` | 0 | 2 | 3 | 4 | 25 |
| e03 | `RustLeafForm` | form | `expression/kernel/rust_leaf_form.rs` | 0 | 1 | 3 | 4 | 14 |
| e04 | `FieldAccessForm` | form | `expression/kernel/field_access_form.rs` | 0 | 1 | 3 | 4 | 8 |
| p01 | `FieldKeyword` | value | `views/names/field_keyword.rs` | 1 | 6 | 0 | 6 | 29 |
| e04 | `FieldKeywordCall` | form | `expression/call/field_keyword_call.rs` | 1 | 2 | 0 | 2 | 13 |
| e04 | `FieldReader` | form | `expression/call/field_reader.rs` | 1 | 2 | 0 | 2 | 19 |
| e04 | `NewForm` | form | `expression/kernel/new_form.rs` | 0 | 6 | 3 | 4 | 62 |
| e05 | `CallArguments` | form | `expression/call/call_arguments.rs` | 1 | 2 | 0 | 2 | 25 |
| e05 | `VariantCall` | form | `expression/call/variant_call.rs` | 2 | 4 | 0 | 2 | 54 |
| x01 | `ExpansionCheckpoint` | value | `macros/expansion_checkpoint.rs` | 5 | 2 | 0 | 2 | 20 |
| x01 | `ExpansionPlacement` | view | `views/macros/expansion_placement.rs` | 2 | 3 | 0 | 2 | 23 |
| x01 | `ExpansionPlacing` | request | `views/macros/expansion_placing.rs` | 0 | 0 | 1 | 1 | 8 |
| x01 | `MacroCall` | value | `macros/macro_call.rs` | 3 | 4 | 0 | 4 | 0 |
| x01 | `MacroInput` | view | `views/macros/macro_input.rs` | 4 | 4 | 0 | 2 | 33 |
| x01 | `MacroInputReading` | request | `views/macros/macro_input_reading.rs` | 0 | 0 | 1 | 1 | 8 |
| x01 | `MacroOutput` | view | `views/macros/macro_output.rs` | 3 | 8 | 0 | 2 | 62 |
| x01 | `MacroOutputAdmission` | request | `views/macros/macro_output_admission.rs` | 0 | 0 | 1 | 1 | 8 |
| x02 | `Interpretation` | request | `requests/macros/interpretation.rs` | 1 | 1 | 1 | 2 | 14 |
| x02 | `InterpreterRun` | handlers | `expansion/host/interpreter_run.rs` | 0 | 0 | 0 | 0 | 30 |
| x02 | `MacroClosureRequest` | request | `requests/macros/macro_closure_request.rs` | 1 | 1 | 1 | 2 | 14 |
| x02 | `MacroStep` | form | `macros/macro_step.rs` | 1 | 4 | 0 | 2 | 63 |
| x03 | `ExpansionLowering` | request | `requests/macros/expansion_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| x03 | `HeadExpansionRun` | form | `macros/head_expansion_run.rs` | 1 | 4 | 0 | 2 | 37 |
| x03 | `MacroApplicationRun` | form | `macros/macro_application_run.rs` | 1 | 4 | 0 | 2 | 28 |
| x03 | `TrialExpansionRun` | form | `macros/trial_expansion_run.rs` | 2 | 3 | 0 | 2 | 29 |
| x04 | `MacroAsFunction` | form | `macros/macro_as_function.rs` | 2 | 5 | 0 | 2 | 44 |
| x04 | `MacroValue` | form | `expression/call/macro_value.rs` | 2 | 3 | 0 | 2 | 19 |
| e06 | `Call` | form | `expression/call/call.rs` | 1 | 4 | 0 | 2 | 24 |
| e06 | `ExpressionSelection` | registry | `expansion/lowering/expression_selection.rs` | 0 | 3 | 0 | 1 | 133 |
| e06 | `InExpression` | operation | `expansion/lowering/expression_selection.rs` | 2 | 0 | 1 | 1 | 12 |
| e06 | `SymbolReference` | form | `expression/call/symbol_reference.rs` | 1 | 3 | 0 | 2 | 31 |
| e06 | `TypeNoteScope` | value | `state/reports/type_note_scope.rs` | 0 | 4 | 1 | 4 | 19 |
| b01 | `Body` | form | `body/body.rs` | 1 | 4 | 0 | 2 | 29 |
| b01 | `BodyItemLowering` | request | `requests/lowering/body_item_lowering.rs` | 1 | 1 | 1 | 2 | 14 |
| b01 | `BodyItemSelection` | registry | `expansion/lowering/body_item_selection.rs` | 1 | 5 | 0 | 2 | 56 |
| b01 | `InBody` | operation | `expansion/lowering/body_item_selection.rs` | 3 | 0 | 1 | 1 | 12 |
| b01 | `Let` | form | `body/let_form.rs` | 0 | 2 | 3 | 5 | 15 |
| b01 | `RestOfBody` | existing | `requests/rest_of_body.rs` | 0 | 0 | 0 | 0 | 0 |
| x05 | `CompileTimeChecking` | request | `requests/compile_time/compile_time_checking.rs` | 1 | 1 | 1 | 2 | 14 |
| x05 | `MacroClosureLookup` | form | `macros/macro_closure_lookup.rs` | 2 | 2 | 0 | 2 | 25 |
| x05 | `MacroCompilation` | form | `macros/macro_compilation.rs` | 1 | 4 | 0 | 2 | 47 |
| c01 | `CompileTimeHandlers` | handlers | `expansion/runs/compile_time_handlers.rs` | 0 | 0 | 0 | 0 | 52 |
| c01 | `EvaluatedGlobal` | request | `requests/compile_time/evaluated_global.rs` | 1 | 1 | 1 | 2 | 14 |
| c01 | `GlobalEvaluation` | form | `compile_time/global_evaluation.rs` | 2 | 2 | 0 | 2 | 27 |
| c01 | `GlobalLowering` | form | `compile_time/global_lowering.rs` | 2 | 4 | 0 | 2 | 74 |
| c02 | `CompileTimeCheck` | form | `compile_time/compile_time_check.rs` | 1 | 10 | 0 | 2 | 115 |
| c03 | `DocstringNotesLookup` | form | `compile_time/documented_terms/docstring_notes_lookup.rs` | 0 | 3 | 0 | 2 | 13 |
| c03 | `DocumentedTermCheck` | form | `compile_time/documented_terms/documented_term_check.rs` | 2 | 4 | 0 | 2 | 31 |
| c03 | `NotedTermReading` | form | `compile_time/documented_terms/noted_term_reading.rs` | 1 | 2 | 0 | 2 | 12 |
| l01 | `HiddenModuleWarnings` | owner | `state/modules/hidden_module_warnings.rs` | 1 | 3 | 0 | 3 | 32 |
| l01 | `ImportingModule` | view | `views/names/importing_module.rs` | 3 | 5 | 0 | 4 | 15 |
| n05 | `DefinitionOverFailed` | view | `views/names/definition_over_failed.rs` | 2 | 3 | 0 | 2 | 19 |
| n05 | `DuplicateNote` | view | `views/names/duplicate_note.rs` | 0 | 1 | 0 | 1 | 5 |
| n05 | `HiddenTypeWarning` | view | `views/names/hidden_type_warning.rs` | 5 | 3 | 0 | 2 | 25 |
| n05 | `ImportBinder` | view | `views/names/import_binder.rs` | 4 | 2 | 0 | 2 | 37 |
| n05 | `NameDefiner` | view | `views/names/name_definer.rs` | 8 | 8 | 0 | 5 | 84 |
| l02 | `BuiltinExport` | existing | `views/modules/builtin_export.rs` | 0 | 0 | 0 | 0 | 0 |
| l02 | `BuiltinModule` | view | `views/modules/builtin_module.rs` | 3 | 3 | 0 | 2 | 36 |
| l02 | `ModuleLoad` | form | `modules/module_load.rs` | 2 | 4 | 0 | 2 | 76 |
| l02 | `SourceModuleLoad` | form | `modules/source_module_load.rs` | 2 | 5 | 0 | 2 | 44 |
| l03 | `Import` | form | `modules/import.rs` | 2 | 4 | 0 | 2 | 73 |
| l03 | `ImportedName` | view | `views/modules/imported_name.rs` | 3 | 5 | 0 | 3 | 61 |
| l03 | `MissingExport` | view | `views/modules/missing_export.rs` | 1 | 4 | 0 | 2 | 42 |
| l03 | `UsePath` | view | `views/modules/use_path.rs` | 2 | 2 | 0 | 2 | 28 |
| h02 | `DefinitionQueriesFacet` | facet | `views/facets/definition_queries_facet.rs` | 1 | 1 | 4 | 5 | 23 |
| h02 | `ExpansionCallbacksFacet` | facet | `expansion/host/expansion_callbacks_facet.rs` | 1 | 1 | 4 | 5 | 41 |
| h02 | `GlobalValuesFacet` | facet | `expansion/host/global_values_facet.rs` | 1 | 1 | 1 | 2 | 10 |
| h02 | `GroupLending` | handlers | `expansion/host/group_lending.rs` | 0 | 0 | 0 | 0 | 75 |
| h02 | `MacroHost` | host | `expansion/host.rs` | 1 | 1 | 3 | 4 | 20 |
| h02 | `ModuleNotesFacet` | facet | `views/facets/module_notes_facet.rs` | 1 | 1 | 2 | 3 | 11 |
| h02 | `ModuleQueriesFacet` | facet | `views/facets/module_queries_facet.rs` | 1 | 1 | 6 | 7 | 56 |
| h02 | `NameComparisonFacet` | facet | `views/facets/name_comparison_facet.rs` | 1 | 1 | 2 | 3 | 10 |
| h02 | `SourceQueriesFacet` | facet | `views/facets/source_queries_facet.rs` | 1 | 1 | 4 | 5 | 30 |
| h02 | `WarningsFacet` | facet | `views/facets/warnings_facet.rs` | 1 | 1 | 1 | 2 | 3 |
| z01 | `ShadowedNames` | existing | `assembly/shadowed_names.rs` | 0 | 0 | 0 | 0 | 0 |
| z01 | `TopLevelLookup` | existing | `assembly/top_level_lookup.rs` | 0 | 0 | 0 | 0 | 0 |
| z01 | `DiagnosticHandOver` | view | `views/diagnostic_hand_over.rs` | 2 | 4 | 0 | 4 | 24 |
| z01 | `LintHandOff` | existing | `state/records/lint_records/lint_hand_off.rs` | 0 | 0 | 0 | 0 | 0 |
| z01 | `ProgramAssembly` | root view | `assembly/program_assembly.rs` | 1 | 4 | 0 | 2 | 31 |
| z02 | `InputClassification` | session view | `session/input_classification.rs` | 1 | 3 | 0 | 2 | 30 |
| z02 | `SurveyedInputs` | session view | `session/surveyed_inputs.rs` | 1 | 2 | 0 | 2 | 25 |
| u01 | `NameProblems` | problems | `problems/name_problems.rs` | 0 | 4 | 0 | 4 | 113 |
| u01 | `RustTemplateProblems` | problems | `problems/rust_template_problems.rs` | 0 | 5 | 0 | 5 | 59 |
| u01 | `SetAsideNotes` | problems | `problems/set_aside_notes.rs` | 0 | 4 | 0 | 4 | 24 |
| u01 | `StructuralClauseProblems` | problems | `problems/structural_clause_problems.rs` | 0 | 5 | 0 | 5 | 120 |
| u01 | `StructuralKeyProblems` | problems | `problems/structural_key_problems.rs` | 0 | 5 | 0 | 5 | 69 |
| u01 | `TemplateSpelling` | value | `shape/template_spelling.rs` | 0 | 0 | 0 | 0 | 25 |
| u01 | `TypePlaceholderProblems` | problems | `problems/type_placeholder_problems.rs` | 0 | 4 | 0 | 4 | 58 |
| u02 | `FormPlacementProblems` | problems | `problems/form_placement_problems.rs` | 0 | 6 | 0 | 6 | 64 |
| u02 | `LocalModuleProblems` | problems | `problems/local_module_problems.rs` | 0 | 6 | 0 | 6 | 83 |
| u02 | `MacroLimitProblems` | problems | `problems/macro_limit_problems.rs` | 0 | 5 | 0 | 5 | 72 |
| u02 | `ModuleProblems` | problems | `problems/module_problems.rs` | 0 | 5 | 0 | 5 | 94 |
| u02 | `RecurProblems` | problems | `problems/recur_problems.rs` | 0 | 4 | 0 | 4 | 53 |
| u02 | `ValuePositionProblems` | problems | `problems/value_position_problems.rs` | 0 | 5 | 0 | 5 | 56 |
| u03 | `AssociatedTypeProblems` | problems | `problems/associated_type_problems.rs` | 0 | 3 | 0 | 3 | 43 |
| u03 | `CompileTimeProblems` | problems | `problems/compile_time_problems.rs` | 0 | 7 | 0 | 7 | 97 |
| u03 | `FieldKeywordProblems` | problems | `problems/field_keyword_problems.rs` | 0 | 5 | 0 | 5 | 50 |
| u03 | `ImplProblems` | problems | `problems/impl_problems.rs` | 0 | 7 | 0 | 7 | 76 |
| u03 | `WrittenTypeProblems` | problems | `problems/written_type_problems.rs` | 0 | 7 | 0 | 7 | 68 |
| u04 | `DefinitionSaver` | view | `state/saved/definition_saver.rs` | 3 | 9 | 0 | 4 | 120 |
| u04 | `PendingDefinitions` | existing | `state/saved/pending_definitions.rs` | 0 | 0 | 0 | 0 | 65 |
| u04 | `SavedDefinitions` | owner | `state/saved/saved_definitions.rs` | 2 | 8 | 0 | 1 | 100 |
| u04 | `SavedTables` | value | `state/saved/saved_tables.rs` | 2 | 0 | 0 | 0 | 12 |
| u05 | `PreludeTables` | value | `state/modules/saved_prelude/prelude_tables.rs` | 8 | 1 | 0 | 1 | 40 |
| u05 | `UnreadablePrelude` | value | `state/modules/saved_prelude/unreadable_prelude.rs` | 1 | 1 | 0 | 0 | 15 |
| u06 | `ClauseReading` | view | `views/declarations/clause_reading.rs` | 3 | 8 | 0 | 1 | 100 |
| u07 | `ShapeOrigin` | value | `shape/shape_origin.rs` | 2 | 7 | 0 | 5 | 90 |
| u07 | `ShapeProblems` | value | `shape/shape_problems.rs` | 0 | 4 | 0 | 3 | 30 |
| u08 | `RecurArguments` | view | `expression/kernel/recur_arguments.rs` | 1 | 6 | 0 | 1 | 55 |
| u09 | `CompileTimeChecks` | owner | `state/values/compile_time_checks.rs` | 1 | 3 | 0 | 3 | 35 |
| u09 | `FailedGlobals` | owner | `state/values/failed_globals.rs` | 1 | 6 | 0 | 6 | 45 |
| u10 | `ModuleNoteLookup` | view | `views/modules/module_note_lookup.rs` | 2 | 1 | 0 | 1 | 20 |
| u10 | `PreludeNotes` | owner | `state/modules/prelude_notes.rs` | 1 | 3 | 0 | 3 | 25 |
| u10 | `WrittenNotes` | owner | `state/modules/written_notes.rs` | 2 | 6 | 0 | 6 | 55 |
| q01 | `EntryScope` | value | `session/entry_scope.rs` | 1 | 2 | 0 | 2 | 20 |
| q01 | `ExpansionSession` | root | `session.rs` | 2 | 6 | 0 | 6 | 45 |
| q01 | `SessionEntries` | session view | `session/session_entries.rs` | 2 | 7 | 0 | 3 | 110 |
| q01 | `SessionLowering` | session view | `session/session_lowering.rs` | 2 | 7 | 0 | 5 | 65 |
| q01 | `SessionReading` | session view | `session/session_reading.rs` | 2 | 6 | 0 | 5 | 55 |
| q01 | `SessionSources` | view | `session/session_sources.rs` | 1 | 2 | 0 | 2 | 30 |
| z03 | `Expander` | root | `mod.rs` | 1 | 7 | 0 | 7 | 45 |

### 9.2 Each object: responsibility, state, injection, collaborators, SOLID and shape

Every object puts its behavior in impl blocks, has no free function, takes its dependencies through its constructor or the requests in its bounds, and lives in its own file. "Bounds" are the requests and scope changes a generic object names; "Asks" are those a concrete object asks of `Expansion`; "Uses" are the objects it calls or holds; "Used by" is computed from every other object.

**s01 `ExpansionContext`** (value, `state/expansion_context.rs`)

- Responsibility: Where expansion is now: the module, the phase, the macro depth, the nesting depth and the running macro's introduction scope.
- State: module: Option<ModuleId>, phase: Phase, macro_depth: MacroDepth, nesting: NestingDepth, introductions: Vec<Scope>. Injected: default.
- Bounds: none. Uses: none. Used by: `Current`, `Expansion`, `ExpansionReading`, `ExpressionSelection`, `GlobalLowering`, `MacroApplicationRun`, `MacroCompilation`, `MacroStep`, `ModuleBodyExpansion`, `ScopeHandlers`, `SessionEntries`, `SessionLowering`.
- SOLID: S, where expansion is now: the module, the phase, the macro depth, the nesting depth and the running macro's introduction scope; O, a new case of what it describes is a variant or a field; `Current`, `Expansion` read it by name, so they change only for that case; L, plain data that `Current`, `Expansion`, `ExpressionSelection` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 5 fields, 5 inherent methods, 1 trait method (6 non-private counting trait methods). Replaces five fields of `Expander` and the eight hand-written restores; it changes only through its `ScopeChange` impl in `ScopeHandlers`, which restores it. Methods: `new`, `in_module`, `in_phase`, `one_macro_deeper`, `nested`; `module`, `phase` and the depths are public fields (rule 4 value).

**s02 `SavedModules`** (value, `state/modules/saved_prelude/saved_modules.rs`)

- Responsibility: The part of the module graph the saved prelude keeps: the module notes and the expanded modules in load order.
- State: notes: ModuleNotes, expanded: ExpandedModules, serialized in that order. Injected: `PreludeCapture`, from the `ModuleGraph` it takes; `PreludeInstall` moves both back into the graph.
- Bounds: none. Uses: `ExpandedModules`. Used by: `PreludeState`.
- SOLID: S, the saved part of the module graph; O, a new saved module table is one more field; L, plain data; I, it names no request; D, it depends on owner types only.
- Shape: 2 fields, 0 methods. `ModuleGraph` holds `&'s mut SourceMap` and cannot be deserialized, so its two saved tables travel in this value. With `ProgramBindings`, `MacroRecords`, `TypeDeclarations` and `CompileTimeValues` it replaces `PreludeState`'s field `tables: ExpansionTables`, in today's field order, so `prelude-state.bin` keeps its bytes.

**s02 `CompileTimeValues`** (group, `state/values.rs`)

- Responsibility: The compile-time global state.
- State: table: GlobalTable, checks: CompileTimeChecks, failed: FailedGlobals, saved_values: SavedValues<Value>, saved_definitions: SavedDefinitions. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: none. Used by: `Expansion`, `ExpansionGroups`, `PreludeState`.
- SOLID: S, the compile-time global state; O, a new owner of the same handoff is one more field (5 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `values`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 5 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods). Takes `ExpansionTables::save_lowered_globals` and `restore_lowered_globals` as `GlobalTable` methods over `ExpandedModules`.

**s02 `ExpandedModules`** (owner, `state/modules/expanded_modules.rs`)

- Responsibility: Keeps the expanded core modules in completion order.
- State: expanded: FxHashMap<ModuleId, CoreModule>, order: Vec<ModuleId>. Injected: default.
- Bounds: none. Uses: none. Used by: `ModuleBodyExpansion`, `ModuleGraph`, `ProgramAssembly`, `RustLeafClauses`, `SavedModules`.
- SOLID: S, keeps the expanded core modules in completion order; O, a new question about its state is a method here (5 of 7 non-private today); past 7 it splits; L, `ModuleGraph` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes `tables.expanded` and `tables.order`; `take_modules` becomes `take_in_order`.
- Takes: `take_modules` (1).

**s02 `MacroRecords`** (group, `state/macros.rs`)

- Responsibility: The macro state: definitions, saved closures, origins and answering macros.
- State: table: MacroTable, saved: SavedValues<Closure>, origins: MacroOrigins, answering: AnsweringMacros. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: `AnsweringMacros`, `MacroTable`. Used by: `Expansion`, `ExpansionGroups`, `PreludeState`.
- SOLID: S, the macro state: definitions, saved closures, origins and answering macros; O, a new owner of the same handoff is one more field (4 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `macros`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on `AnsweringMacros`, `MacroTable`; never on `Expansion` or `Expander`.
- Shape: 4 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**s02 `ModuleGraph`** (group, `state/modules.rs`)

- Responsibility: The state of the loaded modules.
- State: files: SourceFiles, registry: ModuleRegistry, text_modules: LoadedTextModules, hidden: HiddenModuleWarnings, expanded: ExpandedModules, notes: ModuleNotes, prelude: PreludeSnapshot. Injected: struct literal in `Expander::new`.
- Bounds: none. Uses: `ExpandedModules`, `HiddenModuleWarnings`, `PreludeSnapshot`, `SourceFiles`. Used by: `Expansion`, `ExpansionGroups`, `ExpansionReading`.
- SOLID: S, the state of the loaded modules; O, a new owner of the same handoff is one more field (7 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `modules`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on `ExpandedModules`, `HiddenModuleWarnings`, `PreludeSnapshot`, `SourceFiles`; never on `Expansion` or `Expander`.
- Shape: 7 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**s02 `ProgramBindings`** (group, `state/program_bindings.rs`)

- Responsibility: The binding state: scopes, the binding table and the binding arena.
- State: scopes: Scopes, table: BindingTable, arena: BindingArena. Injected: default, or filled by `PreludeInstall` from the saved prelude.
- Bounds: none. Uses: none. Used by: `Expansion`, `ExpansionGroups`, `ExpansionReading`, `PreludeState`.
- SOLID: S, the binding state: scopes, the binding table and the binding arena; O, a new owner of the same handoff is one more field (3 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `bindings`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods). Takes `ExpansionTables::forget_locals` as `BindingTable::forget_locals(&arena)`.

**s02 `TypeDeclarations`** (group, `state/declarations.rs`)

- Responsibility: What module definitions declared for later definitions.
- State: traits: DeclaredTraits, enums: DeclaredEnums, paths: TraitPaths, claims: StructuralPathClaims. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: `DeclaredEnums`, `DeclaredTraits`, `TraitPaths`. Used by: `Expansion`, `ExpansionGroups`, `PreludeState`.
- SOLID: S, what module definitions declared for later definitions; O, a new owner of the same handoff is one more field (4 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `declarations`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on `DeclaredEnums`, `DeclaredTraits`, `TraitPaths`; never on `Expansion` or `Expander`.
- Shape: 4 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**s03 `ExpansionLimits`** (group, `state/limits.rs`)

- Responsibility: The budgets each source form spends and the count of lowered forms.
- State: budgets: BudgetArena, work: ExpansionWork. Injected: default.
- Bounds: none. Uses: none. Used by: `Expansion`, `ExpansionGroups`.
- SOLID: S, the budgets each source form spends and the count of lowered forms; O, a new owner of the same handoff is one more field (2 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `limits`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**s03 `DefParts`** (existing, `shape/def_parts.rs`)

- Responsibility: Reads a written `def` form's binder and value.
- State: binder and value forms. Injected: `of(form)`.
- Bounds: none. Uses: none. Used by: `RejectedDefinitions`.
- SOLID: S, reads a written `def` form's parts; O, unchanged by this plan beyond its move to `shape/def_parts.rs`; L, no trait; I, it names no request; D, it depends on `BinderForm` only.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Today's `def_parts.rs`; it replaced `Expander::misplaced_def_parts` after round 6 measured.

**s03 `RejectedDefinitions`** (existing, `state/failed/rejected_definitions.rs`)

- Responsibility: Collects the `def` forms a body rejected while one body item lowers, so the body binds their names as placeholders.
- State: names: Option<Vec<Form>>. Injected: default.
- Bounds: none. Uses: `DefParts`. Used by: `Body`, `ExpressionSelection`, `FailedDefinitions`.
- SOLID: S, collects the rejected `def` forms of one body item; O, unchanged by this plan beyond its move to `state/failed/rejected_definitions.rs`; it changes only when what it holds changes; L, no trait; `FailedDefinitions` holds it by its concrete type; I, it names no request; D, it depends on `DefParts` only; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (3 non-private counting trait methods). Today's `rejected_definitions.rs`, which replaced the `failed_body_definitions` vector after round 6 measured; its owner `FailedBodyNames` is gone, and `RestOfBody` records the failed bindings it forgets.

**s03 `FailedDefinitions`** (group, `state/failed.rs`)

- Responsibility: Names that failing definers declared and definitions reported as duplicates.
- State: declared: DeclaredNames, rejected: RejectedDefinitions, duplicates: DuplicateDefinitions. Injected: default.
- Bounds: none. Uses: `DeclaredNames`, `DuplicateDefinitions`, `RejectedDefinitions`. Used by: `Expansion`, `ExpansionGroups`.
- SOLID: S, names that failing definers declared and definitions reported as duplicates; O, a new owner of the same handoff is one more field (3 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `failed`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on `DeclaredNames`, `DuplicateDefinitions`, `RejectedDefinitions`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**s03 `Reports`** (group, `state/reports.rs`)

- Responsibility: What expansion reports.
- State: problems: ProblemReport, recovered: RecoveredErrors, type_note: TypeNote. Injected: default.
- Bounds: none. Uses: `RecoveredErrors`. Used by: `Expansion`, `ExpansionGroups`.
- SOLID: S, what expansion reports; O, a new owner of the same handoff is one more field (3 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `reports`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on `RecoveredErrors`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods). `recover` (keep a recovered error, refuse at compile-time phase) moves to `RecoveredErrors::recover(diagnostic, phase, span)`.

**s03 `SessionRecords`** (group, `state/records.rs`)

- Responsibility: What tools need from an expansion.
- State: inputs: RecordedInputs, evaluated: EvaluatedForms. Injected: `Expander::evaluating` sets `evaluated`.
- Bounds: none. Uses: none. Used by: `Expansion`, `ExpansionGroups`, `ExpansionReading`.
- SOLID: S, what tools need from an expansion; O, a new owner of the same handoff is one more field (2 of 10); a new handoff is a new group in `Expansion`; L, plain data with public fields (rule 4) that `Expansion` holds as `records`; `PreludeInstall` and the handlers reach its owners by field; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**s04 `Current`** (request, `requests/current.rs`)

- Responsibility: Asks for the current `ExpansionContext`, read-only; a form changes the context only by running a body within a new one, through `ExpansionContext: ScopeChange`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `ExpansionContext`. Used by: `ExpansionCallbacksFacet`, `ExpressionSelection`, `FailedDefiners`, `GlobalLowering`, `MacroApplicationRun`, `MacroAsFunction`, `MacroCompilation`, `MacroStep`, `ModuleBodyExpansion`, `SessionEntries`, `SessionLowering`.
- SOLID: S, asks for the current `ExpansionContext`, read-only; a form changes the context only by running a body within a new one, through `ExpansionContext: ScopeChange`; O, a new asker adds no edit here; its answer `&'a ExpansionContext` changes only with what its handler returns; L, `SourceHandlers` answers it in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `ExpansionContext`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**s04 `Expansion`** (context, `expansion.rs`)

- Responsibility: Holds the nine state groups and the context of one expansion run. Only `expansion/` reads them; the roots take them through two handoffs.
- State: the ten groups, as private fields from z03 (until then `pub(in crate::expand)`, because the unmoved methods of `Expander` read them). Injected: `Expansion::new(sources, module_sources)`; `PreludeInstall` fills it from a saved prelude.
- Bounds: none. Uses: `ProgramBindings`, `MacroRecords`, `CompileTimeValues`, `TypeDeclarations`, `ModuleGraph`, `Reports`, `FailedDefinitions`, `ExpansionLimits`, `SessionRecords`, `ExpansionContext`, `ExpansionGroups`, `ExpansionReading`.
- SOLID: S, holds the state of one run; O, a new handoff is a new group and one field here (10 of 10); a new request adds a type and a handler, never a method here; L, the concrete context: every handler is written for it, and a form's test substitutes a fixture context that handles the form's requests; I, it names no request; D, it depends on the ten groups and the two handoff types.
- Shape: 10 fields, 3 inherent methods, 0 trait methods (3 non-private): `new`; `into_groups(self) -> ExpansionGroups<'s>`, for the three roots that consume a finished expansion (`ProgramAssembly`, `PreludeCapture`, `LonePreludeModule`); `reading(&self) -> ExpansionReading<'_, 's>`, for `SessionReading`'s shared queries. Every other root reaches state through requests. Rust makes a private field visible to the module that declares it and its descendants, so the compiler, not a convention, keeps every other folder off the fields once z03 drops their visibility.

**s04 `ExpansionGroups`** (group, `expansion/groups.rs`)

- Responsibility: The groups of a finished expansion, handed by value to the root that consumes it.
- State: the nine groups but the context, as public fields (rule 4). Injected: `Expansion::into_groups`.
- Bounds: none. Uses: `ProgramBindings`, `MacroRecords`, `CompileTimeValues`, `TypeDeclarations`, `ModuleGraph`, `Reports`, `FailedDefinitions`, `ExpansionLimits`, `SessionRecords`. Used by: `Expansion`, `LonePreludeModule`, `PreludeCapture`, `ProgramAssembly`.
- SOLID: S, the handoff of a finished expansion; O, a new group is one more field (9 of 10); L, plain data; I, it names no request; D, it depends on the groups only.
- Shape: 9 fields, 0 methods.

**s04 `ExpansionReading`** (group, `expansion/reading.rs`)

- Responsibility: Shared borrows of the groups a session's read-only queries and the stage's unit tests read.
- State: `bindings: &ProgramBindings`, `modules: &ModuleGraph<'s>`, `records: &SessionRecords`, `context: &ExpansionContext`. Injected: `Expansion::reading(&self)`.
- Bounds: none. Uses: `ProgramBindings`, `ModuleGraph`, `SessionRecords`, `ExpansionContext`. Used by: `Expansion`, `SessionReading`.
- SOLID: S, the shared handoff for `&self` queries; O, a new query over another group is one more field (4 of 10); L, plain data; I, it names no request; D, it depends on the groups only.
- Shape: 4 fields, 0 methods. It keeps `session.reading()` a `&self` call, as rm-be46 asked, and lets a unit test read several owners at once from s04.

**s04 `Handled`** (trait, `requests/handled.rs`)

- Responsibility: The handler of one request for one context: `fn handle(self, context: &mut C) -> Self::Answer<'_>`. Implemented for the concrete context only, so the trait solver never meets a bound that leads back to itself.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `AnsweringMacroSearch`, `Body`, `BodyItemSelection`, `BorrowForm`, `BoundSelection`, `Call`, `CallArguments`, `CollectionLowering`, `CompileTimeCheck`, `CompileTimeHandlers`, `DeclarationViewHandlers`, `DerefForm`, and 97 more.
- SOLID: S, the handler of one request for one context: `fn handle(self, context: &mut C) -> Self::Answer<'_>`. Implemented for the concrete context only, so the trait solver never meets a bound that leads back to itself; O, a new implementor adds no edit here; 0 types implement or name it; L, the substitution point of every form: `Expansion` implements it through the handlers in production, a fixture context in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). One method.

**s04 `LonePreludeModule`** (root view, `prelude/lone_prelude_module.rs`)

- Responsibility: Expands one prelude module alone at build time and reads its notes and macros from the groups it keeps.
- State: `expansion: Expansion<'s>`, the module, the sources. Injected: `LonePreludeModule::expanded(path)`.
- Asks: `ModuleLoading`. Uses: `DiagnosticHandOver`, `Expansion`, `ExpansionGroups`. Used by: `PreludeBuild`, `ProjectFileModule`.
- SOLID: S, expands one prelude module alone at build time and reads its notes and macros from the groups it keeps; O, a new entry is a method here (3 of 7 non-private); the work it does is a request or a view; L, no trait; `PreludeBuild`, `ProjectFileModule` call it by its concrete type; I, it asks `ModuleLoading` of the concrete context; D, it depends on `Expansion` and on `DiagnosticHandOver`.
- Shape: 3 fields, 4 inherent methods, 0 trait methods (3 non-private counting trait methods). Today it reads `expander.problems` and takes `expander.tables` (lines 55 and 63); it keeps the `Expansion` instead.

**s04 `ModuleLoading`** (request, `requests/modules/module_loading.rs`)

- Responsibility: Asks the context for module loading; answers `Result<ModuleId, Diagnostic>`; handled by `ModuleHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `ExpansionCallbacksFacet`, `Import`, `InputClassification`, `LonePreludeModule`, `PreludeCapture`, `SessionEntries`, `SessionLowering`, `SurveyedInputs`.
- SOLID: S, asks the context for module loading; answers `Result<ModuleId, Diagnostic>`; handled by `ModuleHandlers`; O, a new asker adds no edit here; its answer `Result<ModuleId, Diagnostic>` changes only with what its handler returns; L, `ModuleHandlers` answers it by building `ModuleLoad` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**s04 `PreludeBuild`** (root, `prelude/prelude_build.rs`)

- Responsibility: Builds the saved prelude when `knave` is built: the `PreludeState` that `PreludeCapture` captures and the bytes `build.rs` writes, with the project vocabulary.
- State: none. Injected: called by `build.rs` and by tests.
- Asks: none. Uses: `PreludeCapture`, `SavedPrelude`, `LonePreludeModule`, `ProjectFileModule`. Used by: the CLI and the tests (public API).
- SOLID: S, builds the saved prelude when `knave` is built: the `PreludeState` that `PreludeCapture` captures and the bytes `build.rs` writes, with the project vocabulary; O, a new entry is a method here (2 of 7 non-private); the work it does is a request or a view; L, no trait; the CLI and the tests call it by its concrete type; I, it asks nothing of the context; D, it depends on `Expansion` and on `PreludeCapture`, `SavedPrelude`, `LonePreludeModule`, `ProjectFileModule`.
- Shape: 0 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods). `build.rs` calls `PreludeBuild::saved()` in place of `SavedPrelude::build()`.
- Takes: `build` of `PreludeState` and `build` and `vocabulary_with_defaults` of `SavedPrelude` (not `Expander` methods).

**s04 `PreludeCapture`** (root view, `prelude/prelude_capture.rs`)

- Responsibility: At build time, loads the prelude modules into a fresh `Expansion` and captures the groups as a `PreludeState`.
- State: `expansion: Expansion<'s>`, consumed. Injected: `PreludeBuild::state`, over `Expansion::new`.
- Asks: `SourceModuleLoading`, `ModuleLoading`. Uses: `DiagnosticHandOver`, `Expansion`, `ExpansionGroups`, `PreludeState`, `PreludeTables`, `SavedTables`. Used by: `PreludeBuild`.
- SOLID: S, at build time, loads the prelude modules into a fresh `Expansion` and captures the groups as a `PreludeState`; O, a new entry is a method here (2 of 7 non-private); the work it does is a request or a view; L, no trait; `PreludeBuild` call it by its concrete type; I, it asks `SourceModuleLoading`, `ModuleLoading` of the concrete context; D, it depends on `Expansion` and on `DiagnosticHandOver`, `PreludeState`, `PreludeTables`, `SavedTables`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `capture_prelude` (1).

**s04 `PreludeInstall`** (handlers, `expansion/runs/prelude_install.rs`)

- Responsibility: Installs a loaded saved prelude into the groups on the first load of the prelude path: the sources, the module records, the saved definitions, macros and globals, the notes, the bindings, the names and the origins.
- State: the loaded `PreludeState`. Injected: `PreludeInstall::new(prelude)`.
- Asks: none. Uses: `PreludeState`, `SavedTables`. Used by: `ModuleHandlers`.
- SOLID: S, installs a loaded saved prelude into the groups on the first load of the prelude path: the sources, the module records, the saved definitions, macros and globals, the notes, the bindings, the names and the origins; O, a new saved part is one more line of `install`, beside the field it fills; L, no trait; `ModuleHandlers` calls it once, on the first load of the prelude path; I, it asks nothing of the context; D, it depends on `Expansion` and on `PreludeState`, `SavedTables`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (1 non-private counting trait methods).
- Takes: `install` of `PreludeState` (not an `Expander` method).

**s04 `PreludeSnapshot`** (owner, `state/modules/prelude_snapshot.rs`)

- Responsibility: Holds the loaded saved prelude until the prelude path is first loaded, then hands it to `PreludeInstall` once.
- State: saved: Option<PreludeState>. Injected: `Expander::with_prelude`.
- Bounds: none. Uses: `PreludeState`. Used by: `ModuleGraph`.
- SOLID: S, holds the loaded saved prelude until the prelude path is first loaded, then hands it to `PreludeInstall` once; O, a new question about its state is a method here (3 of 7 non-private today); past 7 it splits; L, `ModuleGraph` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on `PreludeState`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (3 non-private counting trait methods). Replaces the `saved_prelude` field of `Expander`.

**s04 `PreludeState`** (existing, `state/modules/saved_prelude/prelude_state.rs`)

- Responsibility: The saved prelude as data: saves and loads it, and answers a prelude module's note. Building and installing it move out: `PreludeBuild` and `PreludeCapture` build it, `PreludeInstall` installs it.
- State: unchanged. Injected: unchanged.
- Bounds: none. Uses: `CompileTimeValues`, `MacroRecords`, `PreludeTables`, `ProgramBindings`, `SavedModules`, `SavedTables`, `TypeDeclarations`, `UnreadablePrelude`. Used by: `PreludeCapture`, `PreludeInstall`, `PreludeSnapshot`, `SavedPrelude`.
- SOLID: S, the saved prelude as data: saves and loads it, and answers a prelude module's note. Building and installing it move out: `PreludeBuild` and `PreludeCapture` build it, `PreludeInstall` installs it; O, unchanged by this plan beyond its move to `state/modules/saved_prelude/prelude_state.rs`; it changes only when what it holds changes; L, no trait; `PreludeCapture`, `PreludeInstall`, `PreludeSnapshot` use it by its concrete type; I, it names no request; D, it depends on `PreludeTables`, `SavedTables`, `UnreadablePrelude`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). `build` moves to `PreludeBuild::state`, `install` to `PreludeInstall`; `installed_tables` and `tables` give way to the saved parts that `PreludeInstall` reads. Callers of `PreludeState::build()` (19 test sites) call `PreludeBuild::state()`.

**s04 `ProjectFileModule`** (existing, `prelude/project_file_module.rs`)

- Responsibility: Expands the project file's module at build time to read the project vocabulary.
- State: unchanged. Injected: unchanged.
- Bounds: none. Uses: `LonePreludeModule`. Used by: `PreludeBuild`.
- SOLID: S, expands the project file's module at build time to read the project vocabulary; O, unchanged by this plan beyond its move to `prelude/project_file_module.rs`; it changes only when what it holds changes; L, no trait; `PreludeBuild` use it by its concrete type; I, it names no request; D, it depends on `LonePreludeModule`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**s04 `Request`** (trait, `requests/request.rs`)

- Responsibility: Declares what a request answers: `type Answer<'a>`. A request value depends on nothing but its answer type.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `BinderLowering`, `BodyItemLowering`, `BodyLowering`, `BoundLowering`, `CompileTimeChecking`, `Current`, `DefinitionDeclaring`, `DocumentedTermChecking`, `EvaluatedGlobal`, `ExpansionLowering`, `ExpansionPlacing`, `ExpressionLowering`, and 31 more.
- SOLID: S, declares what a request answers: `type Answer<'a>`. A request value depends on nothing but its answer type; O, a new implementor adds no edit here; 0 types implement or name it; L, every request type implements it; the answer type is the contract a fixture context must meet; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). One associated type, no method.

**s04 `SavedPrelude`** (existing, `prelude/saved_prelude.rs`)

- Responsibility: Reads the saved prelude's bytes: the `PreludeState` and the project vocabulary.
- State: none. Injected: unchanged.
- Bounds: none. Uses: `PreludeState`. Used by: `PreludeBuild`.
- SOLID: S, reads the saved prelude's bytes: the `PreludeState` and the project vocabulary; O, unchanged by this plan beyond its move to `prelude/saved_prelude.rs`; it changes only when what it holds changes; L, no trait; `PreludeBuild` use it by its concrete type; I, it names no request; D, it depends on `PreludeState`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). Keeps `state`, `project_vocabulary`, `write`, `split` and `vocabulary`; `build` moves to `PreludeBuild`.

**s04 `ScopeChange`** (trait, `requests/scope_change.rs`)

- Responsibility: What a scope does on entry and on exit: `enter(self, &mut C) -> Saved`, `leave(&mut C, Saved)`.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `Body`, `Call`, `GlobalLowering`, `MacroApplicationRun`, `MacroClosureLookup`, `MacroCompilation`, `MacroStep`, `ModuleBody`, `ModuleBodyExpansion`, `ScopeHandlers`, `SymbolReference`.
- SOLID: S, what a scope does on entry and on exit: `enter(self, &mut C) -> Saved`, `leave(&mut C, Saved)`; O, a new implementor adds no edit here; 0 types implement or name it; L, `ScopeHandlers` implements it for `Expansion`; a fixture context implements it for the scope values a form names; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). Two methods, one associated type.

**s04 `ScopeHandlers`** (handlers, `expansion/scopes.rs`)

- Responsibility: Runs a body within each scope change: one `ScopeChange<Expansion>` impl for `ExpansionContext`, `SourceFormScope` and `TypeNoteScope`, each entering, running the body and leaving.
- State: none. Injected: its scope values.
- Asks: none. Uses: `ExpansionContext`, `SourceFormScope`, `TypeNoteScope`. Used by: `SessionEntries`, `SessionLowering`, no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests.
- SOLID: S, runs a body within each scope change: one `ScopeChange<Expansion>` impl for `ExpansionContext`, `SourceFormScope` and `TypeNoteScope`, each entering, running the body and leaving; O, a new scope value is one more impl here; the existing impls do not change; L, it implements `ScopeChange<Expansion>` for each scope value; a fixture context implements the same trait in tests; I, it asks nothing of the context; D, it depends on `Expansion` and on `ExpansionContext`, `SourceFormScope`, `TypeNoteScope`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**s04 `Source`** (request, `requests/source.rs`)

- Responsibility: Asks for one owner of the context whole: `Source<T>` answers `&mut T`, one owner per request (rm-2fc2).
- State: `PhantomData<fn() -> T>`. Injected: `Source::new()`.
- Bounds: none. Uses: none. Used by: `AnsweringMacroSearch`, `Body`, `BoundSelection`, `Call`, `CompileTimeCheck`, `DocstringNotesLookup`, `DocumentedTermCheck`, `EnumDefinition`, `ExportDefinition`, `ExpressionSelection`, `FailedBodyDefinitions`, `FailedDefiners`, and 35 more.
- SOLID: S, asks for one owner of the context whole: `Source<T>` answers `&mut T`, one owner per request (rm-2fc2); O, a new asker adds no edit here; its answer `&'a mut T` changes only with what its handler returns; L, `SourceHandlers` answers it in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 1 trait method (2 non-private counting trait methods). A generic request; its handlers are in `expansion/sources.rs`.

**s04 `SourceHandlers`** (handlers, `expansion/sources.rs`)

- Responsibility: Lends each owner to its `Source<T>` and the context to `Current`: one `Handled<Expansion>` impl per owner, each one line that names one field of one group.
- State: none. Injected: built by its user.
- Asks: none. Uses: `Expansion`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (11 bounds).
- SOLID: S, lends each owner to its `Source<T>` and the context to `Current`: one `Handled<Expansion>` impl per owner, each one line that names one field of one group; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `Source<T>`, `Current`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on nothing else.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). One `Handled<Expansion>` impl for each of the 20 `Source<T>` owners of section 4.3, and one for `Current`.

**s04 `SourceModuleLoading`** (request, `requests/modules/source_module_loading.rs`)

- Responsibility: Asks the context for source module loading; answers `ModuleId`; handled by `ModuleHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `Expander`, `InputClassification`, `ModuleLoad`, `PreludeCapture`, `SessionEntries`, `SessionLowering`, `SurveyedInputs`.
- SOLID: S, asks the context for source module loading; answers `ModuleId`; handled by `ModuleHandlers`; O, a new asker adds no edit here; its answer `ModuleId` changes only with what its handler returns; L, `ModuleHandlers` answers it by building `SourceModuleLoad` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**v01 `Bindings`** (existing, `views/names/bindings.rs`)

- Responsibility: The existing read view over the binding table, the arena and the phase: resolves, looks up and lists visible names. `NameResolver`, `TermLookup` and the views over bindings compose it; it does not change.
- State: unchanged. Injected: `Bindings::new(table, arena, phase)`, by the handlers that build a view over bindings.
- Bounds: none. Uses: none. Used by: `DefiningCall`, `DefinitionScopes`, `DuplicateNote`, `ImplementorBinders`, `ImportBinder`, `MacroInput`, `NameResolver`, `NameViewHandlers`, `SessionReading`, `TermLookup`, `UnboundName`, `WrittenTypeVariables`.
- SOLID: S, the existing read view over the binding table, the arena and the phase: resolves, looks up and lists visible names. `NameResolver`, `TermLookup` and the views over bindings compose it; it does not change; O, unchanged by this plan beyond its move to `views/names/bindings.rs`; it changes only when what it holds changes; L, no trait; `DefiningCall`, `DefinitionScopes`, `DuplicateNote` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**v01 `NameResolution`** (request, `views/names/name_resolution.rs`)

- Responsibility: Asks the context for name resolution; answers `NameResolver<'a>`; handled by `NameViewHandlers`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `NameResolver`. Used by: `AnsweringMacroSearch`, `BoundSelection`, `CompileTimeCheck`, `DeriveDefinition`, `DocstringNotesLookup`, `DocumentedTermCheck`, `EnumConstructorName`, `ExpansionCallbacksFacet`, `ExportDefinition`, `FailedDefiners`, `FieldBoundForm`, `GlobalValuesFacet`, and 24 more.
- SOLID: S, asks the context for name resolution; answers `NameResolver<'a>`; handled by `NameViewHandlers`; O, a new asker adds no edit here; its answer `NameResolver<'a>` changes only with what its handler returns; L, `NameViewHandlers` answers it by building `NameResolver` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `NameResolver`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**v01 `NameResolver`** (view, `views/names/name_resolver.rs`)

- Responsibility: Resolves a written name in a namespace at the current phase and answers what a binding is.
- State: bindings: Bindings<'a>, unbound: UnboundName<'a>. Injected: `NameViewHandlers`, for `NameResolution`.
- Bounds: none. Uses: `Bindings`, `NameProblems`, `UnboundName`. Used by: `FailedMacroUse`, `FormHead`, `MacroHead`, `NameResolution`, `NameViewHandlers`, `PatternHead`.
- SOLID: S, resolves a written name in a namespace at the current phase and answers what a binding is; O, a question over its 2 fields is a method here (7 of 7 non-private); one over other fields is a new view; L, built by `NameViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`, `NameProblems`, `UnboundName`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (7 non-private counting trait methods). Methods: `resolve_use`, `try_resolve_use`, `kind_of`, `name_of`, `definition_module`, `visible_bindings`, `lookup`. `kind` and `definition_module` lose their 30 `matches!` call sites to `BindingKind` predicates as they move.
- Takes: `bindings` (28), `resolve_use` (18), `try_resolve_use` (4), `kind` (39), `definition_module` (4).

**v01 `NameViewHandlers`** (handlers, `expansion/views/names.rs`)

- Responsibility: Handles the name requests: builds `NameResolver` for `NameResolution` as one struct literal, and builds `NameDefiner` or `ImportBinder` inside the handler of `NameDefinition` or `ImportBinding` and runs the operation.
- State: none. Injected: its requests.
- Asks: none. Uses: `NameResolver`, `NameDefiner`, `ImportBinder`, `Bindings`, `UnboundName`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (54 bounds).
- SOLID: S, handles the name requests: builds `NameResolver` for `NameResolution` as one struct literal, and builds `NameDefiner` or `ImportBinder` inside the handler of `NameDefinition` or `ImportBinding` and runs the operation; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `NameResolution`, `NameDefinition`, `ImportBinding`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `NameResolver`, `NameDefiner`, `ImportBinder`, `Bindings`, `UnboundName`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**v01 `OriginQueries`** (view, `views/macros/origin_queries.rs`)

- Responsibility: Answers questions about where a span came from: the macro that wrote it, the definer that shaped it, the name it introduced.
- State: origins: &MacroOrigins. Injected: `MacroViewHandlers`, for `OriginLookup`.
- Bounds: none. Uses: `MacroLimitProblems`. Used by: `DefiningCall`, `MacroViewHandlers`, `OriginLookup`.
- SOLID: S, answers questions about where a span came from: the macro that wrote it, the definer that shaped it, the name it introduced; O, a question over its 1 field is a method here (6 of 7 non-private); one over other fields is a new view; L, built by `MacroViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `MacroLimitProblems`; never on `Expansion` or `Expander`.
- Shape: 1 field, 6 inherent methods, 0 trait methods (6 non-private counting trait methods).
- Takes: `nests_too_deep` (2), `macro_origin_at` (2), `definition_shape` (8), `introduced_name` (1), `misplaced_definition` (3).

**v01 `UnboundName`** (view, `views/names/unbound_name.rs`)

- Responsibility: Builds the unbound-name diagnostic with suggestions and the macro that introduced the name.
- State: bindings: Bindings<'a>, registry: &ModuleRegistry, origins: &MacroOrigins, module: Option<ModuleId>. Injected: `NameResolver` and `TermLookup`, from the fields their handler passes.
- Bounds: none. Uses: `Bindings`, `MacroLimitProblems`, `NameProblems`. Used by: `NameResolver`, `NameViewHandlers`, `TermLookup`.
- SOLID: S, builds the unbound-name diagnostic with suggestions and the macro that introduced the name; O, a question over its 4 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `NameResolver` and `TermLookup`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`, `MacroLimitProblems`, `NameProblems`; never on `Expansion` or `Expander`.
- Shape: 4 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `unbound` (2), `is_public` (1).

**v02 `DuplicateDefinitions`** (existing, `state/failed/duplicate_definitions.rs`)

- Responsibility: Remembers which names a module defined twice, for the documented-terms check.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `FailedDefinitions`.
- SOLID: S, remembers which names a module defined twice, for the documented-terms check; O, unchanged by this plan beyond its move to `state/failed/duplicate_definitions.rs`; it changes only when what it holds changes; L, no trait; `FailedDefinitions` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**v02 `FailedMacroUse`** (value, `views/heads/failed_macro_use.rs`)

- Responsibility: Recognizes a use of a macro whose definition failed.
- State: the head binding. Injected: `of(form, bindings, globals)`; takes the `NameResolver` its user asked for.
- Bounds: none. Uses: `NameResolver`. Used by: `Call`, `FormHead`, `WrittenFormRegistration`.
- SOLID: S, recognizes a use of a macro whose definition failed; O, a new case of what it describes is a variant or a field; `Call`, `FormHead` read it by name, so they change only for that case; L, plain data that `Call`, `FormHead`, `WrittenFormRegistration` hold by its concrete type; I, it names no request; D, it depends on `NameResolver`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `failed_macro_use` (2).

**v02 `HiddenKernelType`** (existing, `views/names/hidden_kernel_type.rs`)

- Responsibility: Words the warning when a definition or an import hides a kernel type.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `HiddenTypeWarning`.
- SOLID: S, words the warning when a definition or an import hides a kernel type; O, unchanged by this plan beyond its move to `views/names/hidden_kernel_type.rs`; it changes only when what it holds changes; L, no trait; `HiddenTypeWarning` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**v03 `AnsweringMacros`** (owner, `state/macros/answering_macros.rs`)

- Responsibility: Records which macro produced each global so the macro answers for it.
- State: rows: Vec<(BindingId, Form)>. Injected: default.
- Bounds: none. Uses: none. Used by: `AnsweringMacroSearch`, `MacroRecords`, `ModuleBodyExpansion`, `NameDefiner`.
- SOLID: S, records which macro produced each global so the macro answers for it; O, a new question about its state is a method here (3 of 7 non-private today); past 7 it splits; L, `MacroRecords` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (3 non-private counting trait methods). Holds the answering macros' rows: `note(binding, binder)`, `take_module(module, resolver)` and `keep(rows)`. `NameDefiner` notes a row; `ModuleBodyExpansion` takes a module's rows and asks `MacroAnswer` for each.
- Takes: nothing of `Expander`'s; it takes the `global_macros` field.

**v04 `TypePlaceholders`** (value, `rust/type_placeholders.rs`)

- Responsibility: Checks a template's type placeholders against the written parameters.
- State: template and parameters. Injected: `new(template, parameters)`.
- Bounds: none. Uses: `RustTemplateProblems`. Used by: `EnumRustClause`, `RustLeafClauses`, `RustTypeLowering`.
- SOLID: S, checks a template's type placeholders against the written parameters; O, a new case of what it describes is a variant or a field; `EnumRustClause`, `RustLeafClauses` read it by name, so they change only for that case; L, plain data that `EnumRustClause`, `RustLeafClauses`, `RustTypeLowering` hold by its concrete type; I, it names no request; D, it depends on `RustTemplateProblems`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods). `check_type_placeholders` (5 arguments) keeps the template and parameters in fields.
- Takes: `check_type_placeholders` (2).

**v05 `EnumRustTemplate`** (value, `rust/enum_rust_template.rs`)

- Responsibility: An enum's `rust` clause and the template it gives each variant.
- State: the clause parts. Injected: `read(items)`.
- Bounds: none. Uses: `TypeTemplate`. Used by: `EnumDefinition`, `EnumRustClause`.
- SOLID: S, an enum's `rust` clause and the template it gives each variant; O, a new case of what it describes is a variant or a field; `EnumDefinition`, `EnumRustClause` read it by name, so they change only for that case; L, plain data that `EnumDefinition`, `EnumRustClause` hold by its concrete type; I, it names no request; D, it depends on `TypeTemplate`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 6 inherent methods, 0 trait methods (3 non-private counting trait methods).
- Takes: `starts_rust_clause` (2), `enum_rust` (1), `bare_clause` (1), `enum_rust_template` (1), `malformed_rust_clause` (4).

**v05 `TypeTemplate`** (value, `rust/type_template.rs`)

- Responsibility: A `rust-type` template read from its clause.
- State: the parts. Injected: `read(form)`.
- Bounds: none. Uses: `RustTemplateProblems`, `TypePlaceholderProblems`. Used by: `EnumRustTemplate`, `RustTypeLowering`.
- SOLID: S, a `rust-type` template read from its clause; O, a new case of what it describes is a variant or a field; `EnumRustTemplate`, `RustTypeLowering` read it by name, so they change only for that case; L, plain data that `EnumRustTemplate`, `RustTypeLowering` hold by its concrete type; I, it names no request; D, it depends on `RustTemplateProblems`, `TypePlaceholderProblems`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `type_template` (3).

**v05 `UnsizedParameters`** (value, `rust/unsized_parameters.rs`)

- Responsibility: Marks the parameters a template leaves unsized.
- State: the words. Injected: `of(template)`.
- Bounds: none. Uses: none. Used by: `RustTypeLowering`.
- SOLID: S, marks the parameters a template leaves unsized; O, a new case of what it describes is a variant or a field; `RustTypeLowering` reads it by name, so they change only for that case; L, plain data that `RustTypeLowering` holds by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `mark_unsized_parameters` (1), `is_unsized_word` (1).

**v06 `MacroHead`** (value, `views/heads/macro_head.rs`)

- Responsibility: Answers the macro a list's head names, if any.
- State: the binding. Injected: `of(form, resolver)`; takes the `NameResolver` its user asked for.
- Bounds: none. Uses: `NameResolver`. Used by: `Call`, `ExpansionCallbacksFacet`, `FormHead`, `HeadExpansionRun`.
- SOLID: S, answers the macro a list's head names, if any; O, a new case of what it describes is a variant or a field; `Call`, `ExpansionCallbacksFacet` read it by name, so they change only for that case; L, plain data that `Call`, `ExpansionCallbacksFacet`, `FormHead` hold by its concrete type; I, it names no request; D, it depends on `NameResolver`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `macro_head` (4).

**v06 `MacroTable`** (owner, `state/macros/macro_table.rs`)

- Responsibility: Owns each macro's state (pending, ready, failed) and decodes a saved closure.
- State: states. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: none. Used by: `AnsweringMacroSearch`, `MacroClosureLookup`, `MacroCompilation`, `MacroRecords`, `ModuleBodyExpansion`, `ValueDefinition`.
- SOLID: S, owns each macro's state (pending, ready, failed) and decodes a saved closure; O, a new question about its state is a method here (7 of 7 non-private today); past 7 it splits; L, `MacroRecords` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 7 inherent methods, 0 trait methods (7 non-private counting trait methods). Moves with `MacroState` out of `macro_call.rs`.
- Takes: `decode_saved_macro` (1).

**v06 `MacroViewHandlers`** (handlers, `expansion/views/macros.rs`)

- Responsibility: Builds the macro step's views from the groups' fields for one call.
- State: none. Injected: its requests.
- Asks: none. Uses: `MacroInput`, `MacroOutput`, `ExpansionPlacement`, `OriginQueries`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (15 bounds).
- SOLID: S, builds the macro step's views from the groups' fields for one call; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `MacroInputReading`, `MacroOutputAdmission`, `ExpansionPlacing`, `OriginLookup`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `MacroInput`, `MacroOutput`, `ExpansionPlacement`, `OriginQueries`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**v06 `OriginLookup`** (request, `views/macros/origin_lookup.rs`)

- Responsibility: Asks the context for origin lookup; answers `OriginQueries<'a>`; handled by `MacroViewHandlers`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `OriginQueries`. Used by: `CompileTimeCheck`, `EnumDefinition`, `ExpressionSelection`, `MisplacedDef`, `MisplacedStruct`, `RustTraitDefinition`, `RustTypeDefinition`, `RustTypeLowering`, `StructDefinition`, `TraitDefinition`, `ValueDefinition`, `WrittenFormRegistration`.
- SOLID: S, asks the context for origin lookup; answers `OriginQueries<'a>`; handled by `MacroViewHandlers`; O, a new asker adds no edit here; its answer `OriginQueries<'a>` changes only with what its handler returns; L, `MacroViewHandlers` answers it by building `OriginQueries` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `OriginQueries`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**v07 `SourceFormScope`** (value, `state/limits/source_form_scope.rs`)

- Responsibility: Runs an expansion step under a source form's budget and settles its recovered errors.
- State: the budget id. Injected: `new(budget)`.
- Bounds: none. Uses: none. Used by: `GlobalLowering`, `MacroClosureLookup`, `MacroCompilation`, `ModuleBody`, `ScopeHandlers`, `SessionLowering`.
- SOLID: S, runs an expansion step under a source form's budget and settles its recovered errors; O, a new case of what it describes is a variant or a field; `GlobalLowering`, `MacroClosureLookup` read it by name, so they change only for that case; L, plain data that `GlobalLowering`, `MacroClosureLookup`, `MacroCompilation` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 5 inherent methods, 1 trait method (5 non-private counting trait methods). The closures take `&mut C`; the request `SourceFormScopes` builds it.
- Takes: `within_top_level_form` (3), `within_source_form` (2), `within_source_run` (1), `spending` (3).

**v08 `SourceFiles`** (owner, `state/modules/source_files.rs`)

- Responsibility: Owns the module sources and the loaded text modules: reads a module's files into the source map it is given and answers where a form was written.
- State: module_sources: ModuleSources, text_modules: LoadedTextModules. Injected: `ModuleGraph::new`.
- Bounds: none. Uses: none. Used by: `HiddenModuleWarnings`, `ModuleBodyExpansion`, `ModuleGraph`, `ModuleLoad`, `SourceModuleLoad`, `SourceQueriesFacet`.
- SOLID: S, owns the module sources and the loaded text modules: reads a module's files into the source map it is given and answers where a form was written; O, a new question about its state is a method here (6 of 7 non-private today); past 7 it splits; L, `ModuleGraph` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (6 non-private counting trait methods). The methods that read or add source text take `&mut SourceMap` from their caller, which asks `Source<SourceMap>`; the map stays the `ModuleGraph`'s borrowed field, because a source request answers only owners without a lifetime.
- Takes: `written_by_user` (1), `read_module` (2), `add_prelude_sources` (1), `holds_prelude_sources` (1).

**m01 `RustTraitEntryKind`** (value, `module_body/kinds/rust_trait/rust_trait_entry_kind.rs`)

- Responsibility: Says which kind of entry a `rust-trait` entry is, from its marker.
- State: variants. Injected: `of(entry)`.
- Bounds: none. Uses: none. Used by: `RustTraitClauses`, `RustTraitDefinition`, `RustTraitEntries`.
- SOLID: S, says which kind of entry a `rust-trait` entry is, from its marker; O, a new case of what it describes is a variant or a field; `RustTraitClauses`, `RustTraitDefinition` read it by name, so they change only for that case; L, plain data that `RustTraitClauses`, `RustTraitDefinition`, `RustTraitEntries` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 2 inherent methods, 0 trait methods (1 non-private counting trait methods).
- Takes: `rust_trait_marker` (5), `is_rust_trait_method` (2), `is_rust_trait_help` (1), `is_rust_trait_requires` (1), `is_rust_trait_associated` (2), `is_rust_trait_structural` (1).

**m02 `AssociatedTypeEntry`** (value, `module_body/parts/associated_type_entry.rs`)

- Responsibility: Recognizes a `(type ...)` entry in a trait or an impl.
- State: none. Injected: `matches(entry)`.
- Bounds: none. Uses: none. Used by: `ImplAssociatedTypes`, `TraitDefinition`, `TraitHeader`.
- SOLID: S, recognizes a `(type ...)` entry in a trait or an impl; O, a new case of what it describes is a variant or a field; `ImplAssociatedTypes`, `TraitDefinition` read it by name, so they change only for that case; L, plain data that `ImplAssociatedTypes`, `TraitDefinition`, `TraitHeader` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).
- Takes: `is_associated_entry` (4).

**m02 `DefinitionHead`** (value, `requests/lowering/definition_head.rs`)

- Responsibility: What a definition's head lowers to: its name, namespace and type parameters, as the answer of `HeadLowering`.
- State: the name, the namespace and the lowered type parameters of a definition's head. Injected: built by `HeadForm`, the answer of `HeadLowering`.
- Bounds: none. Uses: none. Used by: `EnumDefinition`, `HeadForm`, `HeadLowering`, `RustTraitImplementor`, `RustTypeLowering`, `StructDefinition`, `TraitDefinition`, `TypeName`.
- SOLID: S, what a definition's head lowers to: its name, namespace and type parameters, as the answer of `HeadLowering`; O, a new case of what it describes is a variant or a field; `EnumDefinition`, `HeadForm` read it by name, so they change only for that case; L, plain data that `EnumDefinition`, `HeadForm`, `HeadLowering` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 3 inherent methods, 0 trait methods (3 non-private counting trait methods).

**m02 `EnumConstructorName`** (form, `module_body/parts/enum_constructor_name.rs`)

- Responsibility: States once how a variant's constructor is named.
- State: enum_name: &Form. Injected: `new(enum_name)`.
- Bounds: `NameDefinition`, `NameResolution`. Uses: `NameProblems`. Used by: `EnumDefinition`.
- SOLID: S, states once how a variant's constructor is named; O, a new need is one more bound beside `NameDefinition`, `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameDefinition`, `NameResolution`; I, it names 2 requests (`NameDefinition`, `NameResolution`); D, it depends on `NameProblems`, `NameDefinition`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (3 non-private counting trait methods).
- Takes: `define_variant` (1), `variant_binding` (1).

**m02 `NameDefinition`** (request, `requests/operations/name_definition.rs`)

- Responsibility: Asks the context to define a written name at a site (local, global, unrecorded global): the handler builds `NameDefiner` over the binding table, arena, scopes, records and failure records and calls `define`.
- State: what to define, bind or check. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `EnumConstructorName`, `EnumDefinition`, `FailedBodyDefinitions`, `FailedDefiners`, `MisplacedStruct`, `NamePattern`, `RustTraitDefinition`, `RustTypeDefinition`, `SessionLowering`, `StructDefinition`, `TraitDefinition`, `TraitHeader`, and 4 more.
- SOLID: S, asks the context to define a written name at a site (local, global, unrecorded global): the handler builds `NameDefiner` over the binding table, arena, scopes, records and failure records and calls `define`; O, a new asker adds no edit here; its answer `Result<BindingId, Diagnostic>` changes only with what its handler returns; L, `NameViewHandlers` answers it by building `NameDefiner` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**v09 `BoundLowering`** (request, `requests/lowering/bound_lowering.rs`)

- Responsibility: Asks the context for bound lowering; answers `Result<TypeBound, Diagnostic>`; handled by `LoweringHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `RustTraitClauses`, `RustTraitEntries`, `TraitHeader`, `WrittenTypeBinder`.
- SOLID: S, asks the context for bound lowering; answers `Result<TypeBound, Diagnostic>`; handled by `LoweringHandlers`; O, a new asker adds no edit here; its answer `Result<TypeBound, Diagnostic>` changes only with what its handler returns; L, `LoweringHandlers` answers it by building `BoundSelection` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**v09 `HeadForm`** (form, `types/head_form.rs`)

- Responsibility: Lowers a definition's head into a `DefinitionHead`: the name, the namespace and the type parameters.
- State: the head form. Injected: `of(shape, head)`.
- Bounds: `NameResolution`, `TypeParameterLowering`. Uses: `DefinitionHead`. Used by: `LoweringHandlers`, `MisplacedStruct`.
- SOLID: S, lowers a definition's head into a `DefinitionHead`: the name, the namespace and the type parameters; O, a new need is one more bound beside `NameResolution`, `TypeParameterLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `TypeParameterLowering`; I, it names 2 requests (`NameResolution`, `TypeParameterLowering`); D, it depends on `DefinitionHead`, `NameResolution`, `TypeParameterLowering`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 6 inherent methods, 0 trait methods (5 non-private counting trait methods).
- Takes: `misplaced_where` (3), `head_name` (7), `lower_head` (3), `head_parts` (2), `is_where` (2).

**v09 `TypeParameterLowering`** (request, `requests/lowering/type_parameter_lowering.rs`)

- Responsibility: Asks the context for type parameter lowering; answers `Result<Vec<core::TypeBinder>, Diagnostic>`; handled by `LoweringHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `HeadForm`, `RustTraitImplementor`, `WhereType`.
- SOLID: S, asks the context for type parameter lowering; answers `Result<Vec<core::TypeBinder>, Diagnostic>`; handled by `LoweringHandlers`; O, a new asker adds no edit here; its answer `Result<Vec<core::TypeBinder>, Diagnostic>` changes only with what its handler returns; L, `LoweringHandlers` answers it by building `TypeParameters` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**v09 `WrittenTypeBinder`** (form, `types/written_type_binder.rs`)

- Responsibility: Defines a type variable and lowers its bounds.
- State: the binder. Injected: `new(binder)`.
- Bounds: `BoundLowering`, `NameDefinition`, `NameResolution`. Uses: none. Used by: `ImplDefinition`, `RustTraitDefinition`, `TraitDefinition`, `TypeParameters`, `TypeSelection`.
- SOLID: S, defines a type variable and lowers its bounds; O, a new need is one more bound beside `BoundLowering`, `NameDefinition`, `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BoundLowering`, `NameDefinition`, `NameResolution`; I, it names 3 requests (`BoundLowering`, `NameDefinition`, `NameResolution`); D, it depends on `BoundLowering`, `NameDefinition`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `define_binder_variable` (4), `lower_type_binder` (1).

**v10 `HeadLowering`** (request, `requests/lowering/head_lowering.rs`)

- Responsibility: Asks the context for head lowering; answers `Result<DefinitionHead, Diagnostic>`; handled by `LoweringHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: `DefinitionHead`. Used by: `EnumDefinition`, `MisplacedStruct`, `RustTypeLowering`, `StructDefinition`, `TraitDefinition`.
- SOLID: S, asks the context for head lowering; answers `Result<DefinitionHead, Diagnostic>`; handled by `LoweringHandlers`; O, a new asker adds no edit here; its answer `Result<DefinitionHead, Diagnostic>` changes only with what its handler returns; L, `LoweringHandlers` answers it by building `DefinitionHead` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `DefinitionHead`; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**v10 `RustTypeLowering`** (form, `rust/rust_type_lowering.rs`)

- Responsibility: Lowers a `rust-type` definition: its head, its template, its clauses.
- State: binding and form. Injected: `new(binding, form)`.
- Bounds: `HeadLowering`, `OriginLookup`, `TypeLowering`. Uses: `DefinitionHead`, `TypePlaceholderProblems`, `TypePlaceholders`, `TypeTemplate`, `UnsizedParameters`, `WrittenTypeProblems`. Used by: `RustTypeDefinition`.
- SOLID: S, lowers a `rust-type` definition: its head, its template, its clauses; O, a new need is one more bound beside `HeadLowering`, `OriginLookup`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `HeadLowering`, `OriginLookup`, `TypeLowering`; I, it names 3 requests (`HeadLowering`, `OriginLookup`, `TypeLowering`); D, it depends on `DefinitionHead`, `TypePlaceholderProblems`, `TypePlaceholders`, `TypeTemplate`, `UnsizedParameters`, `WrittenTypeProblems`, `HeadLowering`, `OriginLookup`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 5 inherent methods, 0 trait methods (2 non-private counting trait methods). `lower_rust_type_clauses` (4 arguments) keeps the parameters in a field.
- Takes: `lower_rust_type` (1), `reject_misplaced_where` (1), `lower_rust_type_clauses` (1), `lower_rust_type_clause` (1).

**v10 `TypeLowering`** (request, `requests/lowering/type_lowering.rs`)

- Responsibility: Asks the context for type lowering; answers `Result<TypeExpr, Diagnostic>`; handled by `TypeSelection`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `BoundSelection`, `EnumVariant`, `FieldBoundForm`, `FieldDeclaration`, `FunctionType`, `ImplAssociatedTypes`, `ImplDefinition`, `KernelApplication`, `ReferenceType`, `RustLeafClauses`, `RustLeafForm`, `RustTraitEntries`, and 9 more.
- SOLID: S, asks the context for type lowering; answers `Result<TypeExpr, Diagnostic>`; handled by `TypeSelection`; O, a new asker adds no edit here; its answer `Result<TypeExpr, Diagnostic>` changes only with what its handler returns; L, `TypeSelection` answers it by building `TypeSelection` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m03 `TypeName`** (form, `module_body/parts/type_name.rs`)

- Responsibility: The name and namespace a type definition's head defines.
- State: binder, declaration. Injected: `of(shape, kind)`.
- Bounds: `NameDefinition`. Uses: `DefinitionHead`. Used by: `RustTraitDefinition`, `RustTypeDefinition`, `StructDefinition`.
- SOLID: S, the name and namespace a type definition's head defines; O, a new need is one more bound beside `NameDefinition`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameDefinition`; I, it names 1 request (`NameDefinition`); D, it depends on `DefinitionHead`, `NameDefinition`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (3 non-private counting trait methods). Kinds pass it to `NameDefiner::define_global`; `register_type_name` called `define_global` itself.
- Takes: `register_type_name` (3).

**m03 `EnumRustClause`** (value, `module_body/parts/enum_rust_clause.rs`)

- Responsibility: Reads and checks an enum's `rust` clause and its template.
- State: shape, items. Injected: `new(shape, items)`.
- Bounds: none. Uses: `EnumRustTemplate`, `RustTemplateProblems`, `TypePlaceholders`. Used by: `EnumDefinition`.
- SOLID: S, reads and checks an enum's `rust` clause and its template; O, a new case of what it describes is a variant or a field; `EnumDefinition` reads it by name, so they change only for that case; L, plain data that `EnumDefinition` holds by its concrete type; I, it names no request; D, it depends on `EnumRustTemplate`, `RustTemplateProblems`, `TypePlaceholders`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 5 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_enum_rust` (1), `check_enum_rust_template` (1), `enum_rust_template_example` (1), `enum_parameter_names` (1).

**m04 `DeclaredTraits`** (owner, `state/declarations/declared_traits.rs`)

- Responsibility: Owns each trait's declaration (Rust name, self variable, associated types, methods, defaults) and answers impls and exports about it.
- State: methods: FxHashMap<BindingId, TraitMethods>. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: `TraitMethods`. Used by: `ExportDefinition`, `ImplDefinition`, `RustTraitDefinition`, `TraitDefinition`, `TypeDeclarations`.
- SOLID: S, owns each trait's declaration (Rust name, self variable, associated types, methods, defaults) and answers impls and exports about it; O, a new question about its state is a method here (5 of 7 non-private today); past 7 it splits; L, `TypeDeclarations` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on `TraitMethods`; never on `Expansion` or `Expander`.
- Shape: 1 field, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Holds the map privately for the whole run, so it is an owner, not a per-call facade. Methods: `record`, `declared`, `method_bindings`, `missing_in(binding, implemented)`, `members_of` (the `MemberTables` read).

**m04 `TraitMethods`** (existing, `state/declarations/trait_methods.rs`)

- Responsibility: The methods a trait declares, with their schemes and defaults.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `DeclaredTraits`.
- SOLID: S, the methods a trait declares, with their schemes and defaults; O, unchanged by this plan beyond its move to `state/declarations/trait_methods.rs`; it changes only when what it holds changes; L, no trait; `DeclaredTraits` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m05 `DeclaredEnums`** (owner, `state/declarations/declared_enums.rs`)

- Responsibility: Owns each enum's constructors and each constructor's field labels and answers label questions.
- State: constructors: FxHashMap<BindingId, Vec<BindingId>>, fields: FxHashMap<BindingId, Vec<Rc<str>>>. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: none. Used by: `EnumDefinition`, `ExportDefinition`, `FormHead`, `TypeDeclarations`, `VariantCall`.
- SOLID: S, owns each enum's constructors and each constructor's field labels and answers label questions; O, a new question about its state is a method here (5 of 7 non-private today); past 7 it splits; L, `TypeDeclarations` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (5 non-private counting trait methods). `reads_labels(binding, items, bindings: &Bindings)` takes the read view as an argument.
- Takes: `reads_labels` (2), `mislabels_payload` (1), `field_of` (3).

**v11 `FormHead`** (value, `views/heads/form_head.rs`)

- Responsibility: What a list's head names: a kernel form, a macro, a variant, a struct, a field keyword, a failed macro or a plain call.
- State: the classified head. Injected: `of(shape, resolver)`; takes the `NameResolver` its user asked for.
- Bounds: none. Uses: `DeclaredEnums`, `FailedMacroUse`, `MacroHead`, `NameResolver`. Used by: `BodyItemSelection`, `Call`, `EnumVariant`, `ExpressionSelection`, `MacroOutput`, `MisplacedDef`, `ValueDefinition`.
- SOLID: S, what a list's head names: a kernel form, a macro, a variant, a struct, a field keyword, a failed macro or a plain call; O, a new case of what it describes is a variant or a field; `BodyItemSelection`, `Call` read it by name, so they change only for that case; L, plain data that `BodyItemSelection`, `Call`, `EnumVariant` hold by its concrete type; I, it names no request; D, it depends on `DeclaredEnums`, `FailedMacroUse`, `MacroHead`, `NameResolver`; never on `Expansion` or `Expander`.
- Shape: 1 field, 7 inherent methods, 0 trait methods (7 non-private counting trait methods).
- Takes: `is_kernel_form` (4), `kernel_head` (4), `written_binding` (1), `names_struct` (1), `variant_head` (1), `holds_definition` (1).

**v11 `Placeholder`** (value, `state/reports/placeholder.rs`)

- Responsibility: The expression that stands where a recovered error was.
- State: none. Injected: `at(span)`.
- Bounds: none. Uses: none. Used by: `ExpressionSelection`, `MisplacedDef`, `MisplacedStruct`, `RecoveredErrors`.
- SOLID: S, the expression that stands where a recovered error was; O, a new case of what it describes is a variant or a field; `ExpressionSelection`, `MisplacedDef` read it by name, so they change only for that case; L, plain data that `ExpressionSelection`, `MisplacedDef`, `MisplacedStruct` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).
- Takes: `placeholder` (4).

**v12 `BinderLowering`** (request, `requests/lowering/binder_lowering.rs`)

- Responsibility: Asks the context for binder lowering; answers `Result<core::Binder, Diagnostic>`; handled by `LoweringHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `FailedBodyDefinitions`, `FunctionForm`, `Let`, `MisplacedDef`.
- SOLID: S, asks the context for binder lowering; answers `Result<core::Binder, Diagnostic>`; handled by `LoweringHandlers`; O, a new asker adds no edit here; its answer `Result<core::Binder, Diagnostic>` changes only with what its handler returns; L, `LoweringHandlers` answers it in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**v12 `MisplacedDef`** (form, `module_body/kinds/misplaced_def.rs`)

- Responsibility: Lowers a `def` written inside a body: reports it and lowers its value so later problems still show.
- State: the shape. Injected: `new(shape)`.
- Bounds: `BinderLowering`, `OriginLookup`, `RecoveredLowering`, `Source<ProblemReport>`. Uses: `WrittenBinder`, `FormHead`, `Placeholder`. Used by: `ValueDefinition`.
- SOLID: S, lowers a `def` written inside a body: reports it and lowers its value so later problems still show; O, a new need is one more bound beside `BinderLowering`, `OriginLookup`, `RecoveredLowering`, `Source<ProblemReport>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BinderLowering`, `OriginLookup`, `RecoveredLowering`, `Source<ProblemReport>`; I, it names 4 requests (`BinderLowering`, `OriginLookup`, `RecoveredLowering`, `Source<ProblemReport>`); D, it depends on `WrittenBinder`, `FormHead`, `Placeholder`, `BinderLowering`, `OriginLookup`, `RecoveredLowering`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods). Called by the `in_body` of `ValueDefinition`.
- Takes: `lower_misplaced_def` (1), `misplaced_def_parts` (1), `lower_misplaced_value` (1).

**v12 `MisplacedStruct`** (form, `module_body/kinds/misplaced_struct.rs`)

- Responsibility: Lowers a `struct` written inside a body: reports it and binds its name locally.
- State: the shape. Injected: `new(shape)`.
- Bounds: `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<ProblemReport>`. Uses: `WrittenBinder`, `HeadForm`, `Placeholder`. Used by: `StructDefinition`.
- SOLID: S, lowers a `struct` written inside a body: reports it and binds its name locally; O, a new need is one more bound beside `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<ProblemReport>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<ProblemReport>`; I, it names 4 requests (`HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<ProblemReport>`); D, it depends on `WrittenBinder`, `HeadForm`, `Placeholder`, `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Called by the `in_body` of `StructDefinition`.
- Takes: `lower_misplaced_struct` (1).

**v12 `RecoveredLowering`** (request, `requests/lowering/recovered_lowering.rs`)

- Responsibility: Asks the context for recovered lowering; answers `Result<Expr, Diagnostic>`; handled by `ExpressionSelection`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `BodyItemSelection`, `Call`, `CallArguments`, `CollectionLowering`, `ExpressionSelection`, `FieldAccessForm`, `FieldKeywordCall`, `IfForm`, `InferForm`, `Let`, `MacroCompilation`, `MatchForm`, and 7 more.
- SOLID: S, asks the context for recovered lowering; answers `Result<Expr, Diagnostic>`; handled by `ExpressionSelection`; O, a new asker adds no edit here; its answer `Result<Expr, Diagnostic>` changes only with what its handler returns; L, `ExpressionSelection` answers it by building `ExpressionSelection` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**v12 `WrittenBinder`** (form, `body/written_binder.rs`)

- Responsibility: Lowers a binder with its optional type annotation, in the scope given.
- State: the binder form. Injected: `new(form)`.
- Bounds: `NameDefinition`, `TypeLowering`. Uses: none. Used by: `FailedBodyDefinitions`, `Let`, `LoweringHandlers`, `MisplacedDef`, `MisplacedStruct`.
- SOLID: S, lowers a binder with its optional type annotation, in the scope given; O, a new need is one more bound beside `NameDefinition`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameDefinition`, `TypeLowering`; I, it names 2 requests (`NameDefinition`, `TypeLowering`); D, it depends on `NameDefinition`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods). `scoped` (a form with one more scope) becomes `Binder::in_scope`; its 9 callers outside the body build a `WrittenBinder` or call `Form::with_scope` from the reader, which their builds add.
- Takes: `scoped` (5), `lower_binder` (4).

**m06 `IncludesClause`** (existing, `views/declarations/includes_clause.rs`)

- Responsibility: Reads a trait's `includes` clause and checks each included path against the trait paths.
- State: unchanged. Injected: unchanged.
- Bounds: none. Uses: none. Used by: `RustTraitDefinition`, `TraitDefinition`.
- SOLID: S, reads a trait's `includes` clause and checks each included path against the trait paths; O, unchanged by this plan beyond its move to `views/declarations/includes_clause.rs`; it changes only when what it holds changes; L, no trait; `RustTraitDefinition`, `TraitDefinition` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, unchanged. `check_included_path` reads `tables.trait_paths` and `tables.bindings`, so s02, which removes `ExpansionTables`, changes its argument to the trait-path map and `&BindingArena` (2 arguments besides `self`); m06 changes the map to `&TraitPaths`.

**m06 `TraitPaths`** (owner, `state/declarations/trait_paths.rs`)

- Responsibility: Owns the Rust path each `rust-trait` binds and answers which other visible trait binds the same path.
- State: paths: FxHashMap<BindingId, RustTraitPath>. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: none. Used by: `RustTraitDefinition`, `TypeDeclarations`.
- SOLID: S, owns the Rust path each `rust-trait` binds and answers which other visible trait binds the same path; O, a new question about its state is a method here (4 of 7 non-private today); past 7 it splits; L, `TypeDeclarations` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (4 non-private counting trait methods). `other_trait(binding, path: &RustTraitPath, visible: VisibleTraits)`: `VisibleTraits` carries the visible bindings and the arena, so it takes 3 arguments; `IncludesClause::check_included_path` takes `&TraitPaths` in place of `&ExpansionTables`.
- Takes: `trait_binding_with_path` (2).

**m07 `FieldDeclaration`** (form, `module_body/parts/field_declaration.rs`)

- Responsibility: Lowers one `(name type)` field declaration.
- State: shape, field. Injected: `new(shape, field)`.
- Bounds: `TypeLowering`. Uses: `FieldLabel`. Used by: `EnumVariant`, `StructDefinition`.
- SOLID: S, lowers one `(name type)` field declaration; O, a new need is one more bound beside `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `TypeLowering`; I, it names 1 request (`TypeLowering`); D, it depends on `FieldLabel`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_field_declaration` (2).

**m07 `FieldLabel`** (value, `expression/kernel/field_label.rs`)

- Responsibility: A field's written label.
- State: name, span, spelling. Injected: `bare(shape, form)`.
- Bounds: none. Uses: none. Used by: `FieldAccessForm`, `FieldDeclaration`, `NewForm`.
- SOLID: S, a field's written label; O, a new case of what it describes is a variant or a field; `FieldAccessForm`, `FieldDeclaration` read it by name, so they change only for that case; L, plain data that `FieldAccessForm`, `FieldDeclaration`, `NewForm` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Exists as a struct; takes `field_label` as its constructor.
- Takes: `field_label` (3).

**m08 `EnumVariant`** (form, `module_body/parts/enum_variant.rs`)

- Responsibility: Reads one written variant: its name and arity, its named fields, its payload.
- State: shape, variant. Injected: `new(shape, variant)`.
- Bounds: `TypeLowering`. Uses: `FieldDeclaration`, `FormHead`, `WrittenTypeProblems`. Used by: `EnumDefinition`.
- SOLID: S, reads one written variant: its name and arity, its named fields, its payload; O, a new need is one more bound beside `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `TypeLowering`; I, it names 1 request (`TypeLowering`); D, it depends on `FieldDeclaration`, `FormHead`, `WrittenTypeProblems`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (5 non-private counting trait methods).
- Takes: `variant_shape` (2), `named_fields` (2), `declared_field` (1), `is_struct_payload` (2), `lower_variant_payload` (1), `lower_named_payload` (1).

**m09 `DeclarationViewHandlers`** (handlers, `expansion/views/declarations.rs`)

- Responsibility: Handles the declaration requests: builds `ImplementorBinders` and `WrittenTypeVariables` for their view requests, and builds `StructuralTraits` inside the handler of `StructuralTraitChecking` and runs the check.
- State: none. Injected: its requests.
- Asks: none. Uses: `StructuralTraits`, `ImplementorBinders`, `WrittenTypeVariables`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (3 bounds).
- SOLID: S, handles the declaration requests: builds `ImplementorBinders` and `WrittenTypeVariables` for their view requests, and builds `StructuralTraits` inside the handler of `StructuralTraitChecking` and runs the check; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `StructuralTraitChecking`, `ImplementorBinding`, `TypeVariableReading`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `StructuralTraits`, `ImplementorBinders`, `WrittenTypeVariables`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m09 `ImplementorBinders`** (view, `views/declarations/implementor_binders.rs`)

- Responsibility: Binds an implementor's type variables around a specialized method signature.
- State: bindings: Bindings<'a>. Injected: `DeclarationViewHandlers`, for `TypeVariableReading`.
- Bounds: none. Uses: `Bindings`. Used by: `DeclarationViewHandlers`, `ImplementorBinding`.
- SOLID: S, binds an implementor's type variables around a specialized method signature; O, a question over its 1 field is a method here (3 of 7 non-private); one over other fields is a new view; L, built by `DeclarationViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (3 non-private counting trait methods). Non-private: `new`, `variables`, `wrap` (audit finding 6).
- Takes: `implementor_variables` (1), `collect_implementor_variables` (2), `wrap_implementor_binders` (1).

**m09 `ImplementorBinding`** (request, `views/declarations/implementor_binding.rs`)

- Responsibility: Asks the context for implementor binding; answers `ImplementorBinders<'a>`; handled by `DeclarationViewHandlers`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `ImplementorBinders`. Used by: `ImplMethods`.
- SOLID: S, asks the context for implementor binding; answers `ImplementorBinders<'a>`; handled by `DeclarationViewHandlers`; O, a new asker adds no edit here; its answer `ImplementorBinders<'a>` changes only with what its handler returns; L, `DeclarationViewHandlers` answers it by building `ImplementorBinders` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `ImplementorBinders`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**m09 `TypeVariableReading`** (request, `views/declarations/type_variable_reading.rs`)

- Responsibility: Asks the context for type variable reading; answers `WrittenTypeVariables<'a>`; handled by `DeclarationViewHandlers`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `WrittenTypeVariables`. Used by: `ImplDefinition`.
- SOLID: S, asks the context for type variable reading; answers `WrittenTypeVariables<'a>`; handled by `DeclarationViewHandlers`; O, a new asker adds no edit here; its answer `WrittenTypeVariables<'a>` changes only with what its handler returns; L, `DeclarationViewHandlers` answers it by building `WrittenTypeVariables` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `WrittenTypeVariables`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**m09 `WrittenTypeVariables`** (view, `views/declarations/written_type_variables.rs`)

- Responsibility: Finds the type variables a written implementor uses that no name binds.
- State: bindings: Bindings<'a>. Injected: `DeclarationViewHandlers`, for `TypeVariableReading`.
- Bounds: none. Uses: `Bindings`. Used by: `DeclarationViewHandlers`, `TypeVariableReading`.
- SOLID: S, finds the type variables a written implementor uses that no name binds; O, a question over its 3 fields is a method here (3 of 7 non-private); one over other fields is a new view; L, built by `DeclarationViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 7 inherent methods, 0 trait methods (3 non-private counting trait methods). Takes the three dependencies directly, not the `Bindings` wrapper (audit finding 6).
- Takes: `unresolved_type_variables` (1), `collect_unresolved_type_variables` (2), `collect_unresolved_variable` (1), `already_found` (1), `type_arguments` (1), `is_type_variable` (2).

**m10 `ImplementorLowering`** (request, `requests/lowering/implementor_lowering.rs`)

- Responsibility: Asks the context for implementor lowering; answers `Result<TypeExpr, Diagnostic>`; handled by `LoweringHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `RustTraitEntries`.
- SOLID: S, asks the context for implementor lowering; answers `Result<TypeExpr, Diagnostic>`; handled by `LoweringHandlers`; O, a new asker adds no edit here; its answer `Result<TypeExpr, Diagnostic>` changes only with what its handler returns; L, `LoweringHandlers` answers it by building `RustTraitImplementor` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m10 `RustTraitClauses`** (form, `module_body/kinds/rust_trait/rust_trait_clauses.rs`)

- Responsibility: Lowers a `rust-trait`'s `help`, `requires`, `includes` and structural clauses.
- State: shape, lowered. Injected: `new(shape)`.
- Bounds: `BoundLowering`, `NameResolution`. Uses: `RustTraitEntryKind`, `StructuralClauseProblems`. Used by: `RustTraitDefinition`, `RustTraitEntries`.
- SOLID: S, lowers a `rust-trait`'s `help`, `requires`, `includes` and structural clauses; O, a new need is one more bound beside `BoundLowering`, `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BoundLowering`, `NameResolution`; I, it names 2 requests (`BoundLowering`, `NameResolution`); D, it depends on `RustTraitEntryKind`, `StructuralClauseProblems`, `BoundLowering`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 5 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_rust_trait_clause` (1), `single_structural_clause` (1), `lower_rust_trait_requires` (1), `lower_rust_trait_help` (1).

**m10 `RustTraitEntries`** (form, `module_body/kinds/rust_trait/rust_trait_entries.rs`)

- Responsibility: Lowers a `rust-trait`'s method and associated type entries, handing clauses to `RustTraitClauses`.
- State: shape, scope, lowered: RustTraitLowered. Injected: `new(shape, scope)`.
- Bounds: `BoundLowering`, `ImplementorLowering`, `NameResolution`, `TypeLowering`. Uses: `RustTraitClauses`, `RustTraitEntryKind`. Used by: `RustTraitDefinition`.
- SOLID: S, lowers a `rust-trait`'s method and associated type entries, handing clauses to `RustTraitClauses`; O, a new need is one more bound beside `BoundLowering`, `ImplementorLowering`, `NameResolution`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BoundLowering`, `ImplementorLowering`, `NameResolution`, `TypeLowering`; I, it names 4 requests (`BoundLowering`, `ImplementorLowering`, `NameResolution`, `TypeLowering`); D, it depends on `RustTraitClauses`, `RustTraitEntryKind`, `BoundLowering`, `ImplementorLowering`, `NameResolution`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 5 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_rust_trait_entries` (1), `lower_rust_trait_entry` (1), `lower_rust_trait_associated` (1), `lower_rust_trait_method` (1).

**m11 `BodyPlace`** (value, `requests/body_place.rs`)

- Responsibility: Where a body item sits: the rest of the body after it and the module's use sites, which a body form may consume or extend.
- State: `rest: &mut RestOfBody`, `use_sites: &mut DefinitionContext`. Injected: built by `BodyItemSelection` for one body item.
- Bounds: none. Uses: `RestOfBody`, `DefinitionContext`. Used by: `KernelFormKind`.
- SOLID: S, where a body item sits: the rest of the body after it and the module's use sites, which a body form may consume or extend; O, a new case of what it describes is a variant or a field; `KernelFormKind` reads it by name, so they change only for that case; L, plain data that `KernelFormKind` holds by its concrete type; I, it names no request; D, it depends on `RestOfBody`, `DefinitionContext`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**m11 `DeclaredDefinition`** (trait, `requests/declared_definition.rs`)

- Responsibility: A definition kind's declared state: the round it lowers in and how it lowers, behind a box so `ModuleBody` needs no match over kinds.
- State: none. Injected: implemented by each kind.
- Bounds: none. Uses: `LoweringRound`. Used by: `TopLevelItem`.
- SOLID: S, a definition kind's declared state: the round it lowers in and how it lowers, behind a box so `ModuleBody` needs no match over kinds; O, a new implementor adds no edit here; 1 types implement or name it; L, each kind's declared value implements it; `ModuleBody` lowers any of them through the box; I, it names no request; D, it depends on `LoweringRound`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m11 `DefinitionContext`** (existing, `requests/definition_context.rs`)

- Responsibility: Today's use-site scopes of a module body, moved below the forms because `WrittenDefinition` and `BodyPlace` name it.
- State: unchanged. Injected: unchanged.
- Bounds: none. Uses: none. Used by: `BodyPlace`, `WrittenDefinition`.
- SOLID: S, today's use-site scopes of a module body, moved below the forms because `WrittenDefinition` and `BodyPlace` name it; O, unchanged by this plan beyond its move to `requests/definition_context.rs`; it changes only when what it holds changes; L, no trait; `BodyPlace`, `ModuleBody`, `WrittenDefinition` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m11 `KernelFormKind`** (trait, `requests/kernel_form_kind.rs`)

- Responsibility: The interface of a kernel form in every position: lower it as an expression, place it in a body, register it at a module's top level; each method has the default that most forms share.
- State: none. Injected: its constructor.
- Bounds: none. Uses: `WrittenDefinition`, `BodyPlace`, `TopLevelItem`. Used by: `AtTopLevel`, `BorrowForm`, `CollectionLowering`, `DerefForm`, `DeriveDefinition`, `DoForm`, `EnumDefinition`, `ExportDefinition`, `FieldAccessForm`, `FunctionForm`, `IfForm`, `ImplDefinition`, and 19 more.
- SOLID: S, the interface of a kernel form in every position: lower it as an expression, place it in a body, register it at a module's top level; each method has the default that most forms share; O, a new implementor adds no edit here; 31 types implement or name it; L, every kernel form implements it; `KernelForms` runs any of them through an operation; I, it names no request; D, it depends on `WrittenDefinition`, `BodyPlace`, `TopLevelItem`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m11 `LoweringRound`** (value, `requests/lowering_round.rs`)

- Responsibility: The round a declared definition lowers in: definitions, implementations, exports.
- State: variants. Injected: `ORDER`.
- Bounds: none. Uses: none. Used by: `DeclaredDefinition`, `ModuleBody`.
- SOLID: S, the round a declared definition lowers in: definitions, implementations, exports; O, a new case of what it describes is a variant or a field; `DeclaredDefinition`, `ModuleBody` read it by name, so they change only for that case; L, plain data that `DeclaredDefinition`, `ModuleBody` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**m11 `TopLevelItem`** (value, `requests/top_level_item.rs`)

- Responsibility: What a form written at a module's top level gives the registration pass: a declared definition, items to splice, or nothing a module may hold.
- State: variants `Declared(Box<dyn DeclaredDefinition<C>>)`, `Spliced`, `NotADefinition`. Injected: returned by `KernelFormKind::at_top_level`.
- Bounds: none. Uses: `DeclaredDefinition`. Used by: `DefinitionDeclaring`, `KernelFormKind`, `TopLevelSelection`.
- SOLID: S, what a form written at a module's top level gives the registration pass: a declared definition, items to splice, or nothing a module may hold; O, a new case of what it describes is a variant or a field; `DefinitionDeclaring`, `KernelFormKind` read it by name, so they change only for that case; L, plain data that `DefinitionDeclaring`, `KernelFormKind`, `TopLevelSelection` hold by its concrete type; I, it names no request; D, it depends on `DeclaredDefinition`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m11 `WrittenDefinition`** (value, `requests/written_definition.rs`)

- Responsibility: A definition form as written: its kernel definition form, the form, the module.
- State: definition, form, module. Injected: built by `WrittenFormRegistration`.
- Bounds: none. Uses: `DefinitionContext`. Used by: `KernelFormKind`, `TopLevelSelection`, `WrittenFormRegistration`.
- SOLID: S, a definition form as written: its kernel definition form, the form, the module; O, a new case of what it describes is a variant or a field; `KernelFormKind`, `TopLevelSelection` read it by name, so they change only for that case; L, plain data that `KernelFormKind`, `TopLevelSelection`, `WrittenFormRegistration` hold by its concrete type; I, it names no request; D, it depends on `DefinitionContext`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).

**m12 `MacroAnswer`** (request, `requests/macros/macro_answer.rs`)

- Responsibility: Asks the context for macro answer; answers `Option<BindingId>`; handled by `MacroHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `ModuleBodyExpansion`, `TypeSignature`.
- SOLID: S, asks the context for macro answer; answers `Option<BindingId>`; handled by `MacroHandlers`; O, a new asker adds no edit here; its answer `Option<BindingId>` changes only with what its handler returns; L, `MacroHandlers` answers it by building `AnsweringMacroSearch` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m12 `TypeSignature`** (kind, `module_body/kinds/type_signature.rs`)

- Responsibility: Declares and lowers `(type name signature)`.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `MacroAnswer`, `NameResolution`, `TypeLowering`. Uses: `ImplProblems`, `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, declares and lowers `(type name signature)`; O, `KernelForms` reaches it through the arm `Definition(Type)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `MacroAnswer`, `NameResolution`, `TypeLowering`; I, it names 3 requests (`MacroAnswer`, `NameResolution`, `TypeLowering`); D, it depends on `ImplProblems`, `KernelFormKind`, `MacroAnswer`, `NameResolution`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `lower_signature` (1), `signature_binding` (1).

**m13 `LoweredGlobal`** (request, `requests/compile_time/lowered_global.rs`)

- Responsibility: Asks the context for lowered global; answers `Result<Rc<Expr>, Diagnostic>`; handled by `CompileTimeHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `CompileTimeCheck`, `GlobalEvaluation`, `ValueDefinition`.
- SOLID: S, asks the context for lowered global; answers `Result<Rc<Expr>, Diagnostic>`; handled by `CompileTimeHandlers`; O, a new asker adds no edit here; its answer `Result<Rc<Expr>, Diagnostic>` changes only with what its handler returns; L, `CompileTimeHandlers` answers it by building `GlobalLowering` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m13 `ValueDefinition`** (kind, `module_body/kinds/value_definition.rs`)

- Responsibility: Declares a `def` (a macro or a global) and lowers a global with its annotation.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `LoweredGlobal`, `NameDefinition`, `OriginLookup`, `Source<BudgetArena>`, `Source<GlobalTable>`, `Source<MacroTable>`, `TypeLowering`. Uses: `FailedGlobals`, `FormHead`, `KernelFormKind`, `MisplacedDef`. Used by: `KernelForms`.
- SOLID: S, declares a `def` (a macro or a global) and lowers a global with its annotation; O, `KernelForms` reaches it through the arm `Definition(Def)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares), in_body (through `MisplacedDef`); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `LoweredGlobal`, `NameDefinition`, `OriginLookup`, `Source<BudgetArena>`, `Source<GlobalTable>`, `Source<MacroTable>`, `TypeLowering`; I, it names 7 requests (`LoweredGlobal`, `NameDefinition`, `OriginLookup`, `Source<BudgetArena>`, `Source<GlobalTable>`, `Source<MacroTable>`, `TypeLowering`); D, it depends on `FailedGlobals`, `FormHead`, `KernelFormKind`, `MisplacedDef`, `LoweredGlobal`, `NameDefinition`, `OriginLookup`, `Source<BudgetArena>`, `Source<GlobalTable>`, `Source<MacroTable>`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `register_def` (1), `lower_def` (1).

**m14 `DeriveDefinition`** (kind, `module_body/kinds/derive_definition.rs`)

- Responsibility: Lowers `derive` of traits onto a struct or enum of the same module.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `NameResolution`. Uses: `ImplProblems`, `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `derive` of traits onto a struct or enum of the same module; O, `KernelForms` reaches it through the arm `Definition(Derive)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `NameResolution`; I, it names 1 request (`NameResolution`); D, it depends on `ImplProblems`, `KernelFormKind`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `lower_derive` (1), `derived_trait` (1).

**m15 `BodyLowering`** (request, `requests/lowering/body_lowering.rs`)

- Responsibility: Asks the context for body lowering; answers `Result<Block, Diagnostic>`; handled by `LoweringHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `DoForm`, `FunctionForm`, `MatchForm`, `SessionEntries`, `SplicedDo`, `TextViewForm`.
- SOLID: S, asks the context for body lowering; answers `Result<Block, Diagnostic>`; handled by `LoweringHandlers`; O, a new asker adds no edit here; its answer `Result<Block, Diagnostic>` changes only with what its handler returns; L, `LoweringHandlers` answers it by building `Body` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m15 `ExpressionLowering`** (request, `requests/lowering/expression_lowering.rs`)

- Responsibility: Asks the context for expression lowering; answers `Result<Expr, Diagnostic>`; handled by `ExpressionSelection`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `BorrowForm`, `CollectionLowering`, `DerefForm`, `GlobalLowering`, `MacroApplicationRun`, `MacroCompilation`, `MismatchHelpForm`, `NewForm`, `SessionLowering`.
- SOLID: S, asks the context for expression lowering; answers `Result<Expr, Diagnostic>`; handled by `ExpressionSelection`; O, a new asker adds no edit here; its answer `Result<Expr, Diagnostic>` changes only with what its handler returns; L, `ExpressionSelection` answers it by building `ExpressionSelection` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m15 `MismatchHelpForm`** (form, `module_body/kinds/rows/mismatch_help_form.rs`)

- Responsibility: Lowers a `mismatch-help` definition into its rows.
- State: unchanged. Injected: unchanged.
- Bounds: `ExpressionLowering`, `RecoveredLowering`. Uses: none. Used by: `KernelForms`, `RowForm`.
- SOLID: S, lowers a `mismatch-help` definition into its rows; O, a new need is one more bound beside `ExpressionLowering`, `RecoveredLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `ExpressionLowering`, `RecoveredLowering`; I, it names 2 requests (`ExpressionLowering`, `RecoveredLowering`); D, it depends on `ExpressionLowering`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 1 trait method (3 non-private counting trait methods). Holds `&mut Expander` today; becomes generic over `C`. Implements `RowKind<C>` (`lower_row`), the row form `RowDefinition<F>` is generic over. Today it holds `&mut Expander` as a field; that field goes, and each method takes the context instead.

**m15 `RowDefinition`** (kind, `module_body/kinds/row_definition.rs`)

- Responsibility: Holds a row definer (`mismatch-help`, `text-view`) between the passes and lowers it with its row form.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: none. Uses: `KernelFormKind`, `RowForm`. Used by: `KernelForms`.
- SOLID: S, holds a row definer (`mismatch-help`, `text-view`) between the passes and lowers it with its row form; O, `KernelForms` reaches it through the arm `Definition(MismatchHelp)`, `Definition(TextView)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only none; I, it names no request; D, it depends on `KernelFormKind`, `RowForm`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 5 trait methods (5 non-private counting trait methods). `KernelForms` names `RowDefinition<MismatchHelpForm>` in the arm `Definition(MismatchHelp)` and `RowDefinition<TextViewForm>` in `Definition(TextView)`; the row form implements `RowKind<C>`.

**m15 `RowForm`** (existing, `module_body/kinds/rows/row_form.rs`)

- Responsibility: Lowers a declared row of a `mismatch-help` or `text-view` definition.
- State: unchanged. Injected: unchanged.
- Bounds: none. Uses: `MismatchHelpForm`, `TextViewForm`. Used by: `RowDefinition`.
- SOLID: S, lowers a declared row of a `mismatch-help` or `text-view` definition; O, unchanged by this plan beyond its move to `module_body/kinds/rows/row_form.rs`; it changes only when what it holds changes; L, no trait; `RowDefinition` use it by its concrete type; I, it names no request; D, it depends on `MismatchHelpForm`, `TextViewForm`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Holds `&mut Expander` today; becomes generic over `C` with the bounds of its two row forms. Today it holds `&mut Expander` as a field; that field goes, and each method takes the context instead.

**m15 `TextViewForm`** (form, `module_body/kinds/rows/text_view_form.rs`)

- Responsibility: Lowers a `text-view` definition into its rows.
- State: unchanged. Injected: unchanged.
- Bounds: `BodyLowering`. Uses: none. Used by: `KernelForms`, `RowForm`.
- SOLID: S, lowers a `text-view` definition into its rows; O, a new need is one more bound beside `BodyLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BodyLowering`; I, it names 1 request (`BodyLowering`); D, it depends on `BodyLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 1 trait method (3 non-private counting trait methods). Holds `&mut Expander` today; becomes generic over `C`. Implements `RowKind<C>` (`lower_row`), the row form `RowDefinition<F>` is generic over. Today it holds `&mut Expander` as a field; that field goes, and each method takes the context instead.

**m16 `Importing`** (request, `requests/modules/importing.rs`)

- Responsibility: Asks the context for importing; answers `Result<(), Diagnostic>`; handled by `ModuleHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `SourceModuleLoad`, `UseDefinition`.
- SOLID: S, asks the context for importing; answers `Result<(), Diagnostic>`; handled by `ModuleHandlers`; O, a new asker adds no edit here; its answer `Result<(), Diagnostic>` changes only with what its handler returns; L, `ModuleHandlers` answers it by building `Import` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m16 `UseDefinition`** (kind, `module_body/kinds/use_definition.rs`)

- Responsibility: Declares a `use` by importing; records the written use for the linter when it lowers.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `Importing`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, declares a `use` by importing; records the written use for the linter when it lowers; O, `KernelForms` reaches it through the arm `Definition(Use)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `Importing`; I, it names 1 request (`Importing`); D, it depends on `KernelFormKind`, `Importing`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).

**m17 `ExportDefinition`** (kind, `module_body/kinds/export_definition.rs`)

- Responsibility: Lowers an `export`: each name, and a trait's methods or an enum's constructors with it.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `NameResolution`, `Source<DeclaredEnums>`, `Source<DeclaredTraits>`, `Source<ModuleRegistry>`, `Source<ProblemReport>`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers an `export`: each name, and a trait's methods or an enum's constructors with it; O, `KernelForms` reaches it through the arm `Definition(Export)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `NameResolution`, `Source<DeclaredEnums>`, `Source<DeclaredTraits>`, `Source<ModuleRegistry>`, `Source<ProblemReport>`; I, it names 5 requests (`NameResolution`, `Source<DeclaredEnums>`, `Source<DeclaredTraits>`, `Source<ModuleRegistry>`, `Source<ProblemReport>`); D, it depends on `KernelFormKind`, `NameResolution`, `Source<DeclaredEnums>`, `Source<DeclaredTraits>`, `Source<ModuleRegistry>`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 3 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `lower_exports` (1), `export_name` (1), `export_trait_methods` (1), `export_enum_constructors` (1).

**m18 `ImportBinding`** (request, `requests/operations/import_binding.rs`)

- Responsibility: Asks the context to bind an imported name in the importing module: the handler builds `ImportBinder` and binds it.
- State: what to define, bind or check. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `FailedBodyDefinitions`, `RustTypeDefinition`, `StructDefinition`.
- SOLID: S, asks the context to bind an imported name in the importing module: the handler builds `ImportBinder` and binds it; O, a new asker adds no edit here; its answer `Result<BindingId, Diagnostic>` changes only with what its handler returns; L, `NameViewHandlers` answers it by building `ImportBinder` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m18 `StructDefinition`** (kind, `module_body/kinds/struct_definition.rs`)

- Responsibility: Declares a struct's name and lowers its parameters and fields.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `HeadLowering`, `ImportBinding`, `NameDefinition`, `OriginLookup`. Uses: `DefinitionHead`, `FieldDeclaration`, `KernelFormKind`, `MisplacedStruct`, `TypeName`, `WrittenTypeProblems`. Used by: `KernelForms`.
- SOLID: S, declares a struct's name and lowers its parameters and fields; O, `KernelForms` reaches it through the arm `Definition(Struct)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares), in_body (through `MisplacedStruct`); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `HeadLowering`, `ImportBinding`, `NameDefinition`, `OriginLookup`; I, it names 4 requests (`HeadLowering`, `ImportBinding`, `NameDefinition`, `OriginLookup`); D, it depends on `DefinitionHead`, `FieldDeclaration`, `KernelFormKind`, `MisplacedStruct`, `TypeName`, `WrittenTypeProblems`, `HeadLowering`, `ImportBinding`, `NameDefinition`, `OriginLookup`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `register_struct` (1), `lower_struct` (1).

**m19 `RustTypeDefinition`** (kind, `module_body/kinds/rust_type_definition.rs`)

- Responsibility: Declares a `rust-type`'s name and lowers it with `RustTypeLowering`.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `ImportBinding`, `NameDefinition`, `OriginLookup`. Uses: `KernelFormKind`, `RustTypeLowering`, `TypeName`. Used by: `KernelForms`.
- SOLID: S, declares a `rust-type`'s name and lowers it with `RustTypeLowering`; O, `KernelForms` reaches it through the arm `Definition(RustType)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `ImportBinding`, `NameDefinition`, `OriginLookup`; I, it names 3 requests (`ImportBinding`, `NameDefinition`, `OriginLookup`); D, it depends on `KernelFormKind`, `RustTypeLowering`, `TypeName`, `ImportBinding`, `NameDefinition`, `OriginLookup`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `register_rust_type` (1).

**m20 `EnumDefinition`** (kind, `module_body/kinds/enum_definition.rs`)

- Responsibility: Declares an enum and its constructors, and lowers its variants and its `rust` clause.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredEnums>`. Uses: `DefinitionHead`, `EnumConstructorName`, `EnumRustClause`, `EnumRustTemplate`, `EnumVariant`, `KernelFormKind`, `NameProblems`, `WrittenTypeProblems`. Used by: `KernelForms`.
- SOLID: S, declares an enum and its constructors, and lowers its variants and its `rust` clause; O, `KernelForms` reaches it through the arm `Definition(Enum)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredEnums>`; I, it names 4 requests (`HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredEnums>`); D, it depends on `DefinitionHead`, `EnumConstructorName`, `EnumRustClause`, `EnumRustTemplate`, `EnumVariant`, `KernelFormKind`, `NameProblems`, `WrittenTypeProblems`, `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredEnums>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 2 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `register_enum` (1), `first_enum_variant` (2), `lower_enum` (1), `lower_variant` (1).

**m21 `LambdaLowering`** (request, `requests/lowering/lambda_lowering.rs`)

- Responsibility: Asks the context for lambda lowering; answers `Result<Expr, Diagnostic>`; handled by `LoweringHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `ExpressionSelection`, `ImplMethods`, `MacroCompilation`, `TraitDefault`.
- SOLID: S, asks the context for lambda lowering; answers `Result<Expr, Diagnostic>`; handled by `LoweringHandlers`; O, a new asker adds no edit here; its answer `Result<Expr, Diagnostic>` changes only with what its handler returns; L, `LoweringHandlers` answers it by building `FunctionForm` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m21 `MethodReceiver`** (value, `module_body/kinds/trait/method_receiver.rs`)

- Responsibility: Says whether a trait method's first parameter is its receiver, for the method and for its default body alike.
- State: the first parameter. Injected: `MethodReceiver::of(parameters)`.
- Bounds: none. Uses: none. Used by: `TraitDefault`.
- SOLID: S, says whether a trait method's first parameter is its receiver, for the method and for its default body alike; O, a new case of what it describes is a variant or a field; `TraitDefault` reads it by name, so they change only for that case; L, plain data that `TraitDefault` holds by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `is_receiver` (2).

**m21 `TraitDefault`** (form, `module_body/kinds/trait/trait_default.rs`)

- Responsibility: Lowers a trait method's default body into a hidden global.
- State: `DefaultMethod { parameters, method, body, scheme }`. Injected: `new(default)`.
- Bounds: `LambdaLowering`, `Source<BindingArena>`. Uses: `MethodReceiver`. Used by: `TraitDefinition`, `TraitMethodLowering`.
- SOLID: S, lowers a trait method's default body into a hidden global; O, a new need is one more bound beside `LambdaLowering`, `Source<BindingArena>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `LambdaLowering`, `Source<BindingArena>`; I, it names 2 requests (`LambdaLowering`, `Source<BindingArena>`); D, it depends on `MethodReceiver`, `LambdaLowering`, `Source<BindingArena>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). `lower_trait_default` (6 arguments) takes the parameter object; the core module is an argument of `lower`, as in every kind (audit finding 6).
- Takes: `lower_trait_default` (1).

**m21 `TraitHeader`** (form, `module_body/kinds/trait/trait_header.rs`)

- Responsibility: Defines a trait's associated types and lowers its supertraits.
- State: shape and scope. Injected: `new(shape, scope)`.
- Bounds: `BoundLowering`, `NameDefinition`. Uses: `AssociatedTypeEntry`. Used by: `TraitDefinition`.
- SOLID: S, defines a trait's associated types and lowers its supertraits; O, a new need is one more bound beside `BoundLowering`, `NameDefinition`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BoundLowering`, `NameDefinition`; I, it names 2 requests (`BoundLowering`, `NameDefinition`); D, it depends on `AssociatedTypeEntry`, `BoundLowering`, `NameDefinition`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `define_associated_types` (1), `lower_supertraits` (1).

**m22 `TraitDefinition`** (kind, `module_body/kinds/trait/trait_definition.rs`)

- Responsibility: Declares a trait and its methods, and lowers it, recording the declaration for the impls that follow.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<Scopes>`. Uses: `AssociatedTypeEntry`, `DefinitionHead`, `IncludesClause`, `KernelFormKind`, `TraitDefault`, `TraitHeader`, `TraitMethodLowering`, `WrittenTypeBinder`. Used by: `KernelForms`.
- SOLID: S, declares a trait and its methods, and lowers it, recording the declaration for the impls that follow; O, `KernelForms` reaches it through the arm `Definition(Trait)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<Scopes>`; I, it names 5 requests (`HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<Scopes>`); D, it depends on `AssociatedTypeEntry`, `DefinitionHead`, `IncludesClause`, `KernelFormKind`, `TraitDefault`, `TraitHeader`, `TraitMethodLowering`, `WrittenTypeBinder`, `HeadLowering`, `NameDefinition`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<Scopes>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `register_trait` (1), `lower_trait` (1).

**m22 `TraitMethodLowering`** (form, `module_body/kinds/trait/trait_method_lowering.rs`)

- Responsibility: Lowers a trait's method signatures into schemes over the self variable.
- State: the trait's `TraitShape` (binding, self variable, rust name, scope, associated). Injected: `new(shape)`.
- Bounds: `NameResolution`, `TypeLowering`. Uses: `TraitDefault`. Used by: `TraitDefinition`.
- SOLID: S, lowers a trait's method signatures into schemes over the self variable; O, a new need is one more bound beside `NameResolution`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `TypeLowering`; I, it names 2 requests (`NameResolution`, `TypeLowering`); D, it depends on `TraitDefault`, `NameResolution`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 5 inherent methods, 0 trait methods (2 non-private counting trait methods). `trait_method_scheme` (5 arguments) reads the shape.
- Takes: `lower_trait_methods` (1), `lower_trait_method` (1), `trait_method_scheme` (1).

**m23 `ImplAssociatedTypes`** (form, `module_body/kinds/impl/impl_associated_types.rs`)

- Responsibility: Lowers an impl's associated types against its trait's declaration.
- State: `ImplShape` (declared, trait name, type name, implementor span). Injected: `new(shape)`.
- Bounds: `Source<ProblemReport>`, `TypeLowering`. Uses: `AssociatedTypeEntry`, `AssociatedTypeProblems`. Used by: `ImplDefinition`.
- SOLID: S, lowers an impl's associated types against its trait's declaration; O, a new need is one more bound beside `Source<ProblemReport>`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Source<ProblemReport>`, `TypeLowering`; I, it names 2 requests (`Source<ProblemReport>`, `TypeLowering`); D, it depends on `AssociatedTypeEntry`, `AssociatedTypeProblems`, `Source<ProblemReport>`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_impl_associated` (1), `lower_associated_entry` (1).

**m23 `ImplMethods`** (form, `module_body/kinds/impl/impl_methods.rs`)

- Responsibility: Lowers an impl's methods against its trait's declaration and reports the missing ones.
- State: `ImplShape`, implemented: Vec. Injected: `new(shape)`.
- Bounds: `ImplementorBinding`, `LambdaLowering`, `NameResolution`, `Source<BindingArena>`, `Source<ProblemReport>`. Uses: `ImplProblems`. Used by: `ImplDefinition`.
- SOLID: S, lowers an impl's methods against its trait's declaration and reports the missing ones; O, a new need is one more bound beside `ImplementorBinding`, `LambdaLowering`, `NameResolution`, `Source<BindingArena>`, `Source<ProblemReport>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `ImplementorBinding`, `LambdaLowering`, `NameResolution`, `Source<BindingArena>`, `Source<ProblemReport>`; I, it names 5 requests (`ImplementorBinding`, `LambdaLowering`, `NameResolution`, `Source<BindingArena>`, `Source<ProblemReport>`); D, it depends on `ImplProblems`, `ImplementorBinding`, `LambdaLowering`, `NameResolution`, `Source<BindingArena>`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (2 non-private counting trait methods). `lower_impl_method` (74 lines) splits into `lower`, `specialized_signature` and `hidden_method`.
- Takes: `lower_impl_methods` (1), `report_missing_methods` (1), `lower_impl_method` (1).

**m24 `ImplDefinition`** (kind, `module_body/kinds/impl/impl_definition.rs`)

- Responsibility: Declares an impl's scope and lowers its trait, its implementor, its associated types and its methods.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `NameResolution`, `Source<DeclaredTraits>`, `Source<Scopes>`, `TypeLowering`, `TypeVariableReading`. Uses: `ImplAssociatedTypes`, `ImplMethods`, `ImplProblems`, `KernelFormKind`, `WrittenTypeBinder`. Used by: `KernelForms`.
- SOLID: S, declares an impl's scope and lowers its trait, its implementor, its associated types and its methods; O, `KernelForms` reaches it through the arm `Definition(Impl)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `NameResolution`, `Source<DeclaredTraits>`, `Source<Scopes>`, `TypeLowering`, `TypeVariableReading`; I, it names 5 requests (`NameResolution`, `Source<DeclaredTraits>`, `Source<Scopes>`, `TypeLowering`, `TypeVariableReading`); D, it depends on `ImplAssociatedTypes`, `ImplMethods`, `ImplProblems`, `KernelFormKind`, `WrittenTypeBinder`, `NameResolution`, `Source<DeclaredTraits>`, `Source<Scopes>`, `TypeLowering`, `TypeVariableReading`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 4 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `register_impl` (1), `lower_impl` (1), `impl_trait` (1), `impl_type` (1), `reject_bare_implementor` (1), `bind_implementor_variables` (1).

**m25 `RustTraitDefinition`** (kind, `module_body/kinds/rust_trait/rust_trait_definition.rs`)

- Responsibility: Declares a `rust-trait` and its methods and associated types, and lowers it with its path, structural clause and entries.
- State: the declared parts, built by its `at_top_level` and boxed as `DeclaredDefinition`. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `NameDefinition`, `NameResolution`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<ProblemReport>`, `Source<TraitPaths>`, `StructuralTraitChecking`. Uses: `IncludesClause`, `KernelFormKind`, `RustTemplateProblems`, `RustTraitClauses`, `RustTraitEntries`, `RustTraitEntryKind`, `StructuralTraitChecking`, `WrittenTypeBinder`, `TypeName`. Used by: `KernelForms`.
- SOLID: S, declares a `rust-trait` and its methods and associated types, and lowers it with its path, structural clause and entries; O, `KernelForms` reaches it through the arm `Definition(RustTrait)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides at_top_level (declares); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `NameDefinition`, `NameResolution`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<ProblemReport>`, `Source<TraitPaths>`, `StructuralTraitChecking`; I, it names 7 requests (`NameDefinition`, `NameResolution`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<ProblemReport>`, `Source<TraitPaths>`, `StructuralTraitChecking`); D, it depends on `IncludesClause`, `KernelFormKind`, `RustTemplateProblems`, `RustTraitClauses`, `RustTraitEntries`, `RustTraitEntryKind`, `StructuralTraitChecking`, `WrittenTypeBinder`, `TypeName`, `NameDefinition`, `NameResolution`, `OriginLookup`, `Source<DeclaredTraits>`, `Source<ProblemReport>`, `Source<TraitPaths>`, `StructuralTraitChecking`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 2 inherent methods, 5 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>` (`in_expression`, `in_body`, `at_top_level`) and `DeclaredDefinition<C>` (`round`, `lower`).
- Takes: `register_rust_trait` (1), `lower_rust_trait` (1), `warn_second_trait_path` (1).

**m25 `StructuralTraitChecking`** (request, `requests/operations/structural_trait_checking.rs`)

- Responsibility: Asks the context to check a structural trait's clauses and claim its path: the handler builds `StructuralTraits` and checks.
- State: what to define, bind or check. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `RustTraitDefinition`.
- SOLID: S, asks the context to check a structural trait's clauses and claim its path: the handler builds `StructuralTraits` and checks; O, a new asker adds no edit here; its answer `Result<(), Diagnostic>` changes only with what its handler returns; L, `DeclarationViewHandlers` answers it by building `StructuralTraits` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 1 inherent method, 1 trait method (2 non-private counting trait methods).
- Takes: `structural_traits` (1).

**m25 `StructuralTraits`** (existing, `views/declarations/structural_traits.rs`)

- Responsibility: Checks a `rust-trait`'s `structural` clause: that its trait has one shared-self method and that no other trait claims its path.
- State: none. Injected: `DeclarationViewHandlers`, inside the handler of `StructuralTraitChecking`; it never leaves the handler.
- Bounds: none. Uses: `ClauseReading`. Used by: `DeclarationViewHandlers`.
- SOLID: S, checks a `rust-trait`'s `structural` clause: that its trait has one shared-self method and that no other trait claims its path; O, unchanged by this plan beyond its move to `views/declarations/structural_traits.rs`; it changes only when what it holds changes; L, no trait; `DeclarationViewHandlers` use it by its concrete type; I, it names no request; D, it depends on `ClauseReading`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m26 `AtTopLevel`** (operation, `expansion/lowering/top_level_selection.rs`)

- Responsibility: The top-level position's operation: calls `at_top_level` on the type `KernelForms` names.
- State: the written definition, the use sites and `&mut Expansion`. Injected: built by `TopLevelSelection` for one kernel form.
- Asks: none. Uses: `KernelFormKind`, `KernelOperation`. Used by: `TopLevelSelection`.
- SOLID: S, the top-level position's operation: calls `at_top_level` on the type `KernelForms` names; O, a new position is a new operation; this one changes only if its position's method of `KernelFormKind` changes; L, it implements `KernelOperation`; `KernelForms` runs it on the type an arm names; I, it asks nothing of the context; D, it depends on `Expansion` and on `KernelFormKind`, `KernelOperation`.
- Shape: 3 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**m26 `DefinitionDeclaring`** (request, `requests/modules/definition_declaring.rs`)

- Responsibility: Asks the context for definition declaring; answers `Result<TopLevelItem<C>, Diagnostic>`; handled by `TopLevelSelection`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: `TopLevelItem`. Used by: `ModuleBody`, `WrittenFormRegistration`.
- SOLID: S, asks the context for definition declaring; answers `Result<TopLevelItem<C>, Diagnostic>`; handled by `TopLevelSelection`; O, a new asker adds no edit here; its answer `Result<TopLevelItem<C>, Diagnostic>` changes only with what its handler returns; L, `TopLevelSelection` answers it in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `TopLevelItem`; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m26 `DoForm`** (form, `expression/kernel/do_form.rs`)

- Responsibility: Lowers `do` in expression position.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `BodyLowering`. Uses: `KernelFormKind`, `SplicedDo`. Used by: `KernelForms`.
- SOLID: S, lowers `do` in expression position; O, `KernelForms` reaches it through the arm `Expression(Control(Do))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression, in_body (splices a `do` that holds a definition through `SplicedDo`), at_top_level (splices its items); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `BodyLowering`; I, it names 1 request (`BodyLowering`); D, it depends on `KernelFormKind`, `SplicedDo`, `BodyLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression, in_body (splices a `do` that holds a definition through `SplicedDo`), at_top_level (splices its items).
- Takes: `lower_do` (1).

**m26 `FailedDefinitionBinding`** (request, `requests/failed/failed_definition_binding.rs`)

- Responsibility: Asks the context for failed definition binding; answers `Result<(), Diagnostic>`; handled by `FailureHandlers`.
- State: the form whose names it binds. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `HeadExpansionRun`, `WrittenFormRegistration`.
- SOLID: S, asks the context for failed definition binding; answers `Result<(), Diagnostic>`; handled by `FailureHandlers`; O, a new asker adds no edit here; its answer `Result<(), Diagnostic>` changes only with what its handler returns; L, `FailureHandlers` answers it by building `FailedDefiners` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m26 `HeadExpansion`** (request, `requests/macros/head_expansion.rs`)

- Responsibility: Asks the context for head expansion; answers `Result<Form, Diagnostic>`; handled by `MacroHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `BodyItemSelection`, `WrittenFormRegistration`.
- SOLID: S, asks the context for head expansion; answers `Result<Form, Diagnostic>`; handled by `MacroHandlers`; O, a new asker adds no edit here; its answer `Result<Form, Diagnostic>` changes only with what its handler returns; L, `MacroHandlers` answers it by building `HeadExpansionRun` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m26 `KernelForms`** (registry, `expansion/lowering/kernel_forms.rs`)

- Responsibility: The registry of kernel forms: one exhaustive match from `KernelForm` to the type of the form, one arm per variant, that runs a position's operation on that type.
- State: none. Injected: called by its handler.
- Asks: none. Uses: `BorrowForm`, `CollectionLowering`, `DerefForm`, `DeriveDefinition`, `DoForm`, `EnumDefinition`, `ExportDefinition`, `FieldAccessForm`, `FunctionForm`, `IfForm`, `ImplDefinition`, `InferForm`, `KernelOperation`, `Let`, `MacroForm`, `MatchForm`, `MismatchHelpForm`, `NewForm`, `QuoteForm`, `RecurForm`, `RowDefinition`, `RustLeafForm`, `RustTraitDefinition`, `RustTypeDefinition`, `StructDefinition`, `TextViewForm`, `TraitDefinition`, `TryForm`, `TypeSignature`, `UnmovedKernelForm`, `UseDefinition`, `ValueDefinition`. Used by: `BodyItemSelection`, `ExpressionSelection`, `TopLevelSelection`.
- SOLID: S, the registry of kernel forms: one exhaustive match from `KernelForm` to the type of the form, one arm per variant, that runs a position's operation on that type; O, a new case of `KernelForm` is one arm here, and the compiler rejects a variant with no arm (no `_` arm); L, the types its arms over `KernelForm` name stand behind the trait it calls; it is concrete over `Expansion`, and a form's test bypasses it with a fixture context; I, it asks nothing of the context; D, it depends on `Expansion` and on `BorrowForm`, `CollectionLowering`, `DerefForm`, `DeriveDefinition`, `DoForm`, `EnumDefinition`, `ExportDefinition`, `FieldAccessForm`, `FunctionForm`, `IfForm`, `ImplDefinition`, `InferForm`, `KernelOperation`, `Let`, `MacroForm`, `MatchForm`, `MismatchHelpForm`, `NewForm`, `QuoteForm`, `RecurForm`, `RowDefinition`, `RustLeafForm`, `RustTraitDefinition`, `RustTypeDefinition`, `StructDefinition`, `TextViewForm`, `TraitDefinition`, `TryForm`, `TypeSignature`, `UnmovedKernelForm`, `UseDefinition`, `ValueDefinition`.
- Shape: 0 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods). 29 arms, one per leaf variant of `KernelForm`; `Borrow(_)` and `Collection(_)` bind their inner kind, which the form reads from the shape. No `_` arm.

**m26 `KernelOperation`** (trait, `expansion/lowering/kernel_operation.rs`)

- Responsibility: One position's use of a kernel form: `KernelForms` runs it on the type its arm names.
- State: none. Injected: its constructor.
- Bounds: none. Uses: none. Used by: `AtTopLevel`, `InBody`, `InExpression`, `KernelForms`.
- SOLID: S, one position's use of a kernel form: `KernelForms` runs it on the type its arm names; O, a new implementor adds no edit here; 4 types implement or name it; L, `InExpression`, `InBody` and `AtTopLevel` implement it; `KernelForms` runs any of them; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m26 `SplicedDo`** (form, `expression/kernel/spliced_do.rs`)

- Responsibility: Splices a `do` into the body around it.
- State: the shape. Injected: `new(shape)`.
- Bounds: `BodyLowering`. Uses: none. Used by: `DoForm`.
- SOLID: S, splices a `do` into the body around it; O, a new need is one more bound beside `BodyLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BodyLowering`; I, it names 1 request (`BodyLowering`); D, it depends on `BodyLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Called by the `in_body` of `DoForm`.
- Takes: `lower_spliced_do` (1).

**m26 `TopLevelSelection`** (registry, `expansion/lowering/top_level_selection.rs`)

- Responsibility: Handles `DefinitionDeclaring`: runs `KernelForms` with `AtTopLevel` for a kernel head and answers `NotADefinition` for any other form.
- State: none. Injected: its requests.
- Asks: none. Uses: `KernelForms`, `AtTopLevel`, `TopLevelItem`, `WrittenDefinition`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (2 bounds).
- SOLID: S, handles `DefinitionDeclaring`: runs `KernelForms` with `AtTopLevel` for a kernel head and answers `NotADefinition` for any other form; O, a new case of the classified head is one arm here, and the compiler rejects a variant with no arm (no `_` arm); L, the types its arms over the classified head name stand behind the trait it calls; it is concrete over `Expansion`, and a form's test bypasses it with a fixture context; I, it asks nothing of the context; D, it depends on `Expansion` and on `KernelForms`, `AtTopLevel`, `TopLevelItem`, `WrittenDefinition`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m26 `UnmovedKernelForm`** (temporary, `expression.rs`)

- Responsibility: During the migration only: stands in the arms of `KernelForms` whose form has not moved, and forwards each position to the `Expander` method that still lowers it.
- State: none. Injected: its constructor.
- Asks: none. Uses: none. Used by: `KernelForms`.
- SOLID: S, during the migration only: stands in the arms of `KernelForms` whose form has not moved, and forwards each position to the `Expander` method that still lowers it; O, removed when the last form it stands for moves; L, it implements `KernelFormKind<Expansion>` with every method forwarding to `Expander`; I, it asks nothing of the context; D, it depends on `Expansion` and on nothing else.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m26 `WrittenFormRegistration`** (form, `module_body/written_form_registration.rs`)

- Responsibility: Registers one written top-level form: expands its head, declares a definition, splices a `do`, leaves out an evaluated expression, binds a failed definer's names.
- State: use_sites: &mut DefinitionContext, spliced: SplicedForms, declared: Vec<Box<dyn DeclaredDefinition<C>>>. Injected: `new(use_sites)`, by `ModuleBody`.
- Bounds: `DefinitionDeclaring`, `FailedDefinitionBinding`, `HeadExpansion`, `NameResolution`, `OriginLookup`, `Source<EvaluatedForms>`, `Source<ProblemReport>`. Uses: `FailedMacroUse`, `FormPlacementProblems`, `WrittenDefinition`. Used by: `ModuleBody`.
- SOLID: S, registers one written top-level form: expands its head, declares a definition, splices a `do`, leaves out an evaluated expression, binds a failed definer's names; O, a new need is one more bound beside `DefinitionDeclaring`, `FailedDefinitionBinding`, `HeadExpansion`, `NameResolution`, `OriginLookup`, `Source<EvaluatedForms>`, `Source<ProblemReport>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `DefinitionDeclaring`, `FailedDefinitionBinding`, `HeadExpansion`, `NameResolution`, `OriginLookup`, `Source<EvaluatedForms>`, `Source<ProblemReport>`; I, it names 7 requests (`DefinitionDeclaring`, `FailedDefinitionBinding`, `HeadExpansion`, `NameResolution`, `OriginLookup`, `Source<EvaluatedForms>`, `Source<ProblemReport>`); D, it depends on `FailedMacroUse`, `FormPlacementProblems`, `WrittenDefinition`, `DefinitionDeclaring`, `FailedDefinitionBinding`, `HeadExpansion`, `NameResolution`, `OriginLookup`, `Source<EvaluatedForms>`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 7 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `register_written_form` (1), `report_misplaced_expressions` (1), `register_spliced_forms` (1), `register_spliced_form` (1), `register_top_level` (2), `definition_head` (1).

**m27 `ModuleBody`** (form, `module_body.rs`)

- Responsibility: Runs a module body's two passes: registers each source form under its budget, then lowers the declared definitions round by round.
- State: module: ModuleId, use_sites: DefinitionContext, declared: SourcedItems<Box<dyn DeclaredDefinition<C>>>. Injected: `new(module)`.
- Bounds: `DefinitionDeclaring`, `SourceFormScope`, `Source<RecordedInputs>`. Uses: `LoweringRound`, `SourceFormScope`, `WrittenFormRegistration`. Used by: `ModuleBodyExpansion`.
- SOLID: S, runs a module body's two passes: registers each source form under its budget, then lowers the declared definitions round by round; O, a new need is one more bound beside `DefinitionDeclaring`, `SourceFormScope`, `Source<RecordedInputs>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `DefinitionDeclaring`, `SourceFormScope`, `Source<RecordedInputs>`; I, it names 3 requests (`DefinitionDeclaring`, `SourceFormScope`, `Source<RecordedInputs>`); D, it depends on `LoweringRound`, `SourceFormScope`, `WrittenFormRegistration`, `DefinitionDeclaring`, `SourceFormScope`, `Source<RecordedInputs>`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 6 inherent methods, 0 trait methods (3 non-private counting trait methods).
- Takes: `lower_pending_group` (3), `lower_source_run` (1), `register_definitions` (1), `register_source_form` (1).

**m28 `DocumentedTermChecking`** (request, `requests/compile_time/documented_term_checking.rs`)

- Responsibility: Asks the context for documented term checking; answers `()`; handled by `CompileTimeHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `ModuleBodyExpansion`, `SessionEntries`.
- SOLID: S, asks the context for documented term checking; answers `()`; handled by `CompileTimeHandlers`; O, a new asker adds no edit here; its answer `()` changes only with what its handler returns; L, `CompileTimeHandlers` answers it by building `DocumentedTermCheck` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m28 `ModuleBodyExpansion`** (form, `module_body/module_body_expansion.rs`)

- Responsibility: Expands one module body within its module: both passes, then the pending macros, answering macros and documented terms.
- State: the module. Injected: `new(module)`.
- Bounds: `Current`, `DocumentedTermChecking`, `ExpansionContext`, `MacroAnswer`, `NameResolution`, `PendingMacroCompilation`, `Source<AnsweringMacros>`, `Source<BindingArena>`, `Source<ExpandedModules>`, `Source<MacroTable>`, `Source<ModuleRegistry>`, `Source<SourceFiles>`. Uses: `ModuleBody`. Used by: `ModuleHandlers`.
- SOLID: S, expands one module body within its module: both passes, then the pending macros, answering macros and documented terms; O, a new need is one more bound beside `Current`, `DocumentedTermChecking`, `ExpansionContext`, `PendingMacroCompilation`, `Source<AnsweringMacros>`, `Source<ExpandedModules>`, `Source<MacroTable>`, `Source<ModuleRegistry>`, `Source<SourceFiles>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Current`, `DocumentedTermChecking`, `ExpansionContext`, `PendingMacroCompilation`, `Source<AnsweringMacros>`, `Source<ExpandedModules>`, `Source<MacroTable>`, `Source<ModuleRegistry>`, `Source<SourceFiles>`; I, it names 9 requests (`Current`, `DocumentedTermChecking`, `ExpansionContext`, `PendingMacroCompilation`, `Source<AnsweringMacros>`, `Source<ExpandedModules>`, `Source<MacroTable>`, `Source<ModuleRegistry>`, `Source<SourceFiles>`); D, it depends on `ModuleBody`, `Current`, `DocumentedTermChecking`, `ExpansionContext`, `PendingMacroCompilation`, `Source<AnsweringMacros>`, `Source<ExpandedModules>`, `Source<MacroTable>`, `Source<ModuleRegistry>`, `Source<SourceFiles>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). The request `ModuleBodies` builds it; `SourceModuleLoad` calls it.
- Takes: `expand_module_body` (1), `record_answering_macros` (1), which takes the module's rows from `AnsweringMacros` and asks `MacroAnswer` for each in place of today's `answered_function`.

**m28 `ModuleBodyRequest`** (request, `requests/modules/module_body_request.rs`)

- Responsibility: Asks the context for module body request; answers `()`; handled by `ModuleHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `SourceModuleLoad`.
- SOLID: S, asks the context for module body request; answers `()`; handled by `ModuleHandlers`; O, a new asker adds no edit here; its answer `()` changes only with what its handler returns; L, `ModuleHandlers` answers it by building `ModuleBodyExpansion` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**m28 `ModuleHandlers`** (handlers, `expansion/runs/module_handlers.rs`)

- Responsibility: Handles the module requests: loading a module by path or from sources, importing names, expanding a module body; on the first load of the prelude path it hands the saved prelude to `PreludeInstall`.
- State: none. Injected: its requests.
- Asks: none. Uses: `ModuleLoad`, `SourceModuleLoad`, `Import`, `ModuleBodyExpansion`, `PreludeInstall`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (18 bounds).
- SOLID: S, handles the module requests: loading a module by path or from sources, importing names, expanding a module body; on the first load of the prelude path it hands the saved prelude to `PreludeInstall`; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `ModuleLoading`, `SourceModuleLoading`, `Importing`, `ModuleBodyRequest`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `ModuleLoad`, `SourceModuleLoad`, `Import`, `ModuleBodyExpansion`, `PreludeInstall`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**m28 `PendingMacroCompilation`** (request, `requests/macros/pending_macro_compilation.rs`)

- Responsibility: Asks the context for pending macro compilation; answers `Result<(), Diagnostic>`; handled by `MacroHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `MacroClosureLookup`, `ModuleBodyExpansion`.
- SOLID: S, asks the context for pending macro compilation; answers `Result<(), Diagnostic>`; handled by `MacroHandlers`; O, a new asker adds no edit here; its answer `Result<(), Diagnostic>` changes only with what its handler returns; L, `MacroHandlers` answers it by building `MacroCompilation` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**n01 `DeclaredNames`** (owner, `state/failed/declared_names.rs`)

- Responsibility: Keeps the names macro code declared with `declare-definition`, with the introduction scope of the call.
- State: names: Vec<DeclaredName>. Injected: default.
- Bounds: none. Uses: none. Used by: `DocumentedTermCheck`, `FailedBodyDefinitions`, `FailedDefiners`, `FailedDefinitions`, `TrialExpansionRun`.
- SOLID: S, keeps the names macro code declared with `declare-definition`, with the introduction scope of the call; O, a new question about its state is a method here (6 of 7 non-private today); past 7 it splits; L, `FailedDefinitions` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 6 inherent methods, 0 trait methods (6 non-private counting trait methods). Methods: `declare`, `mark`, `truncate`, `drain_since`, `value_names`.
- Takes: `declared_value_names` (1).

**n02 `FailedBodyBinding`** (request, `requests/failed/failed_body_binding.rs`)

- Responsibility: Asks the context for failed body binding; answers `Vec<BodyItem>`; handled by `FailureHandlers`.
- State: the form whose names it binds. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `Body`, `BodyItemSelection`.
- SOLID: S, asks the context for failed body binding; answers `Vec<BodyItem>`; handled by `FailureHandlers`; O, a new asker adds no edit here; its answer `Vec<BodyItem>` changes only with what its handler returns; L, `FailureHandlers` answers it by building `FailedBodyDefinitions` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**n02 `FailedBodyDefinitions`** (form, `failed/failed_body_definitions.rs`)

- Responsibility: Binds the names a failing body-level definer declared, and forgets them when the body ends.
- State: the body's scope. Injected: `new(scope)`.
- Bounds: `BinderLowering`, `ImportBinding`, `NameDefinition`, `Source<DeclaredNames>`, `Source<Scopes>`. Uses: `WrittenBinder`. Used by: `FailureHandlers`.
- SOLID: S, binds the names a failing body-level definer declared, and forgets them when the body ends; O, a new need is one more bound beside `BinderLowering`, `ImportBinding`, `NameDefinition`, `Source<DeclaredNames>`, `Source<Scopes>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BinderLowering`, `ImportBinding`, `NameDefinition`, `Source<DeclaredNames>`, `Source<Scopes>`; I, it names 6 requests (`BinderLowering`, `ImportBinding`, `NameDefinition`, `Source<DeclaredNames>`, `Source<Scopes>`); D, it depends on `WrittenBinder`, `BinderLowering`, `ImportBinding`, `NameDefinition`, `Source<DeclaredNames>`, `Source<Scopes>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (3 non-private counting trait methods).
- Takes: `bind_failed_body_names` (1), `bind_failed_body_name` (1), `bind_rejected_definitions` (1), `bind_failed_body_values` (2).

**n02 `FailedDefiners`** (form, `failed/failed_definers.rs`)

- Responsibility: Applies a definer macro and, when it fails, binds the names it would have defined.
- State: the definer's binding and call form. Injected: `new(binding, form)`.
- Bounds: `Current`, `MacroApplication`, `NameDefinition`, `NameResolution`, `Source<DeclaredNames>`. Uses: none. Used by: `FailureHandlers`.
- SOLID: S, applies a definer macro and, when it fails, binds the names it would have defined; O, a new need is one more bound beside `Current`, `MacroApplication`, `NameDefinition`, `NameResolution`, `Source<DeclaredNames>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Current`, `MacroApplication`, `NameDefinition`, `NameResolution`, `Source<DeclaredNames>`; I, it names 5 requests (`Current`, `MacroApplication`, `NameDefinition`, `NameResolution`, `Source<DeclaredNames>`); D, it depends on `Current`, `MacroApplication`, `NameDefinition`, `NameResolution`, `Source<DeclaredNames>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (3 non-private counting trait methods). `bind_failed_name` (4 arguments) takes the `NameDeclaration` value.
- Takes: `apply_definer` (1), `bind_failed_call_names` (1), `is_unbound_name` (1), `bind_failed_names` (1), `bind_failed_name` (2), `failed_kind` (1).

**n02 `FailureHandlers`** (handlers, `expansion/runs/failure_handlers.rs`)

- Responsibility: Handles the requests that bind the names of a failed definition or a failed body item: each builds the form and runs it with the context.
- State: none. Injected: its requests.
- Asks: none. Uses: `FailedDefiners`, `FailedBodyDefinitions`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (4 bounds).
- SOLID: S, handles the requests that bind the names of a failed definition or a failed body item: each builds the form and runs it with the context; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `FailedBodyBinding`, `FailedDefinitionBinding`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `FailedDefiners`, `FailedBodyDefinitions`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**n02 `MacroApplication`** (request, `requests/macros/macro_application.rs`)

- Responsibility: Asks the context for macro application; answers `Result<Form, Diagnostic>`; handled by `MacroHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `Call`, `FailedDefiners`, `HeadExpansionRun`, `MacroValue`.
- SOLID: S, asks the context for macro application; answers `Result<Form, Diagnostic>`; handled by `MacroHandlers`; O, a new asker adds no edit here; its answer `Result<Form, Diagnostic>` changes only with what its handler returns; L, `MacroHandlers` answers it by building `MacroApplicationRun` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**n03 `AnsweringMacroSearch`** (form, `macros/answering_macro_search.rs`)

- Responsibility: Finds the macro that answers for a function or global a definer produced.
- State: module and name. Injected: `new(module, name)`.
- Bounds: `NameResolution`, `Source<AnsweringMacros>`, `Source<MacroTable>`, `TrialExpansion`. Uses: none. Used by: `MacroHandlers`.
- SOLID: S, finds the macro that answers for a function or global a definer produced; O, a new need is one more bound beside `NameResolution`, `Source<AnsweringMacros>`, `Source<MacroTable>`, `TrialExpansion`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `Source<AnsweringMacros>`, `Source<MacroTable>`, `TrialExpansion`; I, it names 4 requests (`NameResolution`, `Source<AnsweringMacros>`, `Source<MacroTable>`, `TrialExpansion`); D, it depends on `NameResolution`, `Source<AnsweringMacros>`, `Source<MacroTable>`, `TrialExpansion`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `answered_global` (1), `answered_function` (2).

**n03 `MacroHandlers`** (handlers, `expansion/runs/macro_handlers.rs`)

- Responsibility: Handles the macro step's requests: each builds the run, search or compilation it names and runs it with the context.
- State: none. Injected: its requests.
- Asks: none. Uses: `MacroApplicationRun`, `HeadExpansionRun`, `TrialExpansionRun`, `AnsweringMacroSearch`, `MacroClosureLookup`, `MacroCompilation`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (16 bounds).
- SOLID: S, handles the macro step's requests: each builds the run, search or compilation it names and runs it with the context; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `MacroApplication`, `ExpansionLowering`, `HeadExpansion`, `TrialExpansion`, `MacroAnswer`, `MacroClosureRequest`, `PendingMacroCompilation`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `MacroApplicationRun`, `HeadExpansionRun`, `TrialExpansionRun`, `AnsweringMacroSearch`, `MacroClosureLookup`, `MacroCompilation`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**n03 `TrialExpansion`** (request, `requests/macros/trial_expansion.rs`)

- Responsibility: Asks the context for trial expansion; answers `Result<Form, Diagnostic>`; handled by `MacroHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `AnsweringMacroSearch`, `ExpansionCallbacksFacet`, `MacroApplicationRun`, `MacroAsFunction`.
- SOLID: S, asks the context for trial expansion; answers `Result<Form, Diagnostic>`; handled by `MacroHandlers`; O, a new asker adds no edit here; its answer `Result<Form, Diagnostic>` changes only with what its handler returns; L, `MacroHandlers` answers it by building `TrialExpansionRun` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**n04 `DefiningCall`** (view, `views/facets/defining_call.rs`)

- Responsibility: Answers the macro call that defined a binding, as written.
- State: bindings: Bindings<'a>, origins: OriginQueries<'a>, sources: &SourceMap. Injected: built by `DefinitionQueriesFacet`.
- Bounds: none. Uses: `Bindings`, `OriginQueries`. Used by: `DefinitionQueriesFacet`.
- SOLID: S, answers the macro call that defined a binding, as written; O, a question over its 3 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `DefinitionQueriesFacet`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`, `OriginQueries`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `defining_call` (2), `module_level_name` (1), `written_form` (1).

**n04 `DefinitionScopes`** (view, `views/facets/definition_scopes.rs`)

- Responsibility: Answers the scopes a definition's module gives names, for symbols macro code builds.
- State: registry: &ModuleRegistry, bindings: Bindings<'a>. Injected: built by `DefinitionQueriesFacet`.
- Bounds: none. Uses: `Bindings`. Used by: `DefinitionQueriesFacet`.
- SOLID: S, answers the scopes a definition's module gives names, for symbols macro code builds; O, a question over its 2 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `DefinitionQueriesFacet`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `definition_scopes` (2), `prelude_scopes` (1).

**n04 `TermLookup`** (view, `views/names/term_lookup.rs`)

- Responsibility: Finds the binding a symbol names, in either namespace, for macro code and for a session's queries.
- State: bindings: Bindings<'a>, unbound: UnboundName<'a>. Injected: built by `DefinitionQueriesFacet` and by `SessionReading`.
- Bounds: none. Uses: `Bindings`, `UnboundName`. Used by: `DefinitionQueriesFacet`, `SessionReading`.
- SOLID: S, finds the binding a symbol names, in either namespace, for macro code and for a session's queries; O, a question over its 2 fields is a method here (3 of 7 non-private); one over other fields is a new view; L, built by `DefinitionQueriesFacet` and by `SessionReading`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`, `UnboundName`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (3 non-private counting trait methods).
- Takes: `bound_term` (2), `term_binding` (2), `namespace_binding` (5).

**n04 `WrittenModulePath`** (view, `views/facets/written_module_path.rs`)

- Responsibility: Finds the module record a path written in macro code names and notes the read.
- State: registry, text_modules, scopes. Injected: built by `ModuleQueries`.
- Bounds: none. Uses: `ModuleProblems`. Used by: `ModuleQueriesFacet`.
- SOLID: S, finds the module record a path written in macro code names and notes the read; O, a question over its 3 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `ModuleQueries`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `ModuleProblems`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `read_module_by_path` (3).

**t01 `FunctionType`** (form, `types/function_type.rs`)

- Responsibility: Lowers `(fn (params) result)` as a type.
- State: the shape. Injected: `new(shape)`.
- Bounds: `TypeLowering`. Uses: `WrittenTypeProblems`. Used by: `TypeSelection`.
- SOLID: S, lowers `(fn (params) result)` as a type; O, a new need is one more bound beside `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `TypeLowering`; I, it names 1 request (`TypeLowering`); D, it depends on `WrittenTypeProblems`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_function_type` (1).

**t01 `KernelApplication`** (form, `types/kernel_application.rs`)

- Responsibility: Lowers a kernel type applied to arguments, such as `(Vec T)`.
- State: unchanged. Injected: unchanged.
- Bounds: `TypeLowering`. Uses: none. Used by: `TypeApplication`.
- SOLID: S, lowers a kernel type applied to arguments, such as `(Vec T)`; O, a new need is one more bound beside `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `TypeLowering`; I, it names 1 request (`TypeLowering`); D, it depends on `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods). Holds `&mut Expander` today; becomes generic over `C`. Today it holds `&mut Expander` as a field; that field goes, and each method takes the context instead.

**t01 `NamedType`** (form, `types/named_type.rs`)

- Responsibility: Lowers a type name to the type it binds.
- State: the symbol. Injected: `new(symbol)`.
- Bounds: `NameResolution`. Uses: `WrittenTypeProblems`. Used by: `TypeSelection`.
- SOLID: S, lowers a type name to the type it binds; O, a new need is one more bound beside `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`; I, it names 1 request (`NameResolution`); D, it depends on `WrittenTypeProblems`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_type_name` (1), `lower_type_binding` (1), `named_type_binding` (1).

**t01 `ReferenceType`** (form, `types/reference_type.rs`)

- Responsibility: Lowers a reference type.
- State: the shape. Injected: `new(shape)`.
- Bounds: `NameResolution`, `TypeLowering`. Uses: `WrittenTypeProblems`. Used by: `TypeSelection`.
- SOLID: S, lowers a reference type; O, a new need is one more bound beside `NameResolution`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `TypeLowering`; I, it names 2 requests (`NameResolution`, `TypeLowering`); D, it depends on `WrittenTypeProblems`, `NameResolution`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_reference_type` (1).

**t01 `TypeApplication`** (form, `types/type_application.rs`)

- Responsibility: Lowers an applied type constructor.
- State: the shape. Injected: `new(shape)`.
- Bounds: `NameResolution`, `TypeLowering`. Uses: `KernelApplication`, `WrittenTypeProblems`. Used by: `TypeSelection`.
- SOLID: S, lowers an applied type constructor; O, a new need is one more bound beside `NameResolution`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `TypeLowering`; I, it names 2 requests (`NameResolution`, `TypeLowering`); D, it depends on `KernelApplication`, `WrittenTypeProblems`, `NameResolution`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_type_application` (1), `type_constructor` (1), `lower_named_application` (1).

**t01 `WhereType`** (form, `types/where_type.rs`)

- Responsibility: Lowers `where` bounds on a type.
- State: the shape. Injected: `new(shape)`.
- Bounds: `TypeLowering`, `TypeParameterLowering`. Uses: `WrittenTypeProblems`. Used by: `TypeSelection`.
- SOLID: S, lowers `where` bounds on a type; O, a new need is one more bound beside `TypeLowering`, `TypeParameterLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `TypeLowering`, `TypeParameterLowering`; I, it names 2 requests (`TypeLowering`, `TypeParameterLowering`); D, it depends on `WrittenTypeProblems`, `TypeLowering`, `TypeParameterLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_where` (1).

**t01 `WithType`** (form, `types/with_type.rs`)

- Responsibility: Lowers `with` associated types.
- State: the shape. Injected: `new(shape)`.
- Bounds: `TypeLowering`. Uses: `WrittenTypeProblems`. Used by: `TypeSelection`.
- SOLID: S, lowers `with` associated types; O, a new need is one more bound beside `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `TypeLowering`; I, it names 1 request (`TypeLowering`); D, it depends on `WrittenTypeProblems`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_with_type` (1).

**t02 `LoweringHandlers`** (handlers, `expansion/lowering/lowering_handlers.rs`)

- Responsibility: Handles the lowering requests that build one form and lower it: a binder, a body, a bound, a definition head, an implementor, a lambda, type parameters.
- State: none. Injected: its requests.
- Asks: none. Uses: `WrittenBinder`, `Body`, `BoundSelection`, `HeadForm`, `RustTraitImplementor`, `FunctionForm`, `TypeParameters`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (27 bounds).
- SOLID: S, handles the lowering requests that build one form and lower it: a binder, a body, a bound, a definition head, an implementor, a lambda, type parameters; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `BinderLowering`, `BodyLowering`, `BoundLowering`, `HeadLowering`, `ImplementorLowering`, `LambdaLowering`, `TypeParameterLowering`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `WrittenBinder`, `Body`, `BoundSelection`, `HeadForm`, `RustTraitImplementor`, `FunctionForm`, `TypeParameters`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**t02 `RustTraitImplementor`** (form, `types/rust_trait_implementor.rs`)

- Responsibility: Lowers an implementor entry of a `rust-trait`.
- State: the entry. Injected: `new(entry)`.
- Bounds: `NameResolution`, `TypeLowering`, `TypeParameterLowering`. Uses: `DefinitionHead`, `WrittenTypeProblems`. Used by: `LoweringHandlers`, `TypeSelection`.
- SOLID: S, lowers an implementor entry of a `rust-trait`; O, a new need is one more bound beside `NameResolution`, `TypeLowering`, `TypeParameterLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `TypeLowering`, `TypeParameterLowering`; I, it names 3 requests (`NameResolution`, `TypeLowering`, `TypeParameterLowering`); D, it depends on `DefinitionHead`, `WrittenTypeProblems`, `NameResolution`, `TypeLowering`, `TypeParameterLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 5 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_rust_trait_implementor` (1), `lower_valued_implementor` (1), `lower_associated_value` (1), `malformed_associated_value` (2).

**t03 `BoundSelection`** (form, `types/bound_selection.rs`)

- Responsibility: Lowers a written bound: a trait, a numeric bound or a field bound.
- State: the form. Injected: `new(form)`.
- Bounds: `NameResolution`, `Source<ModuleRegistry>`, `TypeLowering`. Uses: `FieldBoundForm`. Used by: `LoweringHandlers`, `TypeSelection`.
- SOLID: S, lowers a written bound: a trait, a numeric bound or a field bound; O, a new need is one more bound beside `NameResolution`, `Source<ModuleRegistry>`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `Source<ModuleRegistry>`, `TypeLowering`; I, it names 3 requests (`NameResolution`, `Source<ModuleRegistry>`, `TypeLowering`); D, it depends on `FieldBoundForm`, `NameResolution`, `Source<ModuleRegistry>`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_bound` (5).

**t03 `FieldBoundForm`** (form, `types/field_bound_form.rs`)

- Responsibility: Lowers a field bound, such as `(has-field name T)`, in a type position.
- State: unchanged. Injected: unchanged.
- Bounds: `NameResolution`, `TypeLowering`. Uses: none. Used by: `BoundSelection`.
- SOLID: S, lowers a field bound, such as `(has-field name T)`, in a type position; O, a new need is one more bound beside `NameResolution`, `TypeLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `TypeLowering`; I, it names 2 requests (`NameResolution`, `TypeLowering`); D, it depends on `NameResolution`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Holds `&mut Expander` today; becomes generic over `C`. Today it holds `&mut Expander` as a field; that field goes, and each method takes the context instead.

**t03 `TypeParameters`** (form, `types/type_parameters.rs`)

- Responsibility: Lowers a parameter list in a fresh scope, defining each type variable.
- State: the forms. Injected: `new(forms)`.
- Bounds: `Source<Scopes>`. Uses: `WrittenTypeBinder`, `WrittenTypeProblems`. Used by: `LoweringHandlers`, `TypeSelection`.
- SOLID: S, lowers a parameter list in a fresh scope, defining each type variable; O, a new need is one more bound beside `Source<Scopes>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Source<Scopes>`; I, it names 1 request (`Source<Scopes>`); D, it depends on `WrittenTypeBinder`, `WrittenTypeProblems`, `Source<Scopes>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_parameters` (2), `lower_parameterized` (2).

**t03 `TypeSelection`** (registry, `expansion/lowering/type_selection.rs`)

- Responsibility: Handles `TypeLowering`: one exhaustive match from a written type's head to its type form.
- State: none. Injected: its requests.
- Asks: none. Uses: `BoundSelection`, `FunctionType`, `NamedType`, `ReferenceType`, `RustTraitImplementor`, `TypeApplication`, `WrittenTypeBinder`, `TypeParameters`, `WhereType`, `WithType`, `WrittenTypeProblems`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (21 bounds).
- SOLID: S, handles `TypeLowering`: one exhaustive match from a written type's head to its type form; O, a new case of the written type's head is one arm here, and the compiler rejects a variant with no arm (no `_` arm); L, the types its arms over the written type's head name stand behind the trait it calls; it is concrete over `Expansion`, and a form's test bypasses it with a fixture context; I, it asks nothing of the context; D, it depends on `Expansion` and on `BoundSelection`, `FunctionType`, `NamedType`, `ReferenceType`, `RustTraitImplementor`, `TypeApplication`, `WrittenTypeBinder`, `TypeParameters`, `WhereType`, `WithType`, `WrittenTypeProblems`.
- Shape: 0 fields, 2 inherent methods, 0 trait methods (1 non-private counting trait methods).
- Takes: `lower_type` (29).

**r01 `RustLeafClauses`** (form, `rust/rust_leaf_clauses.rs`)

- Responsibility: Reads a `rust` leaf's template and clauses and checks the placeholders against the written types.
- State: the clauses being lowered. Injected: built by `RustLeafForm`.
- Bounds: `TypeLowering`, `NameResolution`, `Source<ExpandedModules>`. Uses: `RustTemplateProblems`, `TypePlaceholderProblems`, `TypePlaceholders`. Used by: `RustLeafForm`.
- SOLID: S, reads a `rust` leaf's template and clauses and checks the placeholders against the written types; O, a new need is one more bound beside `TypeLowering`, `NameResolution`, `Source<ExpandedModules>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `TypeLowering`, `NameResolution`, `Source<ExpandedModules>`; I, it names 3 requests (`TypeLowering`, `NameResolution`, `Source<ExpandedModules>`); D, it depends on `RustTemplateProblems`, `TypePlaceholderProblems`, `TypePlaceholders`, `TypeLowering`, `NameResolution`, `Source<ExpandedModules>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 5 inherent methods, 0 trait methods (3 non-private counting trait methods).
- Takes: `lower_rust_clauses` (1), `clause_pair` (1), `lower_rust_clause` (1), `parse_rust_template` (2), `check_template_type_placeholders` (2), `where_binders` (2).

**p01 `FieldKeyword`** (value, `views/names/field_keyword.rs`)

- Responsibility: A written `:name`: its label, its arity, the read it lowers to; refuses it as a binder.
- State: the symbol. Injected: `of(form)`.
- Bounds: none. Uses: `FieldKeywordProblems`. Used by: `FieldKeywordCall`, `FieldReader`, `NameDefiner`, `NewForm`, `PatternArguments`, `VariantCall`.
- SOLID: S, a written `:name`: its label, its arity, the read it lowers to; refuses it as a binder; O, a new case of what it describes is a variant or a field; `FieldKeywordCall`, `FieldReader` read it by name, so they change only for that case; L, plain data that `FieldKeywordCall`, `FieldReader`, `NameDefiner` hold by its concrete type; I, it names no request; D, it depends on `FieldKeywordProblems`; never on `Expansion` or `Expander`.
- Shape: 1 field, 6 inherent methods, 0 trait methods (6 non-private counting trait methods).
- Takes: `reject_keyword_binder` (1), `written_field_keyword` (2), `field_keyword_arity` (1), `keyword_label` (5), `field_read` (2).

**p01 `NamePattern`** (form, `pattern/name_pattern.rs`)

- Responsibility: Lowers a symbol pattern: a constant, a variant without payload, or a new local.
- State: the symbol. Injected: `new(symbol)`.
- Bounds: `NameDefinition`, `NameResolution`. Uses: `WrittenTypeProblems`. Used by: `PatternSelection`.
- SOLID: S, lowers a symbol pattern: a constant, a variant without payload, or a new local; O, a new need is one more bound beside `NameDefinition`, `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameDefinition`, `NameResolution`; I, it names 2 requests (`NameDefinition`, `NameResolution`); D, it depends on `WrittenTypeProblems`, `NameDefinition`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_symbol_pattern` (1), `named_symbol_pattern` (1).

**p01 `PatternHead`** (value, `views/heads/pattern_head.rs`)

- Responsibility: What a pattern's head names: a variant or a struct.
- State: the binding. Injected: `of(symbol, resolver)`; takes the `NameResolver` its user asked for.
- Bounds: none. Uses: `NameResolver`. Used by: `NameComparisonFacet`, `PatternSelection`.
- SOLID: S, what a pattern's head names: a variant or a struct; O, a new case of what it describes is a variant or a field; `NameComparisonFacet`, `PatternSelection` read it by name, so they change only for that case; L, plain data that `NameComparisonFacet`, `PatternSelection` hold by its concrete type; I, it names no request; D, it depends on `NameResolver`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (4 non-private counting trait methods).
- Takes: `resolve_pattern_head_use` (1), `variant_pattern_head` (2), `struct_pattern_head` (2).

**p02 `PatternArguments`** (form, `pattern/pattern_arguments.rs`)

- Responsibility: Lowers a pattern's arguments, positional or labeled.
- State: the forms. Injected: `new(forms)`.
- Bounds: `PatternLowering`. Uses: `FieldKeyword`. Used by: `PatternSelection`, `StructPattern`, `VariantPattern`.
- SOLID: S, lowers a pattern's arguments, positional or labeled; O, a new need is one more bound beside `PatternLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `PatternLowering`; I, it names 1 request (`PatternLowering`); D, it depends on `FieldKeyword`, `PatternLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_pattern_arguments` (3), `lower_labeled_part` (1).

**p02 `PatternLowering`** (request, `requests/lowering/pattern_lowering.rs`)

- Responsibility: Asks the context for pattern lowering; answers `Result<Pattern, Diagnostic>`; handled by `PatternSelection`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `MatchForm`, `PatternArguments`.
- SOLID: S, asks the context for pattern lowering; answers `Result<Pattern, Diagnostic>`; handled by `PatternSelection`; O, a new asker adds no edit here; its answer `Result<Pattern, Diagnostic>` changes only with what its handler returns; L, `PatternSelection` answers it by building `PatternSelection` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**p02 `PatternSelection`** (registry, `expansion/lowering/pattern_selection.rs`)

- Responsibility: Handles `PatternLowering`: one exhaustive match from a pattern's head to its pattern form.
- State: none. Injected: its requests.
- Asks: none. Uses: `NamePattern`, `PatternArguments`, `PatternHead`, `StructPattern`, `VariantPattern`, `WrittenTypeProblems`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (2 bounds).
- SOLID: S, handles `PatternLowering`: one exhaustive match from a pattern's head to its pattern form; O, a new case of the pattern's head is one arm here, and the compiler rejects a variant with no arm (no `_` arm); L, the types its arms over the pattern's head name stand behind the trait it calls; it is concrete over `Expansion`, and a form's test bypasses it with a fixture context; I, it asks nothing of the context; D, it depends on `Expansion` and on `NamePattern`, `PatternArguments`, `PatternHead`, `StructPattern`, `VariantPattern`, `WrittenTypeProblems`.
- Shape: 0 fields, 2 inherent methods, 0 trait methods (1 non-private counting trait methods).
- Takes: `lower_pattern` (3), `lower_list_pattern` (1).

**p02 `StructPattern`** (form, `pattern/struct_pattern.rs`)

- Responsibility: Lowers a struct pattern.
- State: binding and shape. Injected: `new(binding, shape)`.
- Bounds: none. Uses: `PatternArguments`. Used by: `PatternSelection`.
- SOLID: S, lowers a struct pattern; O, a new need is one more bound beside none; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only none; I, it names no request; D, it depends on `PatternArguments`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `struct_pattern` (1).

**p02 `VariantPattern`** (form, `pattern/variant_pattern.rs`)

- Responsibility: Lowers a variant pattern, long or short.
- State: binding and shape. Injected: `new(binding, shape)`.
- Bounds: `NameResolution`. Uses: `PatternArguments`, `WrittenTypeProblems`. Used by: `PatternSelection`.
- SOLID: S, lowers a variant pattern, long or short; O, a new need is one more bound beside `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`; I, it names 1 request (`NameResolution`); D, it depends on `PatternArguments`, `WrittenTypeProblems`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `variant_pattern` (1), `short_variant_pattern` (1).

**e01 `RecoveredErrors`** (existing, `state/reports/recovered_errors.rs`)

- Responsibility: Keeps the errors a recovered form raised and settles them since a mark.
- State: unchanged. Injected: unchanged.
- Bounds: none. Uses: `Placeholder`. Used by: `ExpressionSelection`, `Reports`.
- SOLID: S, keeps the errors a recovered form raised and settles them since a mark; O, unchanged by this plan beyond its move to `state/reports/recovered_errors.rs`; it changes only when what it holds changes; L, no trait; `DiagnosticHandOver`, `ExpressionSelection`, `Reports` use it by its concrete type; I, it names no request; D, it depends on `Placeholder`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). Takes `recover` as `recover(diagnostic, phase, span)`: keep a recovered error, refusing at compile-time phase, and give the placeholder.
- Takes: `recover` (3).

**e02 `BorrowForm`** (form, `expression/kernel/borrow_form.rs`)

- Responsibility: Lowers `ref` and `mut-ref`.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `ExpressionLowering`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `ref` and `mut-ref`; O, `KernelForms` reaches it through the arm `Expression(Borrow(_))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `ExpressionLowering`; I, it names 1 request (`ExpressionLowering`); D, it depends on `KernelFormKind`, `ExpressionLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_borrow` (1).

**e02 `DerefForm`** (form, `expression/kernel/deref_form.rs`)

- Responsibility: Lowers `deref`.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `ExpressionLowering`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `deref`; O, `KernelForms` reaches it through the arm `Expression(Deref)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `ExpressionLowering`; I, it names 1 request (`ExpressionLowering`); D, it depends on `KernelFormKind`, `ExpressionLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_deref` (1).

**e02 `IfForm`** (form, `expression/kernel/if_form.rs`)

- Responsibility: Lowers `if`.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `RecoveredLowering`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `if`; O, `KernelForms` reaches it through the arm `Expression(Control(If))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `RecoveredLowering`; I, it names 1 request (`RecoveredLowering`); D, it depends on `KernelFormKind`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_if` (1).

**e02 `InferForm`** (form, `expression/kernel/infer_form.rs`)

- Responsibility: Lowers `infer`.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `RecoveredLowering`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `infer`; O, `KernelForms` reaches it through the arm `Expression(Infer)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `RecoveredLowering`; I, it names 1 request (`RecoveredLowering`); D, it depends on `KernelFormKind`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_infer` (1).

**e02 `MacroForm`** (form, `expression/kernel/macro_form.rs`)

- Responsibility: The `macro` kernel form outside a `def`: reports that it may appear only as a definition's value.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `Source<ProblemReport>`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, the `macro` kernel form outside a `def`: reports that it may appear only as a definition's value; O, `KernelForms` reaches it through the arm `Macro` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression (reports `macro` outside a `def`); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `Source<ProblemReport>`; I, it names 1 request (`Source<ProblemReport>`); D, it depends on `KernelFormKind`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 3 trait methods (3 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression (reports `macro` outside a `def`).

**e02 `QuoteForm`** (form, `expression/kernel/quote_form.rs`)

- Responsibility: Lowers `quote`, stripping hygiene scopes.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `Source<Scopes>`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `quote`, stripping hygiene scopes; O, `KernelForms` reaches it through the arm `Expression(Leaf(Quote))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `Source<Scopes>`; I, it names 1 request (`Source<Scopes>`); D, it depends on `KernelFormKind`, `Source<Scopes>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_quote` (1).

**e02 `RecurForm`** (form, `expression/kernel/recur_form.rs`)

- Responsibility: Lowers `recur`.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `RecoveredLowering`. Uses: `KernelFormKind`, `RecurArguments`. Used by: `KernelForms`.
- SOLID: S, lowers `recur`; O, `KernelForms` reaches it through the arm `Expression(Recur)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `RecoveredLowering`; I, it names 1 request (`RecoveredLowering`); D, it depends on `KernelFormKind`, `RecurArguments`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_recur` (1).

**e02 `TryForm`** (form, `expression/kernel/try_form.rs`)

- Responsibility: Lowers `try`.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `RecoveredLowering`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `try`; O, `KernelForms` reaches it through the arm `Expression(Try)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `RecoveredLowering`; I, it names 1 request (`RecoveredLowering`); D, it depends on `KernelFormKind`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_try` (1).

**e03 `CollectionLowering`** (form, `expression/kernel/collection_lowering.rs`)

- Responsibility: Lowers the collection forms `assoc`, `map-at`, `push-at` and `set-at`.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `ExpressionLowering`, `RecoveredLowering`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers the collection forms `assoc`, `map-at`, `push-at` and `set-at`; O, `KernelForms` reaches it through the arm `Expression(Collection(_))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `ExpressionLowering`, `RecoveredLowering`; I, it names 2 requests (`ExpressionLowering`, `RecoveredLowering`); D, it depends on `KernelFormKind`, `ExpressionLowering`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 6 inherent methods, 3 trait methods (5 non-private counting trait methods). Holds `&mut Expander` today; becomes generic over `C`. Implements `KernelFormKind<C>`; overrides in_expression. Today it holds `&mut Expander` as a field; that field goes, and each method takes the context instead.

**e03 `FunctionForm`** (form, `expression/kernel/function_form.rs`)

- Responsibility: Lowers `fn`: a fresh local scope, its binders, its body.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `BinderLowering`, `BodyLowering`, `Source<Scopes>`. Uses: `KernelFormKind`. Used by: `KernelForms`, `LoweringHandlers`.
- SOLID: S, lowers `fn`: a fresh local scope, its binders, its body; O, `KernelForms` reaches it through the arm `Expression(Fn)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `BinderLowering`, `BodyLowering`, `Source<Scopes>`; I, it names 3 requests (`BinderLowering`, `BodyLowering`, `Source<Scopes>`); D, it depends on `KernelFormKind`, `BinderLowering`, `BodyLowering`, `Source<Scopes>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 2 inherent methods, 3 trait methods (4 non-private counting trait methods). `lower_lambda` (3 arguments) is also the `LambdaLowering` request's body, which trait and impl methods use. Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_lambda` (4), `lower_fn` (1).

**e03 `MatchForm`** (form, `expression/kernel/match_form.rs`)

- Responsibility: Lowers `match`: each arm in its own scope, its pattern and its body.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `BodyLowering`, `PatternLowering`, `RecoveredLowering`, `Source<Scopes>`. Uses: `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `match`: each arm in its own scope, its pattern and its body; O, `KernelForms` reaches it through the arm `Expression(Match)` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `BodyLowering`, `PatternLowering`, `RecoveredLowering`, `Source<Scopes>`; I, it names 4 requests (`BodyLowering`, `PatternLowering`, `RecoveredLowering`, `Source<Scopes>`); D, it depends on `KernelFormKind`, `BodyLowering`, `PatternLowering`, `RecoveredLowering`, `Source<Scopes>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 2 inherent methods, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_match` (1), `lower_arm` (1).

**e03 `RustLeafForm`** (form, `expression/kernel/rust_leaf_form.rs`)

- Responsibility: Lowers a `rust` leaf with its template and clauses.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `TypeLowering`. Uses: `KernelFormKind`, `RustLeafClauses`. Used by: `KernelForms`.
- SOLID: S, lowers a `rust` leaf with its template and clauses; O, `KernelForms` reaches it through the arm `Expression(Leaf(Rust))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `TypeLowering`; I, it names 1 request (`TypeLowering`); D, it depends on `KernelFormKind`, `RustLeafClauses`, `TypeLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_rust` (1).

**e04 `FieldAccessForm`** (form, `expression/kernel/field_access_form.rs`)

- Responsibility: Lowers `.field` access.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `RecoveredLowering`. Uses: `FieldLabel`, `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `.field` access; O, `KernelForms` reaches it through the arm `Expression(Struct(Field))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `RecoveredLowering`; I, it names 1 request (`RecoveredLowering`); D, it depends on `FieldLabel`, `KernelFormKind`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_field_access` (1).

**e04 `FieldKeywordCall`** (form, `expression/call/field_keyword_call.rs`)

- Responsibility: Lowers `(:field value)`.
- State: the shape. Injected: `new(shape)`.
- Bounds: `RecoveredLowering`. Uses: `FieldKeyword`. Used by: `ExpressionSelection`.
- SOLID: S, lowers `(:field value)`; O, a new need is one more bound beside `RecoveredLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `RecoveredLowering`; I, it names 1 request (`RecoveredLowering`); D, it depends on `FieldKeyword`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_field_keyword_call` (1).

**e04 `FieldReader`** (form, `expression/call/field_reader.rs`)

- Responsibility: Lowers `:field` used as a function value.
- State: the symbol. Injected: `new(symbol)`.
- Bounds: none. Uses: `FieldKeyword`. Used by: `ExpressionSelection`, `SymbolReference`.
- SOLID: S, lowers `:field` used as a function value; O, a new need is one more bound beside none; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only none; I, it names no request; D, it depends on `FieldKeyword`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_field_reader` (1).

**e04 `NewForm`** (form, `expression/kernel/new_form.rs`)

- Responsibility: Lowers `new`: a construction or an update, with its field initializers.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `ExpressionLowering`, `NameResolution`, `RecoveredLowering`. Uses: `FieldKeyword`, `FieldLabel`, `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `new`: a construction or an update, with its field initializers; O, `KernelForms` reaches it through the arm `Expression(Struct(New))` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_expression; L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `ExpressionLowering`, `NameResolution`, `RecoveredLowering`; I, it names 3 requests (`ExpressionLowering`, `NameResolution`, `RecoveredLowering`); D, it depends on `FieldKeyword`, `FieldLabel`, `KernelFormKind`, `ExpressionLowering`, `NameResolution`, `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 6 inherent methods, 3 trait methods (4 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_expression.
- Takes: `lower_new` (1), `lower_new_update` (1), `lower_new_construction` (1), `lower_fields` (2), `lower_field_value` (1), `initializer_label` (1).

**e05 `CallArguments`** (form, `expression/call/call_arguments.rs`)

- Responsibility: Lowers the argument forms of a call, for a plain call and a variant call alike.
- State: the argument forms. Injected: `CallArguments::new(forms)`.
- Bounds: `RecoveredLowering`. Uses: none. Used by: `Call`, `VariantCall`.
- SOLID: S, lowers the argument forms of a call, for a plain call and a variant call alike; O, a new need is one more bound beside `RecoveredLowering`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `RecoveredLowering`; I, it names 1 request (`RecoveredLowering`); D, it depends on `RecoveredLowering`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_arguments` (2).

**e05 `VariantCall`** (form, `expression/call/variant_call.rs`)

- Responsibility: Lowers a call of a variant constructor, positional or labeled.
- State: binding and shape. Injected: `new(binding, shape)`.
- Bounds: `RecoveredLowering`, `Source<DeclaredEnums>`. Uses: `CallArguments`, `FieldKeyword`, `FieldKeywordProblems`. Used by: `Call`.
- SOLID: S, lowers a call of a variant constructor, positional or labeled; O, a new need is one more bound beside `RecoveredLowering`, `Source<DeclaredEnums>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `RecoveredLowering`, `Source<DeclaredEnums>`; I, it names 2 requests (`RecoveredLowering`, `Source<DeclaredEnums>`); D, it depends on `CallArguments`, `FieldKeyword`, `FieldKeywordProblems`, `RecoveredLowering`, `Source<DeclaredEnums>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_variant_call` (1), `lower_labeled_variant` (1), `lower_labeled_value` (1).

**x01 `ExpansionCheckpoint`** (value, `macros/expansion_checkpoint.rs`)

- Responsibility: What a trial expansion must undo.
- State: problems, recovered, declared, budget, notes. Injected: taken from the owners.
- Bounds: none. Uses: none. Used by: `TrialExpansionRun`.
- SOLID: S, what a trial expansion must undo; O, a new case of what it describes is a variant or a field; `TrialExpansionRun` reads it by name, so they change only for that case; L, plain data that `TrialExpansionRun` holds by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 5 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).

**x01 `ExpansionPlacement`** (view, `views/macros/expansion_placement.rs`)

- Responsibility: Records where an expansion's output came from and which names it introduced.
- State: origins: &mut MacroOrigins, arena: &BindingArena. Injected: `MacroViewHandlers`, for `MacroInputReading`.
- Bounds: none. Uses: `MacroInput`. Used by: `ExpansionPlacing`, `MacroApplicationRun`, `MacroViewHandlers`.
- SOLID: S, records where an expansion's output came from and which names it introduced; O, a question over its 2 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `MacroViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `MacroInput`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `place_expansion` (2), `record_introduced_names` (2).

**x01 `ExpansionPlacing`** (request, `views/macros/expansion_placing.rs`)

- Responsibility: Asks the context for expansion placing; answers `ExpansionPlacement<'a>`; handled by `MacroViewHandlers`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `ExpansionPlacement`. Used by: `MacroApplicationRun`.
- SOLID: S, asks the context for expansion placing; answers `ExpansionPlacement<'a>`; handled by `MacroViewHandlers`; O, a new asker adds no edit here; its answer `ExpansionPlacement<'a>` changes only with what its handler returns; L, `MacroViewHandlers` answers it by building `ExpansionPlacement` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `ExpansionPlacement`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**x01 `MacroCall`** (value, `macros/macro_call.rs`)

- Responsibility: One application of a macro: its binding, call form and use site.
- State: binding, form, site: CallSite. Injected: `expression(binding, form)`, `definition(binding, form, use_sites)`.
- Bounds: none. Uses: none. Used by: `HeadExpansionRun`, `MacroApplicationRun`, `MacroStep`.
- SOLID: S, one application of a macro: its binding, call form and use site; O, a new case of what it describes is a variant or a field; `HeadExpansionRun`, `MacroApplicationRun` read it by name, so they change only for that case; L, plain data that `HeadExpansionRun`, `MacroApplicationRun`, `MacroStep` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 4 inherent methods, 0 trait methods (4 non-private counting trait methods). Replaces the `(binding, form, Option<&mut DefinitionContext>)` triple of eight methods. `MacroTable` and `MacroState` leave this file for `macros/macro_table.rs`.

**x01 `MacroInput`** (view, `views/macros/macro_input.rs`)

- Responsibility: Prepares a macro's input: a fresh introduction scope, the use-site scope in a definition context, the origin record.
- State: scopes: &mut Scopes, bindings: Bindings<'a>, registry: &ModuleRegistry, text_modules: &LoadedTextModules. Injected: `MacroViewHandlers`, for `MacroInputReading`.
- Bounds: none. Uses: `Bindings`. Used by: `ExpansionPlacement`, `MacroInputReading`, `MacroStep`, `MacroViewHandlers`.
- SOLID: S, prepares a macro's input: a fresh introduction scope, the use-site scope in a definition context, the origin record; O, a question over its 4 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `MacroViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`; never on `Expansion` or `Expander`.
- Shape: 4 fields, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `macro_origin` (2), `prepare_input` (1), `macro_module` (1).

**x01 `MacroInputReading`** (request, `views/macros/macro_input_reading.rs`)

- Responsibility: Asks the context for macro input reading; answers `MacroInput<'a>`; handled by `MacroViewHandlers`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `MacroInput`. Used by: `MacroStep`.
- SOLID: S, asks the context for macro input reading; answers `MacroInput<'a>`; handled by `MacroViewHandlers`; O, a new asker adds no edit here; its answer `MacroInput<'a>` changes only with what its handler returns; L, `MacroViewHandlers` answers it by building `MacroInput` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `MacroInput`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**x01 `MacroOutput`** (view, `views/macros/macro_output.rs`)

- Responsibility: Admits a macro's output: it must be code within the form budget and the nesting limit, introduced back and pointed at the call.
- State: budgets: &mut BudgetArena, arena: &BindingArena, scopes: &Scopes. Injected: `MacroViewHandlers`, for `MacroInputReading`.
- Bounds: none. Uses: `FormHead`, `MacroLimitProblems`. Used by: `MacroOutputAdmission`, `MacroStep`, `MacroViewHandlers`.
- SOLID: S, admits a macro's output: it must be code within the form budget and the nesting limit, introduced back and pointed at the call; O, a question over its 3 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `MacroViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `FormHead`, `MacroLimitProblems`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 8 inherent methods, 0 trait methods (2 non-private counting trait methods). `introduce_within_budget` (5 arguments) takes `AdmittedOutput { form, introduction, counted }`.
- Takes: `counted_definition_forms` (1), `output_form` (1), `introduce_within_budget` (1), `exhaust_budget` (2), `output_nests_too_deep` (1), `expansion_too_large` (2), `point_at_call` (4).

**x01 `MacroOutputAdmission`** (request, `views/macros/macro_output_admission.rs`)

- Responsibility: Asks the context for macro output admission; answers `MacroOutput<'a>`; handled by `MacroViewHandlers`.
- State: none. Injected: a unit value.
- Bounds: none. Uses: `MacroOutput`. Used by: `MacroStep`.
- SOLID: S, asks the context for macro output admission; answers `MacroOutput<'a>`; handled by `MacroViewHandlers`; O, a new asker adds no edit here; its answer `MacroOutput<'a>` changes only with what its handler returns; L, `MacroViewHandlers` answers it by building `MacroOutput` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on `MacroOutput`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**x02 `Interpretation`** (request, `requests/macros/interpretation.rs`)

- Responsibility: Asks the context for interpretation; answers `Result<Value, Diagnostic>`; handled by `InterpreterRun`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `GlobalEvaluation`, `MacroStep`, `NotedTermReading`.
- SOLID: S, asks the context for interpretation; answers `Result<Value, Diagnostic>`; handled by `InterpreterRun`; O, a new asker adds no edit here; its answer `Result<Value, Diagnostic>` changes only with what its handler returns; L, `InterpreterRun` answers it in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**x02 `InterpreterRun`** (handlers, `expansion/host/interpreter_run.rs`)

- Responsibility: Handles `Interpretation`: runs the interpreter over one call or one expression with a `MacroHost` over the context.
- State: none. Injected: its request.
- Asks: none. Uses: `MacroHost`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (3 bounds).
- SOLID: S, handles `Interpretation`: runs the interpreter over one call or one expression with a `MacroHost` over the context; O, a new request of its sort is one more impl here; the existing impl does not change; L, it implements `Handled<Expansion>` for `Interpretation`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `MacroHost`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**x02 `MacroClosureRequest`** (request, `requests/macros/macro_closure_request.rs`)

- Responsibility: Asks the context for macro closure request; answers `Result<Rc<Closure>, Diagnostic>`; handled by `MacroHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `MacroStep`.
- SOLID: S, asks the context for macro closure request; answers `Result<Rc<Closure>, Diagnostic>`; handled by `MacroHandlers`; O, a new asker adds no edit here; its answer `Result<Rc<Closure>, Diagnostic>` changes only with what its handler returns; L, `MacroHandlers` answers it by building `MacroClosureLookup` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**x02 `MacroStep`** (form, `macros/macro_step.rs`)

- Responsibility: Runs one macro application: refuses a call too deep or over budget, prepares the input, runs the transformer in the interpreter within a changed context, admits the output.
- State: the call: MacroCall. Injected: `new(call)`.
- Bounds: `Current`, `ExpansionContext`, `Interpretation`, `MacroClosureRequest`, `MacroInputReading`, `MacroOutputAdmission`, `Source<BudgetArena>`, `Source<ProblemReport>`, `Source<SourceMap>`. Uses: `MacroCall`, `MacroInput`, `MacroLimitProblems`, `MacroOutput`. Used by: `MacroApplicationRun`, `TrialExpansionRun`.
- SOLID: S, runs one macro application: refuses a call too deep or over budget, prepares the input, runs the transformer in the interpreter within a changed context, admits the output; O, a new need is one more bound beside `Current`, `ExpansionContext`, `Interpretation`, `MacroClosureRequest`, `MacroInputReading`, `MacroOutputAdmission`, `Source<BudgetArena>`, `Source<ProblemReport>`, `Source<SourceMap>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Current`, `ExpansionContext`, `Interpretation`, `MacroClosureRequest`, `MacroInputReading`, `MacroOutputAdmission`, `Source<BudgetArena>`, `Source<ProblemReport>`, `Source<SourceMap>`; I, it names 9 requests (`Current`, `ExpansionContext`, `Interpretation`, `MacroClosureRequest`, `MacroInputReading`, `MacroOutputAdmission`, `Source<BudgetArena>`, `Source<ProblemReport>`, `Source<SourceMap>`); D, it depends on `MacroCall`, `MacroInput`, `MacroLimitProblems`, `MacroOutput`, `Current`, `ExpansionContext`, `Interpretation`, `MacroClosureRequest`, `MacroInputReading`, `MacroOutputAdmission`, `Source<BudgetArena>`, `Source<ProblemReport>`, `Source<SourceMap>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods). `macro_expansion` (50 lines) splits into `run` and `interpret`; the macro depth and the introduction scope change through the `ExpansionContext` scope change, so no restore is written by hand. The interpreter runs through `Interpretation`.
- Takes: `run_macro` (2), `macro_expansion` (1).

**x03 `ExpansionLowering`** (request, `requests/macros/expansion_lowering.rs`)

- Responsibility: Asks the context for expansion lowering; answers `Result<Expr, Diagnostic>`; handled by `MacroHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `Call`, `MacroValue`.
- SOLID: S, asks the context for expansion lowering; answers `Result<Expr, Diagnostic>`; handled by `MacroHandlers`; O, a new asker adds no edit here; its answer `Result<Expr, Diagnostic>` changes only with what its handler returns; L, `MacroHandlers` answers it by building `MacroApplicationRun` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**x03 `HeadExpansionRun`** (form, `macros/head_expansion_run.rs`)

- Responsibility: Expands a definition head until it is no macro use, in a body or at the top level.
- State: the use sites. Injected: `new(use_sites)`.
- Bounds: `FailedDefinitionBinding`, `MacroApplication`, `NameResolution`. Uses: `MacroCall`, `MacroHead`, `MacroLimitProblems`. Used by: `MacroHandlers`.
- SOLID: S, expands a definition head until it is no macro use, in a body or at the top level; O, a new need is one more bound beside `FailedDefinitionBinding`, `MacroApplication`, `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `FailedDefinitionBinding`, `MacroApplication`, `NameResolution`; I, it names 3 requests (`FailedDefinitionBinding`, `MacroApplication`, `NameResolution`); D, it depends on `MacroCall`, `MacroHead`, `MacroLimitProblems`, `FailedDefinitionBinding`, `MacroApplication`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `expand_head` (1), `expand_top_level_head` (1), `expand_head_with` (2).

**x03 `MacroApplicationRun`** (form, `macros/macro_application_run.rs`)

- Responsibility: Applies a macro where an expression or definition stands and places its output.
- State: the call. Injected: `new(call)`.
- Bounds: `Current`, `ExpansionContext`, `ExpansionPlacing`, `ExpressionLowering`, `TrialExpansion`. Uses: `ExpansionPlacement`, `MacroCall`, `MacroStep`. Used by: `MacroHandlers`.
- SOLID: S, applies a macro where an expression or definition stands and places its output; O, a new need is one more bound beside `Current`, `ExpansionContext`, `ExpansionPlacing`, `ExpressionLowering`, `TrialExpansion`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Current`, `ExpansionContext`, `ExpansionPlacing`, `ExpressionLowering`, `TrialExpansion`; I, it names 5 requests (`Current`, `ExpansionContext`, `ExpansionPlacing`, `ExpressionLowering`, `TrialExpansion`); D, it depends on `ExpansionPlacement`, `MacroCall`, `MacroStep`, `Current`, `ExpansionContext`, `ExpansionPlacing`, `ExpressionLowering`, `TrialExpansion`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_expansion` (2), `apply_macro` (3), `value_expansion` (1).

**x03 `TrialExpansionRun`** (form, `macros/trial_expansion_run.rs`)

- Responsibility: Expands a macro call on trial and rolls back every trace: diagnostics, recovered errors, declared names, notes and the budget.
- State: checkpoint: ExpansionCheckpoint. Injected: `new(binding, form)`.
- Bounds: `Source<BudgetArena>`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`. Uses: `ExpansionCheckpoint`, `MacroStep`. Used by: `MacroHandlers`.
- SOLID: S, expands a macro call on trial and rolls back every trace: diagnostics, recovered errors, declared names, notes and the budget; O, a new need is one more bound beside `Source<BudgetArena>`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Source<BudgetArena>`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`; I, it names 4 requests (`Source<BudgetArena>`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`); D, it depends on `ExpansionCheckpoint`, `MacroStep`, `Source<BudgetArena>`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `discarded_expansion` (3), `trial_expansion` (2).

**x04 `MacroAsFunction`** (form, `macros/macro_as_function.rs`)

- Responsibility: Lowers a macro used as a value: the function its trial expansion names.
- State: the binding and span. Injected: `new(binding, span)`.
- Bounds: `Current`, `NameResolution`, `TrialExpansion`. Uses: none. Used by: `MacroValue`.
- SOLID: S, lowers a macro used as a value: the function its trial expansion names; O, a new need is one more bound beside `Current`, `NameResolution`, `TrialExpansion`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Current`, `NameResolution`, `TrialExpansion`; I, it names 3 requests (`Current`, `NameResolution`, `TrialExpansion`); D, it depends on `Current`, `NameResolution`, `TrialExpansion`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 5 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `macro_function` (1), `trial_form` (1), `output_function` (1), `resolves_to` (1).

**x04 `MacroValue`** (form, `expression/call/macro_value.rs`)

- Responsibility: Lowers a symbol that names a macro: expands a symbol macro or uses it as a function.
- State: the symbol and binding. Injected: `new(symbol, binding)`.
- Bounds: `ExpansionLowering`, `MacroApplication`, `NameResolution`. Uses: `MacroAsFunction`, `ValuePositionProblems`. Used by: `SymbolReference`.
- SOLID: S, lowers a symbol that names a macro: expands a symbol macro or uses it as a function; O, a new need is one more bound beside `ExpansionLowering`, `MacroApplication`, `NameResolution`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `ExpansionLowering`, `MacroApplication`, `NameResolution`; I, it names 3 requests (`ExpansionLowering`, `MacroApplication`, `NameResolution`); D, it depends on `MacroAsFunction`, `ValuePositionProblems`, `ExpansionLowering`, `MacroApplication`, `NameResolution`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_macro_value` (1), `macro_as_value` (1).

**e06 `Call`** (form, `expression/call/call.rs`)

- Responsibility: Lowers a call whose head is a function value.
- State: the shape. Injected: `new(shape)`.
- Bounds: `ExpansionLowering`, `MacroApplication`, `RecoveredLowering`, `TypeNoteScope`, `Source<TypeNote>`. Uses: `CallArguments`, `FailedMacroUse`, `FormHead`, `MacroHead`, `TypeNoteScope`, `VariantCall`. Used by: `ExpressionSelection`.
- SOLID: S, lowers a call whose head is a function value; O, a new need is one more bound beside `ExpansionLowering`, `MacroApplication`, `RecoveredLowering`, `TypeNoteScope`, `Source<TypeNote>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `ExpansionLowering`, `MacroApplication`, `RecoveredLowering`, `TypeNoteScope`, `Source<TypeNote>`; I, it names 5 requests (`ExpansionLowering`, `MacroApplication`, `RecoveredLowering`, `TypeNoteScope`, `Source<TypeNote>`); D, it depends on `CallArguments`, `FailedMacroUse`, `FormHead`, `MacroHead`, `TypeNoteScope`, `VariantCall`, `ExpansionLowering`, `MacroApplication`, `RecoveredLowering`, `TypeNoteScope`, `Source<TypeNote>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_call` (1), `lower_callee` (1).

**e06 `ExpressionSelection`** (registry, `expansion/lowering/expression_selection.rs`)

- Responsibility: Handles `ExpressionLowering` and `RecoveredLowering`: classifies a form by its head and lowers it, running `KernelForms` with `InExpression` for a kernel form.
- State: none. Injected: its requests.
- Asks: `Current`, `ExpansionContext`, `LambdaLowering`, `OriginLookup`, `RecoveredLowering`, `Source<BudgetArena>`, `Source<RejectedDefinitions>`. Uses: `Call`, `FieldKeywordCall`, `FieldReader`, `FormHead`, `FormPlacementProblems`, `InExpression`, `KernelForms`, `Placeholder`, `RecoveredErrors`, `SymbolReference`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (28 bounds).
- SOLID: S, handles `ExpressionLowering` and `RecoveredLowering`: classifies a form by its head and lowers it, running `KernelForms` with `InExpression` for a kernel form; O, a new case of `FormHead` is one arm here, and the compiler rejects a variant with no arm (no `_` arm); L, the types its arms over `FormHead` name stand behind the trait it calls; it is concrete over `Expansion`, and a form's test bypasses it with a fixture context; I, it asks `Current`, `ExpansionContext`, `LambdaLowering`, `OriginLookup`, `RecoveredLowering`, `Source<BudgetArena>` of the concrete context; D, it depends on `Expansion` and on `Call`, `FieldKeywordCall`, `FieldReader`, `FormHead`, `FormPlacementProblems`, `InExpression`, `KernelForms`, `Placeholder`, `RecoveredErrors`, `SymbolReference`.
- Shape: 0 fields, 3 inherent methods, 0 trait methods (1 non-private counting trait methods). One exhaustive match over `FormHead` (symbol, literal, field keyword, kernel form, call); the chain `lower_expression_form` to `lower_struct_form` becomes the expression arms of `KernelForms`. `lower_expr` keeps the nesting check and the recursion guard.
- Takes: `lower_expr` (15), `lower_form` (1), `lower_list` (1), `lower_recovered` (17), `lower_kernel` (1), `lower_expression_form` (1), `lower_value_form` (1), `lower_other_expression` (1), `lower_simple_expression` (1), `lower_leaf_form` (1), `lower_control_form` (1), `lower_struct_form` (1).

**e06 `InExpression`** (operation, `expansion/lowering/expression_selection.rs`)

- Responsibility: The expression position's operation: calls `in_expression` on the type `KernelForms` names.
- State: the shape and `&mut Expansion`. Injected: built by `ExpressionSelection` for one kernel form.
- Asks: none. Uses: `KernelFormKind`, `KernelOperation`. Used by: `ExpressionSelection`.
- SOLID: S, the expression position's operation: calls `in_expression` on the type `KernelForms` names; O, a new position is a new operation; this one changes only if its position's method of `KernelFormKind` changes; L, it implements `KernelOperation`; `KernelForms` runs it on the type an arm names; I, it asks nothing of the context; D, it depends on `Expansion` and on `KernelFormKind`, `KernelOperation`.
- Shape: 2 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**e06 `SymbolReference`** (form, `expression/call/symbol_reference.rs`)

- Responsibility: Lowers a symbol in expression position: a local, a global, a field reader or a macro value.
- State: the symbol. Injected: `new(symbol)`.
- Bounds: `NameResolution`, `TypeNoteScope`, `Source<TypeNote>`. Uses: `FieldReader`, `MacroValue`, `TypeNoteScope`, `ValuePositionProblems`. Used by: `ExpressionSelection`.
- SOLID: S, lowers a symbol in expression position: a local, a global, a field reader or a macro value; O, a new need is one more bound beside `NameResolution`, `TypeNoteScope`, `Source<TypeNote>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `TypeNoteScope`, `Source<TypeNote>`; I, it names 3 requests (`NameResolution`, `TypeNoteScope`, `Source<TypeNote>`); D, it depends on `FieldReader`, `MacroValue`, `TypeNoteScope`, `ValuePositionProblems`, `NameResolution`, `TypeNoteScope`, `Source<TypeNote>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_symbol` (1), `lower_reference` (1).

**e06 `TypeNoteScope`** (value, `state/reports/type_note_scope.rs`)

- Responsibility: Shows the 'this names a type' note once per body item and hides it where it cannot help.
- State: none. Injected: `new()`.
- Bounds: none. Uses: none. Used by: `Body`, `BodyItemSelection`, `Call`, `GlobalLowering`, `ScopeHandlers`, `SymbolReference`.
- SOLID: S, shows the 'this names a type' note once per body item and hides it where it cannot help; O, a new case of what it describes is a variant or a field; `Body`, `BodyItemSelection` read it by name, so they change only for that case; L, plain data that `Body`, `BodyItemSelection`, `Call` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 4 inherent methods, 1 trait method (4 non-private counting trait methods).
- Takes: `noted_if_type` (1), `without_type_note` (1), `with_fresh_type_note` (2).

**b01 `Body`** (form, `body/body.rs`)

- Responsibility: Lowers a body: each item in turn, with the rest of the body seeing what it binds.
- State: the forms. Injected: `new(forms)`.
- Bounds: `BodyItemLowering`, `FailedBodyBinding`, `TypeNoteScope`, `Source<RejectedDefinitions>`, `Source<TypeNote>`. Uses: `TypeNoteScope`. Used by: `LoweringHandlers`.
- SOLID: S, lowers a body: each item in turn, with the rest of the body seeing what it binds; O, a new need is one more bound beside `BodyItemLowering`, `FailedBodyBinding`, `TypeNoteScope`, `Source<TypeNote>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `BodyItemLowering`, `FailedBodyBinding`, `TypeNoteScope`, `Source<TypeNote>`; I, it names 4 requests (`BodyItemLowering`, `FailedBodyBinding`, `TypeNoteScope`, `Source<TypeNote>`); D, it depends on `RejectedDefinitions`, `TypeNoteScope`, `BodyItemLowering`, `FailedBodyBinding`, `TypeNoteScope`, `Source<TypeNote>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_body` (5), `lower_body_items` (2), `lower_each_body_item` (1).

**b01 `BodyItemLowering`** (request, `requests/lowering/body_item_lowering.rs`)

- Responsibility: Asks the context for body item lowering; answers `Result<Vec<BodyItem>, Diagnostic>`; handled by `BodyItemSelection`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `Body`.
- SOLID: S, asks the context for body item lowering; answers `Result<Vec<BodyItem>, Diagnostic>`; handled by `BodyItemSelection`; O, a new asker adds no edit here; its answer `Result<Vec<BodyItem>, Diagnostic>` changes only with what its handler returns; L, `BodyItemSelection` answers it by building `BodyItemSelection` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**b01 `BodyItemSelection`** (registry, `expansion/lowering/body_item_selection.rs`)

- Responsibility: Handles `BodyItemLowering`: expands a body item's head, runs `KernelForms` with `InBody` for a kernel form and lowers any other form as an expression.
- State: none. Injected: its requests.
- Asks: `FailedBodyBinding`, `HeadExpansion`, `RecoveredLowering`, `TypeNoteScope`. Uses: `FormHead`, `InBody`, `KernelForms`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (1 bounds).
- SOLID: S, handles `BodyItemLowering`: expands a body item's head, runs `KernelForms` with `InBody` for a kernel form and lowers any other form as an expression; O, a new case of the classified head is one arm here, and the compiler rejects a variant with no arm (no `_` arm); L, the types its arms over the classified head name stand behind the trait it calls; it is concrete over `Expansion`, and a form's test bypasses it with a fixture context; I, it asks `FailedBodyBinding`, `HeadExpansion`, `RecoveredLowering`, `TypeNoteScope` of the concrete context; D, it depends on `Expansion` and on `FormHead`, `InBody`, `KernelForms`.
- Shape: 1 field, 5 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lower_body_item` (1), `lower_body_form` (1), `expand_body_head` (1), `recover_body_item` (1).

**b01 `InBody`** (operation, `expansion/lowering/body_item_selection.rs`)

- Responsibility: The body position's operation: calls `in_body` on the type `KernelForms` names.
- State: the shape, the rest of the body and `&mut Expansion`. Injected: built by `BodyItemSelection` for one kernel form.
- Asks: none. Uses: `KernelFormKind`, `KernelOperation`. Used by: `BodyItemSelection`.
- SOLID: S, the body position's operation: calls `in_body` on the type `KernelForms` names; O, a new position is a new operation; this one changes only if its position's method of `KernelFormKind` changes; L, it implements `KernelOperation`; `KernelForms` runs it on the type an arm names; I, it asks nothing of the context; D, it depends on `Expansion` and on `KernelFormKind`, `KernelOperation`.
- Shape: 3 fields, 0 inherent methods, 1 trait method (1 non-private counting trait methods).

**b01 `Let`** (form, `body/let_form.rs`)

- Responsibility: Lowers `let`: the value, then the binder in a fresh scope over the rest of the body.
- State: none: a unit type; each position's method takes the shape and the context. Injected: none: `KernelForms` names the type and runs an operation on it.
- Bounds: `BinderLowering`, `RecoveredLowering`, `Source<Scopes>`. Uses: `WrittenBinder`, `KernelFormKind`. Used by: `KernelForms`.
- SOLID: S, lowers `let`: the value, then the binder in a fresh scope over the rest of the body; O, `KernelForms` reaches it through the arm `Local` and nothing else names its variant; a new kernel form is a new file and its own arm, so this file is not edited; it overrides in_body (binds through `Let`'s own lowering), in_expression (reports `local` outside a body); L, it stands behind `KernelFormKind<C>` in `KernelForms`; its unit test drives it with a fixture context that implements only `BinderLowering`, `RecoveredLowering`, `Source<Scopes>`; I, it names 3 requests (`BinderLowering`, `RecoveredLowering`, `Source<Scopes>`); D, it depends on `WrittenBinder`, `KernelFormKind`, `BinderLowering`, `RecoveredLowering`, `Source<Scopes>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 2 inherent methods, 3 trait methods (5 non-private counting trait methods). Implements `KernelFormKind<C>`; overrides in_body (binds through `Let`'s own lowering), in_expression (reports `local` outside a body).
- Takes: `lower_let` (1).

**b01 `RestOfBody`** (existing, `requests/rest_of_body.rs`)

- Responsibility: Today's cursor over the rest of a body, moved below the forms because `BodyPlace` names it.
- State: unchanged. Injected: unchanged.
- Bounds: none. Uses: none. Used by: `BodyPlace`.
- SOLID: S, today's cursor over the rest of a body, moved below the forms because `BodyPlace` names it; O, unchanged by this plan beyond its move to `requests/rest_of_body.rs`; it changes only when what it holds changes; L, no trait; `BodyPlace` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**x05 `CompileTimeChecking`** (request, `requests/compile_time/compile_time_checking.rs`)

- Responsibility: Asks the context for compile time checking; answers `Result<(), Diagnostic>`; handled by `CompileTimeHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `MacroCompilation`.
- SOLID: S, asks the context for compile time checking; answers `Result<(), Diagnostic>`; handled by `CompileTimeHandlers`; O, a new asker adds no edit here; its answer `Result<(), Diagnostic>` changes only with what its handler returns; L, `CompileTimeHandlers` answers it by building `CompileTimeCheck` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**x05 `MacroClosureLookup`** (form, `macros/macro_closure_lookup.rs`)

- Responsibility: Answers the closure of a macro, compiling it within its own top-level budget the first time.
- State: binding and call site. Injected: `new(binding, span)`.
- Bounds: `NameResolution`, `PendingMacroCompilation`, `SourceFormScope`, `Source<MacroTable>`. Uses: `CompileTimeProblems`, `MacroCompilation`, `SourceFormScope`. Used by: `MacroHandlers`.
- SOLID: S, answers the closure of a macro, compiling it within its own top-level budget the first time; O, a new need is one more bound beside `NameResolution`, `PendingMacroCompilation`, `SourceFormScope`, `Source<MacroTable>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `PendingMacroCompilation`, `SourceFormScope`, `Source<MacroTable>`; I, it names 4 requests (`NameResolution`, `PendingMacroCompilation`, `SourceFormScope`, `Source<MacroTable>`); D, it depends on `CompileTimeProblems`, `MacroCompilation`, `SourceFormScope`, `NameResolution`, `PendingMacroCompilation`, `SourceFormScope`, `Source<MacroTable>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `macro_closure` (1).

**x05 `MacroCompilation`** (form, `macros/macro_compilation.rs`)

- Responsibility: Compiles a pending macro on first use: lowers its `fn` at compile-time phase and checks what its code may use.
- State: the binding. Injected: `new(binding)`.
- Bounds: `CompileTimeChecking`, `Current`, `ExpansionContext`, `ExpressionLowering`, `LambdaLowering`, `RecoveredLowering`, `Source<MacroTable>`, `Source<ProblemReport>`, `SourceFormScope`. Uses: `CompileTimeChecks`, `SourceFormScope`. Used by: `MacroClosureLookup`, `MacroHandlers`.
- SOLID: S, compiles a pending macro on first use: lowers its `fn` at compile-time phase and checks what its code may use; O, a new need is one more bound beside `CompileTimeChecking`, `Current`, `ExpansionContext`, `ExpressionLowering`, `LambdaLowering`, `RecoveredLowering`, `Source<MacroTable>`, `Source<ProblemReport>`, `SourceFormScope`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `CompileTimeChecking`, `Current`, `ExpansionContext`, `ExpressionLowering`, `LambdaLowering`, `RecoveredLowering`, `Source<MacroTable>`, `Source<ProblemReport>`, `SourceFormScope`; I, it names 9 requests (`CompileTimeChecking`, `Current`, `ExpansionContext`, `ExpressionLowering`, `LambdaLowering`, `RecoveredLowering`, `Source<MacroTable>`, `Source<ProblemReport>`, `SourceFormScope`); D, it depends on `CompileTimeChecks`, `SourceFormScope`, `CompileTimeChecking`, `Current`, `ExpansionContext`, `ExpressionLowering`, `LambdaLowering`, `RecoveredLowering`, `Source<MacroTable>`, `Source<ProblemReport>`, `SourceFormScope`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `compile_pending_macros` (1), `compile_macro` (2), `lower_macro_lambda` (1).

**c01 `CompileTimeHandlers`** (handlers, `expansion/runs/compile_time_handlers.rs`)

- Responsibility: Handles the compile-time requests: checking macro code, checking documented terms, lowering and evaluating a global.
- State: none. Injected: its requests.
- Asks: none. Uses: `CompileTimeCheck`, `DocumentedTermCheck`, `GlobalEvaluation`, `GlobalLowering`. Used by: no file names it: `Handled<Expansion>` dispatch reaches it from the bounds of the objects that ask its requests (8 bounds).
- SOLID: S, handles the compile-time requests: checking macro code, checking documented terms, lowering and evaluating a global; O, a new request of its sort is one more impl here; the existing impls do not change; L, it implements `Handled<Expansion>` for `CompileTimeChecking`, `DocumentedTermChecking`, `EvaluatedGlobal`, `LoweredGlobal`; a form's test context implements `Handled` for the same requests in place of it; I, it asks nothing of the context; D, it depends on `Expansion` and on `CompileTimeCheck`, `DocumentedTermCheck`, `GlobalEvaluation`, `GlobalLowering`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**c01 `EvaluatedGlobal`** (request, `requests/compile_time/evaluated_global.rs`)

- Responsibility: Asks the context for evaluated global; answers `Result<Value, Diagnostic>`; handled by `CompileTimeHandlers`.
- State: the form or names it asks about. Injected: a constructor of its fields.
- Bounds: none. Uses: none. Used by: `DocstringNotesLookup`, `GlobalValuesFacet`.
- SOLID: S, asks the context for evaluated global; answers `Result<Value, Diagnostic>`; handled by `CompileTimeHandlers`; O, a new asker adds no edit here; its answer `Result<Value, Diagnostic>` changes only with what its handler returns; L, `CompileTimeHandlers` answers it by building `GlobalEvaluation` in production; a form's fixture context answers it in tests; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).

**c01 `GlobalEvaluation`** (form, `compile_time/global_evaluation.rs`)

- Responsibility: Evaluates a lowered global in the interpreter, from the saved value when the prelude saved one.
- State: binding and span. Injected: `new(binding, span)`.
- Bounds: `Interpretation`, `LoweredGlobal`, `Source<BudgetArena>`, `Source<GlobalTable>`. Uses: `CompileTimeProblems`. Used by: `CompileTimeHandlers`.
- SOLID: S, evaluates a lowered global in the interpreter, from the saved value when the prelude saved one; O, a new need is one more bound beside `Interpretation`, `LoweredGlobal`, `Source<BudgetArena>`, `Source<GlobalTable>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Interpretation`, `LoweredGlobal`, `Source<BudgetArena>`, `Source<GlobalTable>`; I, it names 4 requests (`Interpretation`, `LoweredGlobal`, `Source<BudgetArena>`, `Source<GlobalTable>`); D, it depends on `CompileTimeProblems`, `Interpretation`, `LoweredGlobal`, `Source<BudgetArena>`, `Source<GlobalTable>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `evaluate_global` (3).

**c01 `GlobalLowering`** (form, `compile_time/global_lowering.rs`)

- Responsibility: Lowers a global on demand at runtime phase under its own budget, reporting a cycle.
- State: binding and span. Injected: `new(binding, span)`.
- Bounds: `Current`, `ExpansionContext`, `ExpressionLowering`, `Source<GlobalTable>`, `Source<TypeNote>`, `SourceFormScope`, `TypeNoteScope`. Uses: `CompileTimeProblems`, `FailedGlobals`, `SourceFormScope`, `TypeNoteScope`. Used by: `CompileTimeHandlers`.
- SOLID: S, lowers a global on demand at runtime phase under its own budget, reporting a cycle; O, a new need is one more bound beside `Current`, `ExpansionContext`, `ExpressionLowering`, `Source<GlobalTable>`, `Source<TypeNote>`, `SourceFormScope`, `TypeNoteScope`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Current`, `ExpansionContext`, `ExpressionLowering`, `Source<GlobalTable>`, `Source<TypeNote>`, `SourceFormScope`, `TypeNoteScope`; I, it names 7 requests (`Current`, `ExpansionContext`, `ExpressionLowering`, `Source<GlobalTable>`, `Source<TypeNote>`, `SourceFormScope`, `TypeNoteScope`); D, it depends on `CompileTimeProblems`, `FailedGlobals`, `SourceFormScope`, `TypeNoteScope`, `Current`, `ExpansionContext`, `ExpressionLowering`, `Source<GlobalTable>`, `Source<TypeNote>`, `SourceFormScope`, `TypeNoteScope`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `lowered_global` (3), `decode_saved_global` (1), `lower_global` (1).

**c02 `CompileTimeCheck`** (form, `compile_time/compile_time_check.rs`)

- Responsibility: Checks that a macro's code, and every global it reaches, uses only forms the interpreter runs.
- State: the checked roots. Injected: `new()`.
- Bounds: `LoweredGlobal`, `NameResolution`, `OriginLookup`, `Source<GlobalTable>`. Uses: `CompileTimeChecks`, `CompileTimeProblems`. Used by: `CompileTimeHandlers`.
- SOLID: S, checks that a macro's code, and every global it reaches, uses only forms the interpreter runs; O, a new need is one more bound beside `LoweredGlobal`, `NameResolution`, `OriginLookup`, `Source<GlobalTable>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `LoweredGlobal`, `NameResolution`, `OriginLookup`, `Source<GlobalTable>`; I, it names 4 requests (`LoweredGlobal`, `NameResolution`, `OriginLookup`, `Source<GlobalTable>`); D, it depends on `CompileTimeChecks`, `CompileTimeProblems`, `LoweredGlobal`, `NameResolution`, `OriginLookup`, `Source<GlobalTable>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 10 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `check_compile_time` (1), `check_expr` (3), `check_node` (1), `macro_program_only` (3), `check_value_form` (1), `runtime_only_feature` (1), `check_global` (1), `check_helper` (1), `routed` (4).

**c03 `DocstringNotesLookup`** (form, `compile_time/documented_terms/docstring_notes_lookup.rs`)

- Responsibility: Finds the prelude's docstring note keys and accessor, evaluating its exported globals.
- State: none. Injected: `new()`.
- Bounds: `EvaluatedGlobal`, `NameResolution`, `Source<ModuleRegistry>`. Uses: none. Used by: `DocumentedTermCheck`.
- SOLID: S, finds the prelude's docstring note keys and accessor, evaluating its exported globals; O, a new need is one more bound beside `EvaluatedGlobal`, `NameResolution`, `Source<ModuleRegistry>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `EvaluatedGlobal`, `NameResolution`, `Source<ModuleRegistry>`; I, it names 3 requests (`EvaluatedGlobal`, `NameResolution`, `Source<ModuleRegistry>`); D, it depends on `EvaluatedGlobal`, `NameResolution`, `Source<ModuleRegistry>`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `docstring_notes` (1), `exported_value` (3).

**c03 `DocumentedTermCheck`** (form, `compile_time/documented_terms/documented_term_check.rs`)

- Responsibility: Reports the docstring terms a module mentions that name nothing.
- State: module and notes checkpoint. Injected: `new(module, since)`.
- Bounds: `NameResolution`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`. Uses: `DocstringNotesLookup`, `ModuleNoteLookup`, `NotedTermReading`. Used by: `CompileTimeHandlers`, `InputClassification`.
- SOLID: S, reports the docstring terms a module mentions that name nothing; O, a new need is one more bound beside `NameResolution`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `NameResolution`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`; I, it names 5 requests (`NameResolution`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`); D, it depends on `DocstringNotesLookup`, `ModuleNoteLookup`, `NotedTermReading`, `NameResolution`, `Source<DeclaredNames>`, `Source<ModuleNotes>`, `Source<ProblemReport>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `check_documented_terms` (2), `documented_terms` (2), `noted_terms` (2).

**c03 `NotedTermReading`** (form, `compile_time/documented_terms/noted_term_reading.rs`)

- Responsibility: Runs the prelude's accessor on one note to read the term it documents.
- State: the accessor. Injected: `new(accessor)`.
- Bounds: `Interpretation`, `Source<BudgetArena>`. Uses: none. Used by: `DocumentedTermCheck`.
- SOLID: S, runs the prelude's accessor on one note to read the term it documents; O, a new need is one more bound beside `Interpretation`, `Source<BudgetArena>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Interpretation`, `Source<BudgetArena>`; I, it names 2 requests (`Interpretation`, `Source<BudgetArena>`); D, it depends on `Interpretation`, `Source<BudgetArena>`; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `noted_term` (1).

**l01 `HiddenModuleWarnings`** (owner, `state/modules/hidden_module_warnings.rs`)

- Responsibility: Warns once per path when a `use` names a module hidden by a local file.
- State: reported: Vec<PathBuf>. Injected: default.
- Bounds: none. Uses: `LocalModuleProblems`, `SourceFiles`. Used by: `ModuleGraph`, `UsePath`.
- SOLID: S, warns once per path when a `use` names a module hidden by a local file; O, a new question about its state is a method here (3 of 7 non-private today); past 7 it splits; L, `ModuleGraph` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on `LocalModuleProblems`, `SourceFiles`; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (3 non-private counting trait methods).
- Takes: `report_hidden_local_module` (1), `report_hidden_source_module` (1).

**l01 `ImportingModule`** (view, `views/names/importing_module.rs`)

- Responsibility: Answers questions about the module that is importing: is it the prelude, a library, which owner.
- State: registry, text_modules, module. Injected: built by `NameDefiner`, `ImportBinder` and `Import` from the registry and the text modules.
- Bounds: none. Uses: none. Used by: `Import`, `ImportBinder`, `ModuleLoad`, `NameDefiner`, `UsePath`.
- SOLID: S, answers questions about the module that is importing: is it the prelude, a library, which owner; O, a question over its 3 fields is a method here (4 of 7 non-private); one over other fields is a new view; L, built by `NameDefiner`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 5 inherent methods, 0 trait methods (4 non-private counting trait methods).
- Takes: `importing_from_prelude` (1), `expands_library_module` (2), `local_file_diagnosis` (2), `importing_owner` (4).

**n05 `DefinitionOverFailed`** (view, `views/names/definition_over_failed.rs`)

- Responsibility: Binds a new definition over the name a failed definer bound, forgetting the failed global.
- State: table: &mut BindingTable, globals: &mut GlobalTable. Injected: inside `NameDefiner`, from its `failed` and `globals` fields.
- Bounds: none. Uses: `FailedGlobals`. Used by: `NameDefiner`.
- SOLID: S, binds a new definition over the name a failed definer bound, forgetting the failed global; O, a question over its 2 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by inside `NameDefiner`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `FailedGlobals`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `bind_over_failed` (1), `forget_failed` (1).

**n05 `DuplicateNote`** (view, `views/names/duplicate_note.rs`)

- Responsibility: Remembers a duplicate definition in its module for documented-term checks.
- State: none. Injected: its constructor.
- Bounds: none. Uses: `Bindings`. Used by: `NameDefiner`.
- SOLID: S, remembers a duplicate definition in its module for documented-term checks; O, a question over its 0 fields is a method here (1 of 7 non-private); one over other fields is a new view; L, built by ; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`; never on `Expansion` or `Expander`.
- Shape: 0 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods). One function; it joins `DuplicateDefinitions::remember_binding` if that owner stays within 7 non-private methods, which its build confirms.
- Takes: `remember_duplicate_definition` (1).

**n05 `HiddenTypeWarning`** (view, `views/names/hidden_type_warning.rs`)

- Responsibility: Warns when a user name hides a kernel type, at the binder's reach.
- State: scopes, sources, origins, problems, library flag. Injected: built by the `NameDefinition` factory.
- Bounds: none. Uses: `HiddenKernelType`. Used by: `ImportBinder`, `NameDefiner`.
- SOLID: S, warns when a user name hides a kernel type, at the binder's reach; O, a question over its 5 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by the `NameDefinition` factory; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `HiddenKernelType`; never on `Expansion` or `Expander`.
- Shape: 5 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods). The block repeated today in `define` and `bind_import`; no whole function moves.

**n05 `ImportBinder`** (view, `views/names/import_binder.rs`)

- Responsibility: Binds an imported name in the importing module and warns when it hides a kernel type.
- State: table: &mut BindingTable, arena: &BindingArena, records: &mut RecordedInputs, phase: Phase. Injected: `NameViewHandlers`, inside the handler of `ImportBinding`; it never leaves the handler.
- Bounds: none. Uses: `Bindings`, `HiddenTypeWarning`, `ImportingModule`, `NameProblems`. Used by: `NameViewHandlers`.
- SOLID: S, binds an imported name in the importing module and warns when it hides a kernel type; O, a question over its 4 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `NameViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `Bindings`, `HiddenTypeWarning`, `ImportingModule`, `NameProblems`; never on `Expansion` or `Expander`.
- Shape: 4 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `bind_import` (2).

**n05 `NameDefiner`** (view, `views/names/name_definer.rs`)

- Responsibility: Defines a name: adds the binding, binds it over a failed definition, refuses a duplicate, records it for tools.
- State: table: &mut BindingTable, arena: &mut BindingArena, scopes: &mut Scopes, failed: &mut FailedDefinitions, globals: &mut FailedGlobals, records: &mut RecordedInputs, origins: &MacroOrigins, phase: Phase. Injected: `NameViewHandlers`, inside the handler of `NameDefinition`; it never leaves the handler.
- Bounds: none. Uses: `AnsweringMacros`, `DefinitionOverFailed`, `DuplicateNote`, `FieldKeyword`, `HiddenTypeWarning`, `ImportingModule`, `NameProblems`. Used by: `NameViewHandlers`.
- SOLID: S, defines a name: adds the binding, binds it over a failed definition, refuses a duplicate, records it for tools; O, a question over its 8 fields is a method here (5 of 7 non-private); one over other fields is a new view; L, built by `NameViewHandlers`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `AnsweringMacros`, `DefinitionOverFailed`, `DuplicateNote`, `FieldKeyword`, `HiddenTypeWarning`, `ImportingModule`, `NameProblems`; never on `Expansion` or `Expander`.
- Shape: 8 fields, 8 inherent methods, 0 trait methods (5 non-private counting trait methods). `define` (5 arguments) takes `NameDeclaration { namespace, kind }` and a `DefinitionPhase` value, so every method has at most 3 arguments. `define_global` takes `&DefinitionContext` as its third argument.
- Takes: `define_local` (6), `define_global` (9), `define_unrecorded_global` (1), `note_bound` (1), `define` (3), `note_global` (1).

**l02 `BuiltinExport`** (existing, `views/modules/builtin_export.rs`)

- Responsibility: The exports of a built-in module: a value or a kernel type with its names.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `BuiltinModule`.
- SOLID: S, the exports of a built-in module: a value or a kernel type with its names; O, unchanged by this plan beyond its move to `views/modules/builtin_export.rs`; it changes only when what it holds changes; L, no trait; `BuiltinModule` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**l02 `BuiltinModule`** (view, `views/modules/builtin_module.rs`)

- Responsibility: Creates a compiler-provided module and its exports.
- State: registry, arena, scopes. Injected: built by `NameDefiner`, `ImportBinder` and `Import` from the registry and the text modules.
- Bounds: none. Uses: `BuiltinExport`. Used by: `ModuleLoad`.
- SOLID: S, creates a compiler-provided module and its exports; O, a question over its 3 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `NameDefiner`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `BuiltinExport`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 3 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `create_builtin` (1), `builtin_exports` (1).

**l02 `ModuleLoad`** (form, `modules/module_load.rs`)

- Responsibility: Loads a module on demand: already loaded, from the saved prelude, a built-in, or text.
- State: path and span. Injected: `new(path, span)`.
- Bounds: `Source<ModuleRegistry>`, `Source<ProblemReport>`, `Source<RecordedInputs>`, `Source<SourceFiles>`, `Source<SourceMap>`, `SourceModuleLoading`. Uses: `BuiltinModule`, `ImportingModule`, `ModuleProblems`, `SourceModuleLoad`. Used by: `ModuleHandlers`.
- SOLID: S, loads a module on demand: already loaded, from the saved prelude, a built-in, or text; O, a new need is one more bound beside `Source<ModuleRegistry>`, `Source<ProblemReport>`, `Source<RecordedInputs>`, `Source<SourceFiles>`, `Source<SourceMap>`, `SourceModuleLoading`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Source<ModuleRegistry>`, `Source<ProblemReport>`, `Source<RecordedInputs>`, `Source<SourceFiles>`, `Source<SourceMap>`, `SourceModuleLoading`; I, it names 6 requests (`Source<ModuleRegistry>`, `Source<ProblemReport>`, `Source<RecordedInputs>`, `Source<SourceFiles>`, `Source<SourceMap>`, `SourceModuleLoading`); D, it depends on `BuiltinModule`, `ImportingModule`, `ModuleProblems`, `SourceModuleLoad`, `Source<ModuleRegistry>`, `Source<ProblemReport>`, `Source<RecordedInputs>`, `Source<SourceFiles>`, `Source<SourceMap>`, `SourceModuleLoading`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (2 non-private counting trait methods). `load_module` (63 lines) splits into `load`, `from_text` and `from_prelude`.
- Takes: `load_module` (7), `loaded` (2).

**l02 `SourceModuleLoad`** (form, `modules/source_module_load.rs`)

- Responsibility: Loads a module from source files: registers it, reads its forms, imports its base, expands its body.
- State: path and sources. Injected: `new(path, sources)`.
- Bounds: `Importing`, `ModuleBodyRequest`, `Source<ModuleRegistry>`, `Source<Scopes>`, `Source<SourceFiles>`. Uses: none. Used by: `ModuleHandlers`, `ModuleLoad`.
- SOLID: S, loads a module from source files: registers it, reads its forms, imports its base, expands its body; O, a new need is one more bound beside `Importing`, `ModuleBodyRequest`, `Source<ModuleRegistry>`, `Source<Scopes>`, `Source<SourceFiles>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `Importing`, `ModuleBodyRequest`, `Source<ModuleRegistry>`, `Source<Scopes>`, `Source<SourceFiles>`; I, it names 5 requests (`Importing`, `ModuleBodyRequest`, `Source<ModuleRegistry>`, `Source<Scopes>`, `Source<SourceFiles>`); D, it depends on `Importing`, `ModuleBodyRequest`, `Source<ModuleRegistry>`, `Source<Scopes>`, `Source<SourceFiles>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 5 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `load_source_module` (17), `read_sources` (1), `module_start` (1), `register_source_module` (2).

**l03 `Import`** (form, `modules/import.rs`)

- Responsibility: Imports a `use` form's names into the module being expanded, loading the module first.
- State: the use form and use sites. Injected: `new(form, use_sites)`.
- Bounds: `ModuleLoading`, `Source<ProblemReport>`, `Source<SourceMap>`. Uses: `ImportedName`, `ImportingModule`, `UsePath`. Used by: `ModuleHandlers`.
- SOLID: S, imports a `use` form's names into the module being expanded, loading the module first; O, a new need is one more bound beside `ModuleLoading`, `Source<ProblemReport>`, `Source<SourceMap>`; the object changes only when the written part it handles changes; L, its unit test drives it with a fixture context that implements only `ModuleLoading`, `Source<ProblemReport>`, `Source<SourceMap>`; I, it names 3 requests (`ModuleLoading`, `Source<ProblemReport>`, `Source<SourceMap>`); D, it depends on `ImportedName`, `ImportingModule`, `UsePath`, `ModuleLoading`, `Source<ProblemReport>`, `Source<SourceMap>`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (2 non-private counting trait methods). `import_names` (5 arguments) takes `ImportRequest { module, names, span }`.
- Takes: `import` (1), `import_names` (1), `import_base` (1).

**l03 `ImportedName`** (view, `views/modules/imported_name.rs`)

- Responsibility: Binds one imported name, or every export, with an enum's constructors and a trait's methods.
- State: registry: &ModuleRegistry, traits: &DeclaredTraits. Injected: built by `Import` with the `ImportBinding` request it asks.
- Bounds: none. Uses: `MissingExport`. Used by: `Import`.
- SOLID: S, binds one imported name, or every export, with an enum's constructors and a trait's methods; O, a question over its 3 fields is a method here (3 of 7 non-private); one over other fields is a new view; L, built by `Import` with the `ImportBinding` request it asks; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `MissingExport`; never on `Expansion` or `Expander`.
- Shape: 3 fields, 5 inherent methods, 0 trait methods (3 non-private counting trait methods). `import_name` (4 arguments) takes `ImportRequest`.
- Takes: `import_everything` (1), `import_name` (1), `bind_exported_namespaces` (1), `bind_members` (1).

**l03 `MissingExport`** (view, `views/modules/missing_export.rs`)

- Responsibility: Builds the diagnostic for a name a module does not export, with a remedy.
- State: registry. Injected: built by `ImportedName`.
- Bounds: none. Uses: `ModuleProblems`. Used by: `ImportedName`.
- SOLID: S, builds the diagnostic for a name a module does not export, with a remedy; O, a question over its 1 field is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `ImportedName`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `ModuleProblems`; never on `Expansion` or `Expander`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `missing_export` (1), `missing_export_remedy` (1), `internal_modules_export` (1).

**l03 `UsePath`** (view, `views/modules/use_path.rs`)

- Responsibility: Turns a written `use` path into a module path, warning about a hidden module.
- State: module_sources, the importing module. Injected: built by `Import`.
- Bounds: none. Uses: `HiddenModuleWarnings`, `ImportingModule`, `LocalModuleProblems`. Used by: `Import`.
- SOLID: S, turns a written `use` path into a module path, warning about a hidden module; O, a question over its 2 fields is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `Import`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on `HiddenModuleWarnings`, `ImportingModule`, `LocalModuleProblems`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).
- Takes: `use_path` (1).

**h02 `DefinitionQueriesFacet`** (facet, `views/facets/definition_queries_facet.rs`)

- Responsibility: Answers macro code's questions about a definition: its symbol in a namespace and the call that wrote it.
- State: shared borrows of the owners it reads. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: none. Uses: `DefiningCall`, `DefinitionScopes`, `TermLookup`. Used by: `GroupLending`.
- SOLID: S, answers macro code's questions about a definition: its symbol in a namespace and the call that wrote it; O, a new built-in of `DefinitionQueries` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `DefinitionQueries`, as the facets of `PartialHost` and `RuleHost` do; I, it names no request; D, it depends on `DefiningCall`, `DefinitionScopes`, `TermLookup`; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 4 trait methods (5 non-private counting trait methods). Implements `DefinitionQueries` (4 methods); no inherent method but its constructor.
- Takes: `definition_symbol` (2), `type_definition_symbol` (2), `definition_call` (2), `type_definition_call` (2).

**h02 `ExpansionCallbacksFacet`** (facet, `expansion/host/expansion_callbacks_facet.rs`)

- Responsibility: Lets macro code expand a call, set its step limit, declare a definition and require a module, each through a request of the expansion.
- State: `expansion: &mut Expansion<'s>`. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: `ModuleLoading`, `NameResolution`, `TrialExpansion`, `Current`. Uses: `MacroHead`. Used by: `GroupLending`.
- SOLID: S, lets macro code expand a call, set its step limit, declare a definition and require a module, each through a request of the expansion; O, a new built-in of `ExpansionCallbacks` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `ExpansionCallbacks`, as the facets of `PartialHost` and `RuleHost` do; I, it asks `ModuleLoading`, `NameResolution`, `TrialExpansion`, `Current` of the concrete context; D, it depends on `Expansion` and on `MacroHead`.
- Shape: 1 field, 1 inherent method, 4 trait methods (5 non-private counting trait methods). Implements `ExpansionCallbacks` (4 methods); no inherent method but its constructor.
- Takes: `expand_call` (2), `set_macro_step_limit` (1), `declare_definition` (4), `require_module` (1).

**h02 `GlobalValuesFacet`** (facet, `expansion/host/global_values_facet.rs`)

- Responsibility: Answers a global's value to macro code by asking `EvaluatedGlobal` of the expansion.
- State: `expansion: &mut Expansion<'s>`. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: `EvaluatedGlobal`, `NameResolution`. Uses: none. Used by: `GroupLending`.
- SOLID: S, answers a global's value to macro code by asking `EvaluatedGlobal` of the expansion; O, a new built-in of `GlobalValues` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `GlobalValues`, as the facets of `PartialHost` and `RuleHost` do; I, it asks `EvaluatedGlobal`, `NameResolution` of the concrete context; D, it depends on `Expansion` and on nothing else.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).
- Takes: `global_value` (3).

**h02 `GroupLending`** (handlers, `expansion/host/group_lending.rs`)

- Responsibility: Lends each of the eight groups of built-ins to a `MacroHost` call: `impl Lent<MacroHost<'_, 's>> for dyn Warnings` builds `WarningsFacet` on the stack from the one owner it writes and passes it to the built-in, and likewise for the other seven.
- State: none. Injected: none; each impl takes the host as its argument.
- Asks: none. Uses: `MacroHost`, `GlobalValuesFacet`, `ExpansionCallbacksFacet`, `WarningsFacet`, `ModuleQueriesFacet`, `DefinitionQueriesFacet`, `ModuleNotesFacet`, `NameComparisonFacet`, `SourceQueriesFacet`. Used by: no file names it: `Host::lend` reaches each impl through the bound `G: Lent<Self>`.
- SOLID: S, lends the groups to the macro host; O, a new group is one impl here; L, `RuleHost` and `PartialHost` implement `Lent` for the same eight groups, granting or refusing each; I, it asks nothing of the context; D, it depends on `Expansion`, `MacroHost` and the facets.
- Shape: no type of its own. Each group trait object (`dyn Warnings` and the seven others) receives one `lend` per host it is lent to: 3 (`MacroHost`, `RuleHost`, `PartialHost`).

**h02 `MacroHost`** (host, `expansion/host.rs`)

- Responsibility: The interpreter's host for one run over the context. It holds the context and nothing else; each group a built-in asks for is lent by that group's `Lent<MacroHost>` impl in `GroupLending`.
- State: `expansion: &mut Expansion<'s>`. Injected: `MacroHost::new(expansion)`, by `InterpreterRun`.
- Asks: none. Uses: none, since trait resolution finds the impls of GroupLending through the bound of Host::lend. Used by: `GroupLending`, `InterpreterRun`.
- SOLID: S, the host of one interpreter run; O, a new group of built-ins is one `Lent<MacroHost>` impl in `GroupLending` and one bound of `HostDispatch`'s blanket impl; no method of `MacroHost` changes; L, it implements `Host` (no required method), as `RuleHost` and the test `PartialHost` do, and receives `HostDispatch` from its one blanket impl; the interpreter runs the three the same way; I, it asks nothing of the context; D, it depends on `Expansion` only.
- Shape: 1 field, 1 inherent method (`new`), 3 trait methods: `Host::lend` (provided, generic over the group) and `HostDispatch::run_builtin` and `read_global` (blanket): 4 non-private counting trait methods. Round 6's eight lending methods of `Host` are gone: a group is the receiver of its own `lend`, as a request is of its own `handle`.
- Takes: `global_values` (2), `module_queries` (7), `definition_queries` (5), `module_notes` (3), `name_comparison` (3), `expansion_callbacks` (7), `source_queries` (5), `warnings` (3): each becomes the `lend` of its group's impl in `GroupLending`.

**h02 `ModuleNotesFacet`** (facet, `views/facets/module_notes_facet.rs`)

- Responsibility: Adds and reads the notes macro code keeps on the current module.
- State: shared borrows of the owners it reads. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: none. Uses: `ModuleNoteLookup`. Used by: `GroupLending`.
- SOLID: S, adds and reads the notes macro code keeps on the current module; O, a new built-in of `ModuleNotes` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `ModuleNotes`, as the facets of `PartialHost` and `RuleHost` do; I, it names no request; D, it depends on `ModuleNoteLookup`; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 2 trait methods (3 non-private counting trait methods). Implements `ModuleNotes` (2 methods); no inherent method but its constructor.
- Takes: `add_module_note` (2), `module_notes` (2).

**h02 `ModuleQueriesFacet`** (facet, `views/facets/module_queries_facet.rs`)

- Responsibility: Answers macro code's questions about the program's modules: which exist, what each exports and defines, which is current.
- State: shared borrows of the owners it reads. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: none. Uses: `WrittenModulePath`. Used by: `GroupLending`.
- SOLID: S, answers macro code's questions about the program's modules: which exist, what each exports and defines, which is current; O, a new built-in of `ModuleQueries` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `ModuleQueries`, as the facets of `PartialHost` and `RuleHost` do; I, it names no request; D, it depends on `WrittenModulePath`; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 6 trait methods (7 non-private counting trait methods). Implements `ModuleQueries` (6 methods); no inherent method but its constructor.
- Takes: `program_modules` (2), `project_modules` (2), `module_exports` (2), `module_definitions` (2), `current_module` (2), `module_symbol` (1).

**h02 `NameComparisonFacet`** (facet, `views/facets/name_comparison_facet.rs`)

- Responsibility: Tells macro code whether two names denote the same binding and whether a head names a pattern.
- State: shared borrows of the owners it reads. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: none. Uses: `PatternHead`. Used by: `GroupLending`.
- SOLID: S, tells macro code whether two names denote the same binding and whether a head names a pattern; O, a new built-in of `NameComparison` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `NameComparison`, as the facets of `PartialHost` and `RuleHost` do; I, it names no request; D, it depends on `PatternHead`; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 2 trait methods (3 non-private counting trait methods). Implements `NameComparison` (2 methods); no inherent method but its constructor.
- Takes: `same_binding` (2), `is_pattern_head` (2).

**h02 `SourceQueriesFacet`** (facet, `views/facets/source_queries_facet.rs`)

- Responsibility: Answers macro code's questions about where a form was written and which macro introduced it.
- State: shared borrows of the owners it reads. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: none. Uses: `SourceFiles`. Used by: `GroupLending`.
- SOLID: S, answers macro code's questions about where a form was written and which macro introduced it; O, a new built-in of `SourceQueries` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `SourceQueries`, as the facets of `PartialHost` and `RuleHost` do; I, it names no request; D, it depends on `SourceFiles`; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 4 trait methods (5 non-private counting trait methods). Implements `SourceQueries` (4 methods); no inherent method but its constructor.
- Takes: `form_location` (2), `project_folders` (2), `introducing_macro` (5), `read_literal_form` (1).

**h02 `WarningsFacet`** (facet, `views/facets/warnings_facet.rs`)

- Responsibility: Reports a warning raised by macro code into the problem report.
- State: shared borrows of the owners it reads. Injected: built on the stack by `MacroHost` for one built-in call.
- Asks: none. Uses: none. Used by: `GroupLending`.
- SOLID: S, reports a warning raised by macro code into the problem report; O, a new built-in of `Warnings` is one method here; a new group is a new view and one `Lent` impl per host; L, it stands behind `Warnings`, as the facets of `PartialHost` and `RuleHost` do; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 1 trait method (2 non-private counting trait methods).
- Takes: `report_warning` (3).

**z01 `ShadowedNames`** (existing, `assembly/shadowed_names.rs`)

- Responsibility: Lists the top-level names a program's modules shadow, for the `Program` the linter reads.
- State: the shadowed names. Injected: `ShadowedNames::of(modules, lookup)`, by `ProgramAssembly`.
- Bounds: none. Uses: `TopLevelLookup`. Used by: `ProgramAssembly`.
- SOLID: S, lists shadowed top-level names; O, unchanged by this plan beyond its move to `assembly/`; L, no trait; I, it names no request; D, it depends on `TopLevelLookup` and the core modules.
- Shape: unchanged. Today's `shadowed_names.rs`, added after round 6 measured; `into_program` builds it, so it moves with `ProgramAssembly`.

**z01 `TopLevelLookup`** (existing, `assembly/top_level_lookup.rs`)

- Responsibility: Looks a name up among a program's top-level bindings.
- State: shared borrows of the binding table, the module registry and the arena. Injected: `new(table, registry, arena)`, by `ProgramAssembly` from the groups it takes.
- Bounds: none. Uses: none. Used by: `ProgramAssembly`, `ShadowedNames`.
- SOLID: S, looks up top-level names; O, unchanged by this plan beyond its move to `assembly/`; L, no trait; I, it names no request; D, it depends on owner types only.
- Shape: unchanged. Today's `top_level_lookup.rs`, added after round 6 measured.

**z01 `DiagnosticHandOver`** (view, `views/diagnostic_hand_over.rs`)

- Responsibility: Settles the recovered errors into the report and hands the errors over once.
- State: problems: &mut ProblemReport, recovered: &mut RecoveredErrors. Injected: built from `Reports` by `ProgramAssembly`, `PreludeCapture`, `LonePreludeModule` and the session views.
- Bounds: none. Uses: none. Used by: `Expander`, `InputClassification`, `LonePreludeModule`, `PreludeCapture`, `ProgramAssembly`, `SessionEntries`, `SessionLowering`.
- SOLID: S, settles the recovered errors into the report and hands the errors over once; O, a question over its 2 fields is a method here (4 of 7 non-private); one over other fields is a new view; L, built by built from `Reports` by `ProgramAssembly`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 4 inherent methods, 0 trait methods (4 non-private counting trait methods).
- Takes: `take_diagnostics_with_code` (1), `take_diagnostics` (6), `assert_no_problems` (1).

**z01 `LintHandOff`** (existing, `state/records/lint_records/lint_hand_off.rs`)

- Responsibility: Hands the lint the records it reads: macro references, used imports and module notes.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `ProgramAssembly`.
- SOLID: S, hands the lint the records it reads: macro references, used imports and module notes; O, unchanged by this plan beyond its move to `state/records/lint_records/lint_hand_off.rs`; it changes only when what it holds changes; L, no trait; `ProgramAssembly` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**z01 `ProgramAssembly`** (root view, `assembly/program_assembly.rs`)

- Responsibility: Turns the groups of a finished `Expansion` into a `Program`: settles the diagnostics, takes the expanded modules in load order, the pending definitions and the lint records, and adds the entry function.
- State: `expansion: Expansion<'s>`, consumed. Injected: `ProgramAssembly::new(expansion)`, by `Expander::expand` and `ExpansionSession::finish`.
- Asks: none. Uses: `DiagnosticHandOver`, `ExpandedModules`, `Expansion`, `ExpansionGroups`, `LintHandOff`, `PendingDefinitions`, `ShadowedNames`, `TopLevelLookup`. Used by: `Expander`, `ExpansionSession`, `SurveyedInputs`.
- SOLID: S, turns the groups of a finished `Expansion` into a `Program`: settles the diagnostics, takes the expanded modules in load order, the pending definitions and the lint records, and adds the entry function; O, a new entry is a method here (2 of 7 non-private); the work it does is a request or a view; L, no trait; `Expander`, `ExpansionSession`, `SurveyedInputs` call it by its concrete type; I, it asks nothing of the context; D, it depends on `Expansion` and on `DiagnosticHandOver`, `ExpandedModules`, `LintHandOff`, `PendingDefinitions`.
- Shape: 1 field, 4 inherent methods, 0 trait methods (2 non-private counting trait methods). `into_program` (31 lines) splits into `assemble`, `lint_hand_off` and `entry_function`.
- Takes: `into_program` (3).

**z02 `InputClassification`** (session view, `session/input_classification.rs`)

- Responsibility: Classifies a REPL input as a definition or an expression after loading it.
- State: `expansion: &mut Expansion<'s>` and the evaluated spans. Injected: built by `Expander::classify`.
- Asks: `ModuleLoading`, `Source<EvaluatedForms>`, `Source<RecordedInputs>`, `SourceModuleLoading`. Uses: `DocumentedTermCheck`, `DiagnosticHandOver`. Used by: `Expander`.
- SOLID: S, classifies a REPL input as a definition or an expression after loading it; O, a new entry is a method here (2 of 7 non-private); the work it does is a request or a view; L, no trait; `Expander` call it by its concrete type; I, it asks `ModuleLoading`, `Source<EvaluatedForms>`, `Source<RecordedInputs>`, `SourceModuleLoading` of the concrete context; D, it depends on `Expansion` and on `DocumentedTermCheck`, `DiagnosticHandOver`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (2 non-private counting trait methods). Takes the body of `Expander::classify` (21 lines); the entry keeps three lines.

**z02 `SurveyedInputs`** (session view, `session/surveyed_inputs.rs`)

- Responsibility: Loads a REPL module and lists what each input bound.
- State: `expansion: &mut Expansion<'s>` and the input ids. Injected: built by `Expander::survey`.
- Asks: `ModuleLoading`, `Source<EvaluatedForms>`, `Source<RecordedInputs>`, `SourceModuleLoading`. Uses: `ProgramAssembly`. Used by: `Expander`.
- SOLID: S, loads a REPL module and lists what each input bound; O, a new entry is a method here (2 of 7 non-private); the work it does is a request or a view; L, no trait; `Expander` call it by its concrete type; I, it asks `ModuleLoading`, `Source<EvaluatedForms>`, `Source<RecordedInputs>`, `SourceModuleLoading` of the concrete context; D, it depends on `Expansion` and on `ProgramAssembly`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Takes the body of `Expander::survey` (18 lines).

**u01 `NameProblems`** (problems, `problems/name_problems.rs`)

- Responsibility: Words the diagnostics of unbound, ambiguous and duplicate names.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `EnumConstructorName`, `EnumDefinition`, `ImportBinder`, `NameDefiner`, `NameResolver`, `UnboundName`.
- SOLID: S, words the diagnostics of unbound, ambiguous and duplicate names; O, a new diagnostic of its topic is one constructor here (4 of 7 non-private); a new topic is a new problems type; L, no trait; `EnumConstructorName`, `EnumDefinition` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 4 inherent methods, 0 trait methods (4 non-private counting trait methods). Takes from `ExpandProblems`: `unbound`, `ambiguous`, `duplicate`, `not_a_name`.

**u01 `RustTemplateProblems`** (problems, `problems/rust_template_problems.rs`)

- Responsibility: Words the diagnostics of Rust templates and `rust` clauses.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `EnumRustClause`, `RustLeafClauses`, `RustTraitDefinition`, `TypePlaceholders`, `TypeTemplate`.
- SOLID: S, words the diagnostics of Rust templates and `rust` clauses; O, a new diagnostic of its topic is one constructor here (5 of 7 non-private); a new topic is a new problems type; L, no trait; `EnumRustClause`, `RustLeafClauses` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes from `ExpandProblems`: `malformed_template`, `borrowed_type_placeholder`, `unused_type_placeholder`, `enum_rust_template`, `second_trait_path`.

**u01 `SetAsideNotes`** (problems, `problems/set_aside_notes.rs`)

- Responsibility: Words the diagnostics of set-aside definitions in the REPL.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `src/cli/name_records.rs`, `src/cli/prompt_diagnostics.rs` (`pub(crate)`).
- SOLID: S, words the diagnostics of set-aside definitions in the REPL; O, a new diagnostic of its topic is one constructor here (4 of 7 non-private); a new topic is a new problems type; L, no trait; `src/cli/name_records.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 4 inherent methods, 0 trait methods (4 non-private counting trait methods). Takes from `ExpandProblems`: `set_aside_note`, `would_set_aside_note`, `no_longer_defines_note`, `checks_no_longer`.

**u01 `StructuralClauseProblems`** (problems, `problems/structural_clause_problems.rs`)

- Responsibility: Words the diagnostics of `structural` clauses and trait paths.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `RustTraitClauses`.
- SOLID: S, words the diagnostics of `structural` clauses and trait paths; O, a new diagnostic of its topic is one constructor here (5 of 7 non-private); a new topic is a new problems type; L, no trait; `RustTraitClauses`, `views/declarations/structural_traits.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes from `ExpandProblems`: `structural_clause_needs_one_method`, `structural_clause_on_derived_trait`, `structural_clause_on_bound_path`, `repeated_structural_clause`, `second_structural_path`.

**u01 `StructuralKeyProblems`** (problems, `problems/structural_key_problems.rs`)

- Responsibility: Words the diagnostics of the keys of a `structural` clause.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `views/declarations/structural_traits.rs`.
- SOLID: S, words the diagnostics of the keys of a `structural` clause; O, a new diagnostic of its topic is one constructor here (5 of 7 non-private); a new topic is a new problems type; L, no trait; `views/declarations/structural_traits.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes from `ExpandProblems`: `missing_structural_key`, `unknown_structural_key`, `repeated_structural_key`, `structural_key_without_template`, `unfilled_structural_placeholder`.

**u01 `TemplateSpelling`** (value, `shape/template_spelling.rs`)

- Responsibility: How a Rust template was spelled, for the wording of a malformed template; moved out of `problems.rs` because `Shape` reads it.
- State: variants. Injected: built by `Shape` while reading a template.
- Bounds: none. Uses: none. Used by: existing `Shape` (`shape.rs`), `RustTemplateProblems`.
- SOLID: S, how a Rust template was spelled, for the wording of a malformed template; moved out of `problems.rs` because `Shape` reads it; O, a new case of what it describes is a variant or a field; its builder read it by name, so they change only for that case; L, plain data that its builder hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**u01 `TypePlaceholderProblems`** (problems, `problems/type_placeholder_problems.rs`)

- Responsibility: Words the diagnostics of type placeholders of a Rust template.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `RustLeafClauses`, `RustTypeLowering`, `TypeTemplate`.
- SOLID: S, words the diagnostics of type placeholders of a Rust template; O, a new diagnostic of its topic is one constructor here (4 of 7 non-private); a new topic is a new problems type; L, no trait; `RustLeafClauses`, `RustTypeLowering` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 4 inherent methods, 0 trait methods (4 non-private counting trait methods). Takes from `ExpandProblems`: `malformed_type_template`, `unknown_type_placeholder`, `type_placeholder_in_type_template`, `rust_type_clauses_need_one_parameter`.

**u02 `FormPlacementProblems`** (problems, `problems/form_placement_problems.rs`)

- Responsibility: Words the diagnostics of forms written where they do not belong.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `ExpressionSelection`, `WrittenFormRegistration`.
- SOLID: S, words the diagnostics of forms written where they do not belong; O, a new diagnostic of its topic is one constructor here (6 of 7 non-private); a new topic is a new problems type; L, no trait; `ExpressionSelection`, `WrittenFormRegistration` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 6 inherent methods, 0 trait methods (6 non-private counting trait methods). Takes from `ExpandProblems`: `not_a_definition`, `evaluated_definition`, `local_outside_body`, `macro_outside_def`, `empty_call`, `definition`.

**u02 `LocalModuleProblems`** (problems, `problems/local_module_problems.rs`)

- Responsibility: Words the diagnostics of local modules and libraries that hide each other.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `HiddenModuleWarnings`, `UsePath`.
- SOLID: S, words the diagnostics of local modules and libraries that hide each other; O, a new diagnostic of its topic is one constructor here (6 of 7 non-private); a new topic is a new problems type; L, no trait; `HiddenModuleWarnings`, `UsePath` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 6 inherent methods, 0 trait methods (6 non-private counting trait methods). Takes from `ExpandProblems`: `local_module_beside_library`, `module_outside_checkout`, `internal_module`, `unlisted_library`, `library_hides_local_module`, `test_module_hides_source_module`.

**u02 `MacroLimitProblems`** (problems, `problems/macro_limit_problems.rs`)

- Responsibility: Words the diagnostics of macro results and expansion limits.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `HeadExpansionRun`, `MacroOutput`, `MacroStep`, `OriginQueries`, `UnboundName`.
- SOLID: S, words the diagnostics of macro results and expansion limits; O, a new diagnostic of its topic is one constructor here (5 of 7 non-private); a new topic is a new problems type; L, no trait; `HeadExpansionRun`, `MacroOutput`, `problems/namespace_problems.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes from `ExpandProblems`: `macro_result`, `macro_call`, `expansion_too_deep`, `expansion_too_large`, `expansion_nests_too_deep`.

**u02 `ModuleProblems`** (problems, `problems/module_problems.rs`)

- Responsibility: Words the diagnostics of module paths and imports.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `MissingExport`, `ModuleLoad`, `WrittenModulePath`.
- SOLID: S, words the diagnostics of module paths and imports; O, a new diagnostic of its topic is one constructor here (5 of 7 non-private); a new topic is a new problems type; L, no trait; `MissingExport`, `ModuleLoad`, `modules/local_file_diagnosis.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes from `ExpandProblems`: `unknown_module`, `unreachable_module`, `reserved_module`, `missing_export`, `import_cycle`.

**u02 `RecurProblems`** (problems, `problems/recur_problems.rs`)

- Responsibility: Words the diagnostics of `recur` and `try` outside their place.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `expression/kernel/recur_check.rs`, `expression/kernel/try_check.rs`.
- SOLID: S, words the diagnostics of `recur` and `try` outside their place; O, a new diagnostic of its topic is one constructor here (4 of 7 non-private); a new topic is a new problems type; L, no trait; `expression/kernel/recur_check.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 4 inherent methods, 0 trait methods (4 non-private counting trait methods). Takes from `ExpandProblems`: `recur_outside_tail`, `recur_argument_count`, `try_outside_fn`, `recur_outside_fn`.

**u02 `ValuePositionProblems`** (problems, `problems/value_position_problems.rs`)

- Responsibility: Words the diagnostics of names used as values or patterns that cannot be.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `MacroValue`, `SymbolReference`.
- SOLID: S, words the diagnostics of names used as values or patterns that cannot be; O, a new diagnostic of its topic is one constructor here (5 of 7 non-private); a new topic is a new problems type; L, no trait; `MacroValue`, `SymbolReference`, `state/reports/type_note.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes from `ExpandProblems`: `type_in_value_note`, `form_as_value`, `macro_as_value`, `variant_as_value`, `ignored_binding_read`.

**u03 `AssociatedTypeProblems`** (problems, `problems/associated_type_problems.rs`)

- Responsibility: Words the diagnostics of associated types of an impl.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `ImplAssociatedTypes`.
- SOLID: S, words the diagnostics of associated types of an impl; O, a new diagnostic of its topic is one constructor here (3 of 7 non-private); a new topic is a new problems type; L, no trait; `ImplAssociatedTypes` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 3 inherent methods, 0 trait methods (3 non-private counting trait methods). Takes from `ExpandProblems`: `missing_associated_type`, `unknown_associated_type`, `duplicate_associated_type`.

**u03 `CompileTimeProblems`** (problems, `problems/compile_time_problems.rs`)

- Responsibility: Words the diagnostics of compile-time evaluation and documented terms.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `CompileTimeCheck`, `GlobalEvaluation`, `GlobalLowering`, `MacroClosureLookup`.
- SOLID: S, words the diagnostics of compile-time evaluation and documented terms; O, a new diagnostic of its topic is one constructor here (7 of 7 non-private); a new topic is a new problems type; L, no trait; `CompileTimeCheck`, `GlobalEvaluation`, `compile_time/documented_terms.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 7 inherent methods, 0 trait methods (7 non-private counting trait methods). Takes from `ExpandProblems`: `compile_time_cycle`, `undefined_documented_term`, `broken_definition`, `program_only`, `macro_program_only`, `broken_macro`, `not_at_compile_time`.

**u03 `FieldKeywordProblems`** (problems, `problems/field_keyword_problems.rs`)

- Responsibility: Words the diagnostics of field keywords and labeled calls.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `FieldKeyword`, `VariantCall`.
- SOLID: S, words the diagnostics of field keywords and labeled calls; O, a new diagnostic of its topic is one constructor here (5 of 7 non-private); a new topic is a new problems type; L, no trait; `FieldKeyword`, `VariantCall` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 5 inherent methods, 0 trait methods (5 non-private counting trait methods). Takes from `ExpandProblems`: `extra_field_keyword_value`, `missing_field_keyword_value`, `label_without_value`, `value_without_label`, `keyword_binder`.

**u03 `ImplProblems`** (problems, `problems/impl_problems.rs`)

- Responsibility: Words the diagnostics of signatures, derives and impls.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `DeriveDefinition`, `ImplDefinition`, `ImplMethods`, `TypeSignature`.
- SOLID: S, words the diagnostics of signatures, derives and impls; O, a new diagnostic of its topic is one constructor here (7 of 7 non-private); a new topic is a new problems type; L, no trait; `DeriveDefinition`, `ImplDefinition` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 7 inherent methods, 0 trait methods (7 non-private counting trait methods). Takes from `ExpandProblems`: `signature_target`, `derive_target`, `derive_trait`, `missing_method`, `extra_method`, `undeclared_method`, `generic_implementor`.

**u03 `WrittenTypeProblems`** (problems, `problems/written_type_problems.rs`)

- Responsibility: Words the diagnostics of written types.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `EnumDefinition`, `EnumVariant`, `FunctionType`, `NamePattern`, `NamedType`, `PatternSelection`, `ReferenceType`, `RustTraitImplementor`, `RustTypeLowering`, `StructDefinition`, `TypeApplication`, `TypeParameters`, and 4 more.
- SOLID: S, words the diagnostics of written types; O, a new diagnostic of its topic is one constructor here (7 of 7 non-private); a new topic is a new problems type; L, no trait; `EnumDefinition`, `EnumVariant`, `types/field_bound_form.rs` call its constructors, and the fixtures' snapshots pin the wording; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 7 inherent methods, 0 trait methods (7 non-private counting trait methods). Takes from `ExpandProblems`: `not_a_type`, `malformed_type`, `malformed_associated_value`, `parameters_on_name`, `mixed_variant_payload`, `bounded_lifetime`, `not_a_pattern`.

**u04 `DefinitionSaver`** (view, `state/saved/definition_saver.rs`)

- Responsibility: Takes the prelude's lowered definitions out of the expanded modules and encodes them.
- State: `&BindingArena`, the encoded items, the named bindings. Injected: `DefinitionSaver::new(arena)`.
- Bounds: none. Uses: none. Used by: `SavedDefinitions`.
- SOLID: S, takes the prelude's lowered definitions out of the expanded modules and encodes them; O, a question over its 3 fields is a method here (4 of 7 non-private); one over other fields is a new view; L, built by `DefinitionSaver::new(arena)`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 9 inherent methods, 0 trait methods (4 non-private counting trait methods).

**u04 `PendingDefinitions`** (existing, `state/saved/pending_definitions.rs`)

- Responsibility: The prelude definitions a program has not reached yet, restored when it reaches them.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `ProgramAssembly`.
- SOLID: S, the prelude definitions a program has not reached yet, restored when it reaches them; O, unchanged by this plan beyond its move to `state/saved/pending_definitions.rs`; it changes only when what it holds changes; L, no trait; `ProgramAssembly` use it by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**u04 `SavedDefinitions`** (owner, `state/saved/saved_definitions.rs`)

- Responsibility: Holds the saved prelude definitions and decodes one on demand.
- State: the saved items and their bindings. Injected: deserialized.
- Bounds: none. Uses: `DefinitionSaver`. Used by: `CompileTimeValues`.
- SOLID: S, holds the saved prelude definitions and decodes one on demand; O, a new question about its state is a method here (1 of 7 non-private today); past 7 it splits; L, `CompileTimeValues` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on `DefinitionSaver`; never on `Expansion` or `Expander`.
- Shape: 2 fields, 8 inherent methods, 0 trait methods (1 non-private counting trait methods).

**u04 `SavedTables`** (value, `state/saved/saved_tables.rs`)

- Responsibility: The definitions a prelude capture saves, by binding.
- State: entries and bindings. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `PreludeCapture`, `PreludeInstall`, `PreludeState`.
- SOLID: S, the definitions a prelude capture saves, by binding; O, a new case of what it describes is a variant or a field; `PreludeCapture`, `PreludeInstall` read it by name, so they change only for that case; L, plain data that `PreludeCapture`, `PreludeInstall`, `PreludeState` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods).

**u05 `PreludeTables`** (value, `state/modules/saved_prelude/prelude_tables.rs`)

- Responsibility: The serialized tables of a captured prelude, built or loaded.
- State: modules, bindings, names, origins, definitions, macros, globals, notes. Injected: `PreludeCapture`; `postcard`.
- Bounds: none. Uses: none. Used by: `PreludeCapture`, `PreludeState`.
- SOLID: S, the serialized tables of a captured prelude, built or loaded; O, a new case of what it describes is a variant or a field; `PreludeCapture`, `PreludeState` read it by name, so they change only for that case; L, plain data that `PreludeCapture`, `PreludeState` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 8 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**u05 `UnreadablePrelude`** (value, `state/modules/saved_prelude/unreadable_prelude.rs`)

- Responsibility: The error of a saved prelude that does not deserialize.
- State: `postcard::Error`. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `PreludeState`.
- SOLID: S, the error of a saved prelude that does not deserialize; O, a new case of what it describes is a variant or a field; `PreludeState` reads it by name, so they change only for that case; L, plain data that `PreludeState` holds by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 1 inherent method, 0 trait methods (0 non-private counting trait methods).

**u06 `ClauseReading`** (view, `views/declarations/clause_reading.rs`)

- Responsibility: Reads the key-value pairs of a `structural` clause and reports missing and repeated keys.
- State: the clause, the method parameters, the read pairs. Injected: `ClauseReading::read(shape, clause)`.
- Bounds: none. Uses: none. Used by: `StructuralTraits`.
- SOLID: S, reads the key-value pairs of a `structural` clause and reports missing and repeated keys; O, a question over its 3 fields is a method here (1 of 7 non-private); one over other fields is a new view; L, built by `ClauseReading::read(shape; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 3 fields, 8 inherent methods, 0 trait methods (1 non-private counting trait methods).

**u07 `ShapeOrigin`** (value, `shape/shape_origin.rs`)

- Responsibility: Says how a definition form was written: through which prelude macro and with which definer and template spelling.
- State: the form and its expansion origin. Injected: `Shape::origin`.
- Bounds: none. Uses: none. Used by: existing `Shape` (`shape.rs`).
- SOLID: S, says how a definition form was written: through which prelude macro and with which definer and template spelling; O, a new case of what it describes is a variant or a field; its builder read it by name, so they change only for that case; L, plain data that its builder hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (5 non-private counting trait methods).

**u07 `ShapeProblems`** (value, `shape/shape_problems.rs`)

- Responsibility: Words a malformed definition form with the help its shape gives.
- State: none. Injected: built by its user.
- Bounds: none. Uses: none. Used by: existing `Shape` (`shape.rs`).
- SOLID: S, words a malformed definition form with the help its shape gives; O, a new case of what it describes is a variant or a field; its builder read it by name, so they change only for that case; L, plain data that its builder hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 0 fields, 4 inherent methods, 0 trait methods (3 non-private counting trait methods).

**u08 `RecurArguments`** (view, `expression/kernel/recur_arguments.rs`)

- Responsibility: Checks `recur` inside a constructed value, a keyed form, a structure and call arguments.
- State: the tail position. Injected: `RecurCheck`.
- Bounds: none. Uses: none. Used by: `RecurForm`, existing `RecurCheck` (`recur_check.rs`).
- SOLID: S, checks `recur` inside a constructed value, a keyed form, a structure and call arguments; O, a question over its 1 field is a method here (1 of 7 non-private); one over other fields is a new view; L, built by `RecurCheck`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 6 inherent methods, 0 trait methods (1 non-private counting trait methods).

**u09 `CompileTimeChecks`** (owner, `state/values/compile_time_checks.rs`)

- Responsibility: Records which globals passed the compile-time check and which are macro helpers, from today's `GlobalTable`.
- State: the checks by binding. Injected: default, or filled by `PreludeInstall`.
- Bounds: none. Uses: none. Used by: `CompileTimeCheck`, `MacroCompilation`.
- SOLID: S, records which globals passed the compile-time check and which are macro helpers, from today's `GlobalTable`; O, a new question about its state is a method here (3 of 7 non-private today); past 7 it splits; L, `CompileTimeValues` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (3 non-private counting trait methods).

**u09 `FailedGlobals`** (owner, `state/values/failed_globals.rs`)

- Responsibility: Records the globals whose definition failed and answers whether a binding failed, from today's `GlobalTable`.
- State: the failed definitions by binding. Injected: default.
- Bounds: none. Uses: none. Used by: `DefinitionOverFailed`, `GlobalLowering`, `ValueDefinition`.
- SOLID: S, records the globals whose definition failed and answers whether a binding failed, from today's `GlobalTable`; O, a new question about its state is a method here (6 of 7 non-private today); past 7 it splits; L, `CompileTimeValues` holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 6 inherent methods, 0 trait methods (6 non-private counting trait methods).

**u10 `ModuleNoteLookup`** (view, `views/modules/module_note_lookup.rs`)

- Responsibility: Reads a module's notes under a key from the written notes and the prelude's.
- State: `&WrittenNotes`, `&PreludeNotes`. Injected: built by its user.
- Bounds: none. Uses: none. Used by: `DocumentedTermCheck`, `ModuleNotesFacet`.
- SOLID: S, reads a module's notes under a key from the written notes and the prelude's; O, a question over its 2 fields is a method here (1 of 7 non-private); one over other fields is a new view; L, built by its user; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 1 inherent method, 0 trait methods (1 non-private counting trait methods).

**u10 `PreludeNotes`** (owner, `state/modules/prelude_notes.rs`)

- Responsibility: The notes the saved prelude holds, decoded on demand, from today's `ModuleNotes`.
- State: the saved notes. Injected: `PreludeInstall`.
- Bounds: none. Uses: none. Used by: `ModuleNoteLookup`.
- SOLID: S, the notes the saved prelude holds, decoded on demand, from today's `ModuleNotes`; O, a new question about its state is a method here (3 of 7 non-private today); past 7 it splits; L, its group holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (3 non-private counting trait methods).

**u10 `WrittenNotes`** (owner, `state/modules/written_notes.rs`)

- Responsibility: The notes macro code adds to modules in this run, with their log for rollback and checkpoints, from today's `ModuleNotes`.
- State: the notes by module and key, the log. Injected: default.
- Bounds: none. Uses: none. Used by: `ModuleNoteLookup`.
- SOLID: S, the notes macro code adds to modules in this run, with their log for rollback and checkpoints, from today's `ModuleNotes`; O, a new question about its state is a method here (6 of 7 non-private today); past 7 it splits; L, its group holds it by its concrete type; its tests build it with `default()`; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 2 fields, 6 inherent methods, 0 trait methods (6 non-private counting trait methods).

**q01 `EntryScope`** (value, `session/entry_scope.rs`)

- Responsibility: Puts a form into the base and body scopes of a module.
- State: `&ModuleRecord`. Injected: `EntryScope::of(record)`.
- Bounds: none. Uses: none. Used by: `SessionEntries`, `SessionLowering`, `SessionReading`.
- SOLID: S, puts a form into the base and body scopes of a module; O, a new case of what it describes is a variant or a field; `SessionEntries`, `SessionLowering` read it by name, so they change only for that case; L, plain data that `SessionEntries`, `SessionLowering`, `SessionReading` hold by its concrete type; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).

**q01 `ExpansionSession`** (root, `session.rs`)

- Responsibility: A REPL, doc or test session over one `Expansion`: hands out a view for each kind of work and finishes into a `Program`.
- State: `expansion: Expansion<'s>`, `entry: ModuleId`. Injected: `Expander::open`.
- Asks: none. Uses: `Expansion`, `SessionSources`, `SessionReading`, `SessionLowering`, `SessionEntries`, `ProgramAssembly`. Used by: `Expander`.
- SOLID: S, a REPL, doc or test session over one `Expansion`: hands out a view for each kind of work and finishes into a `Program`; O, a new entry is a method here (6 of 7 non-private); the work it does is a request or a view; L, no trait; `Expander` call it by its concrete type; I, it asks nothing of the context; D, it depends on `Expansion` and on `SessionSources`, `SessionReading`, `SessionLowering`, `SessionEntries`, `ProgramAssembly`.
- Shape: 2 fields, 6 inherent methods, 0 trait methods (6 non-private counting trait methods). `new(expansion, entry)` (called by `Expander::open`), `sources(&mut self)`, `reading(&self)`, `lowering(&mut self)`, `entries(&mut self)`, `finish(self)`.

**q01 `SessionEntries`** (session view, `session/session_entries.rs`)

- Responsibility: Builds the generated entry functions of a REPL input, a test run and a task run.
- State: `expansion: &mut Expansion<'s>`, `entry: EntryScope`. Injected: `ExpansionSession::entries`.
- Asks: `BodyLowering`, `Current`, `DocumentedTermChecking`, `ExpansionContext`, `ModuleLoading`, `Source<BindingArena>`, `Source<ModuleNotes>`, `SourceModuleLoading`. Uses: `EntryScope`, `DiagnosticHandOver`, `ExpansionContext`, `ScopeHandlers`. Used by: `ExpansionSession`.
- SOLID: S, builds the generated entry functions of a REPL input, a test run and a task run; O, a new entry is a method here (3 of 7 non-private); the work it does is a request or a view; L, no trait; `ExpansionSession` call it by its concrete type; I, it asks `BodyLowering`, `Current`, `DocumentedTermChecking`, `ExpansionContext`, `ModuleLoading`, `Source<BindingArena>`, `Source<ModuleNotes>`, `SourceModuleLoading` of the concrete context; D, it depends on `Expansion` and on `EntryScope`, `DiagnosticHandOver`, `ExpansionContext`, `ScopeHandlers`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (3 non-private counting trait methods).

**q01 `SessionLowering`** (session view, `session/session_lowering.rs`)

- Responsibility: Lowers one expression in the entry module, a named module or the prelude, hides a type name behind a fresh scope, and collects the diagnostics.
- State: `expansion: &mut Expansion<'s>`, `entry: EntryScope`. Injected: `ExpansionSession::lowering`.
- Asks: `Current`, `ExpansionContext`, `ExpressionLowering`, `ModuleLoading`, `NameDefinition`, `RecoveredLowering`, `Source<Scopes>`, `SourceModuleLoading`. Uses: `EntryScope`, `DiagnosticHandOver`, `ExpansionContext`, `SourceFormScope`, `ScopeHandlers`. Used by: `ExpansionSession`.
- SOLID: S, lowers one expression in the entry module, a named module or the prelude, hides a type name behind a fresh scope, and collects the diagnostics; O, a new entry is a method here (5 of 7 non-private); the work it does is a request or a view; L, no trait; `ExpansionSession` call it by its concrete type; I, it asks `Current`, `ExpansionContext`, `ExpressionLowering`, `ModuleLoading`, `NameDefinition`, `RecoveredLowering`, `Source<Scopes>`, `SourceModuleLoading` of the concrete context; D, it depends on `Expansion` and on `EntryScope`, `DiagnosticHandOver`, `ExpansionContext`, `SourceFormScope`, `ScopeHandlers`.
- Shape: 2 fields, 7 inherent methods, 0 trait methods (5 non-private counting trait methods).

**q01 `SessionReading`** (session view, `session/session_reading.rs`)

- Responsibility: Answers a session's read-only questions: reads a source, whether a module is loaded, whether a span is a definition, a module's exported value, the binding a term names.
- State: `reading: ExpansionReading<'a, 's>`, `entry: EntryScope`. Injected: `ExpansionSession::reading(&self)`, from `Expansion::reading`.
- Asks: none. Uses: `Bindings`, `EntryScope`, `ExpansionReading`, `TermLookup`. Used by: `ExpansionSession`.
- SOLID: S, answers a session's read-only questions: reads a source, whether a module is loaded, whether a span is a definition, a module's exported value, the binding a term names; O, a new entry is a method here (5 of 7 non-private); the work it does is a request or a view; L, no trait; `ExpansionSession` call it by its concrete type; I, it asks nothing of the context; D, it depends on `Expansion` and on `EntryScope`, `TermLookup`, `Bindings`.
- Shape: 2 fields, 6 inherent methods, 0 trait methods (5 non-private counting trait methods).

**q01 `SessionSources`** (view, `session/session_sources.rs`)

- Responsibility: Adds the session's source texts to the source map.
- State: `sources: &mut SourceMap`. Injected: `ExpansionSession::sources`, from the `ModuleGraph`'s map.
- Bounds: none. Uses: none. Used by: `ExpansionSession`.
- SOLID: S, adds the session's source texts to the source map; O, a question over its 1 field is a method here (2 of 7 non-private); one over other fields is a new view; L, built by `ExpansionSession::sources`; its users hold the concrete view, so there is no trait to substitute; I, it names no request; D, it depends on values and owner types only; never on `Expansion` or `Expander`.
- Shape: 1 field, 2 inherent methods, 0 trait methods (2 non-private counting trait methods).

**z03 `Expander`** (root, `mod.rs`)

- Responsibility: The stage's public entry points: build an `Expansion`, expand a program, open a session, evaluate, classify and survey REPL input; each entry builds or takes the `Expansion`, asks one request and hands the groups on.
- State: `expansion: Expansion<'s>`. Injected: `new(sources, module_sources)`, `with_prelude(sources, module_sources, prelude)`.
- Asks: `SourceModuleLoading`. Uses: `Expansion`, `ProgramAssembly`, `DiagnosticHandOver`, `InputClassification`, `SurveyedInputs`, `ExpansionSession`. Used by: the CLI and the tests (public API).
- SOLID: S, the stage's public entry points: build an `Expansion`, expand a program, open a session, evaluate, classify and survey REPL input; each entry builds or takes the `Expansion`, asks one request and hands the groups on; O, a new entry is a method here (7 of 7 non-private); the work it does is a request or a view; L, no trait; the CLI and the tests call it by its concrete type; I, it asks `SourceModuleLoading` of the concrete context; D, it depends on `Expansion` and on `ProgramAssembly`, `DiagnosticHandOver`, `InputClassification`, `SurveyedInputs`, `ExpansionSession`.
- Shape: 1 field, 7 inherent methods, 0 trait methods (7 non-private counting trait methods). From s04 to z03 it is `Expander<'s, E = Expansion<'s>>` with fields `expansion: E` and `sources: PhantomData<&'s mut SourceMap>`: the public impl on `Expander<'s>` owns the `Expansion`, and every method not yet moved sits on `impl Expander<'s, &mut Expansion<'s>>`, built by `Expander::over(expansion)`. z03 drops the parameter and the marker.
- Takes: `classify` (5), `new` (22), `evaluating` (1), `with_prelude` (18), `expand` (4), `survey` (7), `open` (25).

## 10. The requests

Each request is one type with one handler for `Expansion`. "Users" counts the objects that name it, of 311 (round 6's counts; the requests did not change). "Temporary handler" is the span of builds where a one-line handler calls the `Expander` method still in place (section 11.2).

| Request | Sort | Answer | Handler (file) | Value in | Users | Final handler | Temporary handler |
| --- | --- | --- | --- | --- | ---: | --- | --- |
| `BinderLowering` | lowering | `Result<core::Binder, Diagnostic>` | `LoweringHandlers` (`expansion/lowering/lowering_handlers.rs`) | `requests/lowering/binder_lowering.rs` | 4 | b01 | v12 to b01 |
| `BodyItemLowering` | lowering | `Result<Vec<BodyItem>, Diagnostic>` | `BodyItemSelection` (`expansion/lowering/body_item_selection.rs`) | `requests/lowering/body_item_lowering.rs` | 1 | b01 | - |
| `BodyLowering` | lowering | `Result<Block, Diagnostic>` | `LoweringHandlers` (`expansion/lowering/lowering_handlers.rs`) | `requests/lowering/body_lowering.rs` | 6 | b01 | m15 to b01 |
| `BoundLowering` | lowering | `Result<TypeBound, Diagnostic>` | `LoweringHandlers` (`expansion/lowering/lowering_handlers.rs`) | `requests/lowering/bound_lowering.rs` | 4 | t03 | v09 to t03 |
| `CompileTimeChecking` | compile_time | `Result<(), Diagnostic>` | `CompileTimeHandlers` (`expansion/runs/compile_time_handlers.rs`) | `requests/compile_time/compile_time_checking.rs` | 1 | c02 | x05 to c02 |
| `Current` | current | `&'a ExpansionContext` | `SourceHandlers` (`expansion/sources.rs`) | `requests/current.rs` | 11 | s04 | - |
| `DefinitionDeclaring` | modules | `Result<TopLevelItem<C>, Diagnostic>` | `TopLevelSelection` (`expansion/lowering/top_level_selection.rs`) | `requests/modules/definition_declaring.rs` | 2 | m26 | - |
| `DocumentedTermChecking` | compile_time | `()` | `CompileTimeHandlers` (`expansion/runs/compile_time_handlers.rs`) | `requests/compile_time/documented_term_checking.rs` | 2 | c03 | m28 to c03 |
| `EvaluatedGlobal` | compile_time | `Result<Value, Diagnostic>` | `CompileTimeHandlers` (`expansion/runs/compile_time_handlers.rs`) | `requests/compile_time/evaluated_global.rs` | 2 | c01 | - |
| `ExpansionLowering` | macros | `Result<Expr, Diagnostic>` | `MacroHandlers` (`expansion/runs/macro_handlers.rs`) | `requests/macros/expansion_lowering.rs` | 2 | x03 | - |
| `ExpansionPlacing` | view | `ExpansionPlacement<'a>` | `MacroViewHandlers` (`expansion/views/macros.rs`) | `views/macros/expansion_placing.rs` | 1 | x01 | - |
| `ExpressionLowering` | lowering | `Result<Expr, Diagnostic>` | `ExpressionSelection` (`expansion/lowering/expression_selection.rs`) | `requests/lowering/expression_lowering.rs` | 9 | e06 | m15 to e06 |
| `FailedBodyBinding` | failed | `Vec<BodyItem>` | `FailureHandlers` (`expansion/runs/failure_handlers.rs`) | `requests/failed/failed_body_binding.rs` | 2 | n02 | - |
| `FailedDefinitionBinding` | failed | `Result<(), Diagnostic>` | `FailureHandlers` (`expansion/runs/failure_handlers.rs`) | `requests/failed/failed_definition_binding.rs` | 2 | n02 | m26 to n02 |
| `HeadExpansion` | macros | `Result<Form, Diagnostic>` | `MacroHandlers` (`expansion/runs/macro_handlers.rs`) | `requests/macros/head_expansion.rs` | 2 | x03 | m26 to x03 |
| `HeadLowering` | lowering | `Result<DefinitionHead, Diagnostic>` | `LoweringHandlers` (`expansion/lowering/lowering_handlers.rs`) | `requests/lowering/head_lowering.rs` | 5 | t03 | v10 to t03 |
| `ImplementorBinding` | view | `ImplementorBinders<'a>` | `DeclarationViewHandlers` (`expansion/views/declarations.rs`) | `views/declarations/implementor_binding.rs` | 1 | m09 | - |
| `ImplementorLowering` | lowering | `Result<TypeExpr, Diagnostic>` | `LoweringHandlers` (`expansion/lowering/lowering_handlers.rs`) | `requests/lowering/implementor_lowering.rs` | 1 | t02 | m10 to t02 |
| `ImportBinding` | operations | `Result<BindingId, Diagnostic>` | `NameViewHandlers` (`expansion/views/names.rs`) | `requests/operations/import_binding.rs` | 3 | n05 | m18 to n05 |
| `Importing` | modules | `Result<(), Diagnostic>` | `ModuleHandlers` (`expansion/runs/module_handlers.rs`) | `requests/modules/importing.rs` | 2 | l03 | m16 to l03 |
| `Interpretation` | macros | `Result<Value, Diagnostic>` | `InterpreterRun` (`expansion/host/interpreter_run.rs`) | `requests/macros/interpretation.rs` | 3 | x02 | - |
| `LambdaLowering` | lowering | `Result<Expr, Diagnostic>` | `LoweringHandlers` (`expansion/lowering/lowering_handlers.rs`) | `requests/lowering/lambda_lowering.rs` | 4 | e03 | m21 to e03 |
| `LoweredGlobal` | compile_time | `Result<Rc<Expr>, Diagnostic>` | `CompileTimeHandlers` (`expansion/runs/compile_time_handlers.rs`) | `requests/compile_time/lowered_global.rs` | 3 | c01 | m13 to c01 |
| `MacroAnswer` | macros | `Option<BindingId>` | `MacroHandlers` (`expansion/runs/macro_handlers.rs`) | `requests/macros/macro_answer.rs` | 1 | n03 | m12 to n03 |
| `MacroApplication` | macros | `Result<Form, Diagnostic>` | `MacroHandlers` (`expansion/runs/macro_handlers.rs`) | `requests/macros/macro_application.rs` | 4 | x03 | n02 to x03 |
| `MacroClosureRequest` | macros | `Result<Rc<Closure>, Diagnostic>` | `MacroHandlers` (`expansion/runs/macro_handlers.rs`) | `requests/macros/macro_closure_request.rs` | 1 | x05 | x02 to x05 |
| `MacroInputReading` | view | `MacroInput<'a>` | `MacroViewHandlers` (`expansion/views/macros.rs`) | `views/macros/macro_input_reading.rs` | 1 | x01 | - |
| `MacroOutputAdmission` | view | `MacroOutput<'a>` | `MacroViewHandlers` (`expansion/views/macros.rs`) | `views/macros/macro_output_admission.rs` | 1 | x01 | - |
| `ModuleBodyRequest` | modules | `()` | `ModuleHandlers` (`expansion/runs/module_handlers.rs`) | `requests/modules/module_body_request.rs` | 1 | m28 | - |
| `ModuleLoading` | modules | `Result<ModuleId, Diagnostic>` | `ModuleHandlers` (`expansion/runs/module_handlers.rs`) | `requests/modules/module_loading.rs` | 8 | l02 | s04 to l02 |
| `NameDefinition` | operations | `Result<BindingId, Diagnostic>` | `NameViewHandlers` (`expansion/views/names.rs`) | `requests/operations/name_definition.rs` | 16 | n05 | m02 to n05 |
| `NameResolution` | view | `NameResolver<'a>` | `NameViewHandlers` (`expansion/views/names.rs`) | `views/names/name_resolution.rs` | 35 | v01 | - |
| `OriginLookup` | view | `OriginQueries<'a>` | `MacroViewHandlers` (`expansion/views/macros.rs`) | `views/macros/origin_lookup.rs` | 12 | v06 | - |
| `PatternLowering` | lowering | `Result<Pattern, Diagnostic>` | `PatternSelection` (`expansion/lowering/pattern_selection.rs`) | `requests/lowering/pattern_lowering.rs` | 2 | p02 | - |
| `PendingMacroCompilation` | macros | `Result<(), Diagnostic>` | `MacroHandlers` (`expansion/runs/macro_handlers.rs`) | `requests/macros/pending_macro_compilation.rs` | 2 | x05 | m28 to x05 |
| `RecoveredLowering` | lowering | `Result<Expr, Diagnostic>` | `ExpressionSelection` (`expansion/lowering/expression_selection.rs`) | `requests/lowering/recovered_lowering.rs` | 19 | e06 | v12 to e06 |
| `Source<T>` | source | `&'a mut T` | `SourceHandlers` (`expansion/sources.rs`) | `requests/source.rs` | section 4.3 | s04 | - |
| `SourceModuleLoading` | modules | `ModuleId` | `ModuleHandlers` (`expansion/runs/module_handlers.rs`) | `requests/modules/source_module_loading.rs` | 7 | l02 | s04 to l02 |
| `StructuralTraitChecking` | operations | `Result<(), Diagnostic>` | `DeclarationViewHandlers` (`expansion/views/declarations.rs`) | `requests/operations/structural_trait_checking.rs` | 1 | m25 | - |
| `TrialExpansion` | macros | `Result<Form, Diagnostic>` | `MacroHandlers` (`expansion/runs/macro_handlers.rs`) | `requests/macros/trial_expansion.rs` | 4 | x03 | n03 to x03 |
| `TypeLowering` | lowering | `Result<TypeExpr, Diagnostic>` | `TypeSelection` (`expansion/lowering/type_selection.rs`) | `requests/lowering/type_lowering.rs` | 21 | t03 | v10 to t03 |
| `TypeParameterLowering` | lowering | `Result<Vec<core::TypeBinder>, Diagnostic>` | `LoweringHandlers` (`expansion/lowering/lowering_handlers.rs`) | `requests/lowering/type_parameter_lowering.rs` | 3 | t03 | v09 to t03 |
| `TypeVariableReading` | view | `WrittenTypeVariables<'a>` | `DeclarationViewHandlers` (`expansion/views/declarations.rs`) | `views/declarations/type_variable_reading.rs` | 1 | m09 | - |

## 11. The migration

### 11.1 How each build keeps the output

Every build moves code into the file the tree of section 8 names for it and changes no output. Each carries five criteria:

1. Its objects exist in their files with the state, injection and collaborators of section 9.2 and take the functions the appendix assigns to the build; no method of those names is left on `Expander`. No function it moves reads a field of `Expander`. Every existing file it touches moves to its place in the tree.
2. `cargo xtask design-rules` passes with no rise: each new object is at or under its counts in section 9.1, `Expander` at or under section 11.5, and no file joins a module cycle. Every function it moves has at most 3 arguments and no `bool` parameter (section 11.3). `cargo xtask file-sizes` passes and every file it creates holds at most 150 production lines.
3. Before the move, the mutants of the moved functions run as the Mutants section of `docs/pull-requests.md` says; each survivor gets a test or is shown not to change behavior. rm-cd95 kills the survivors of `module_body.rs` before slice 1.
4. The light stage tests and the `Heavy tests` workflow pass and no file under `tests/snapshots/` changes.
5. Every registry match it adds or edits is exhaustive with no catch-all, and every form or kind it adds has a unit test with a fixture context that handles only its bounds.

### 11.2 The context during the migration

The four state builds come first. s01 gathers the five context fields into `ExpansionContext`. s02 makes the groups that take `ExpansionTables` apart, `ProgramBindings`, `MacroRecords`, `CompileTimeValues`, `TypeDeclarations` and `ModuleGraph`, in one build, because each part of `tables` must leave together for `Expander`'s field count not to rise. s03 makes `Reports`, `FailedDefinitions`, `ExpansionLimits` and `SessionRecords`. Until a group's owner moves (`DeclaredTraits` in m04, `MacroTable` in v06 and so on), the group field holds today's map. `Expander`'s fields fall 25 → 21 (s01) → 17 (s02) → 11 (s03) → 2 (s04) → 1 (z03).

s04 makes `Expansion` hold the nine groups and the context and the requests' traits, `Source`, `Current`, `SourceHandlers` and `ScopeHandlers`. `Expander` becomes:

```rust
pub struct Expander<'s, E = Expansion<'s>> {
    expansion: E,
    sources: PhantomData<&'s mut SourceMap>,
}

impl<'s> Expander<'s> {
    pub fn new(sources: &'s mut SourceMap, module_sources: ModuleSources) -> Self { /* Expansion::new */ }
    pub fn expand(mut self, path: ModulePath, entry: SourceId) -> Result<Program, Diagnostics> {
        let entry = Expander::over(&mut self.expansion).load_source_module(path, &[entry]);
        self.into_program(entry)
    }

    fn into_program(self, entry: ModuleId) -> Result<Program, Diagnostics> {
        /* today's body, moving self.expansion.<group>.<owner> out by value, until z01 */
    }
}

impl<'e, 's> Expander<'s, &'e mut Expansion<'s>> {
    fn over(expansion: &'e mut Expansion<'s>) -> Self { /* ... */ }
    // every method not yet moved, reading self.expansion.<group>
}
```

`Expansion` is a `pub` struct, not re-exported, with no public field or method: `Expander` is `pub` and names it as its default parameter, which a `pub(in crate::expand)` type cannot be, while nothing outside the stage can name or reach it. The methods that consume `self` (`into_program`, today in `mod.rs`) stay on `impl<'s> Expander<'s>`, the owned form, until their build. Every `impl Expander<'_>` header in the 24 files becomes `impl<'e, 's> Expander<'s, &'e mut Expansion<'s>>`, and every field path gains its group. `over` is private to `mod.rs` and visible to its child modules, so the non-private count does not rise; s04 moves `capture_prelude` out as `over` comes in, so the method count does not rise either. The same build moves the prelude off `Expander`: `PreludeInstall` (in `expansion/`) takes `PreludeState::install`, `PreludeCapture` and `PreludeBuild` (in `prelude/`) take `capture_prelude` and `PreludeState::build`, and `PreludeSnapshot` holds the loaded prelude in `ModuleGraph`. They come together because `PreludeState` must stop naming `Expander` in the build where `expansion.rs` starts holding it, or the new file would join today's cycle between `mod.rs` and `prelude_state.rs`.

m11 adds `KernelFormKind`, `DeclaredDefinition`, `TopLevelItem`, `BodyPlace`, `LoweringRound` and `WrittenDefinition`, and one variant `PendingItem::Declared(Box<dyn DeclaredDefinition<Expansion>>)` beside today's. Each kind build from m12 to m25 changes its arm of the unmoved `register_definition` to call the kind's `at_top_level` and turn `TopLevelItem::Declared` into `PendingItem::Declared`, and removes the kind's own `PendingItem` variant and `lower_pending` arm. m26 replaces `PendingItem` with `TopLevelItem` and moves the dispatch to `KernelForms`.

Until u01 to u03 split `ExpandProblems`, moved code calls today's `ExpandProblems` functions; each u-build changes those calls to the problems type that takes them. s04 is the largest build, and mechanical: 24 impl headers and about 420 field paths; the unit tests that call `Expander` methods on an owned `Expander` (`globals.rs:282`, `session.rs:341`) call them through `Expander::over(&mut expansion)`, which a child module's tests can reach.

From s04 every handler is written for `Expansion`. A form moved before the final handler of a recursive request it asks needs that request answered already: for that span a temporary handler sits in the root-level file of the `Expander` method it calls, as one line, `Expander::over(expansion).lower_type(self.form)`. A view request has no temporary handler: its view and its handler come in the build that the first user needs, which is why slice 1 pulls 12 builds of views, values and owners (v01 to v12) ahead of the forms that use them. `KernelForms` comes in m26, when the module body's registration moves; until a kernel form moves, its arm names `UnmovedKernelForm`, whose three methods forward to the `Expander` methods that still lower it, and each later build that moves a form changes that arm. `InterpreterRun` runs the interpreter with `Expander::over(expansion)` as the host until h02 makes `MacroHost`. z03 drops `E`, the marker and `over`.

**What else s04 rewrites.** Besides the 24 impl files, s04 changes the seven holders of section 7.3 to hold `&mut Expansion`, and the test lines of section 7.3 to read through `Source<T>`, `reading()` or `into_groups()`. It adds the two handoffs, `ExpansionGroups` and `ExpansionReading`, and `Source<PreludeSnapshot>`, through which `Expander::with_prelude` holds the loaded prelude. `Expansion`'s fields are `pub(in crate::expand)` from s04 and lose their visibility in z03.

s02 also changes the one function outside `Expander` that takes `&ExpansionTables`, `IncludesClause::check_included_path`, to take the trait-path map and the arena.

**The saved prelude keeps its bytes.** Today `PreludeState` serializes `tables: ExpansionTables` with postcard, which writes a struct's fields one after another with no framing. s02 replaces that field with five, in this order: `ProgramBindings` (scopes, binding table, arena), `MacroRecords` (macro table, origins, answering macros; its read-back `saved` field `#[serde(skip)]` and last), `TypeDeclarations` (trait paths, structural path claims, enum variants and variant fields, trait methods), `CompileTimeValues` (the global table; the rest skipped and last) and `SavedModules` (module notes, expanded modules in load order). Today's 15 fields of `ExpansionTables` fall into exactly these five runs, so the bytes do not change. s02 adds a criterion: `$OUT_DIR/prelude-state.bin` is compared byte for byte with the file main's build writes. Every later build that changes a serialized owner's type (m04, m05, m06, v03, v06, u09, u10) carries the same criterion.

**Temporary handlers name what they reach.** The last column of the table below names the object whose functions the temporary handler calls through `Expander::over`. `check_design.py` uses it: every call from an object moved before the function it calls must go through a request in the caller's bounds whose temporary handler is live at the caller's build and reaches the callee's owner, or come from a concrete object, which calls `Expander::over` itself.

Temporary handlers, in the order they appear:

| Request | First asked in | By | Final handler in | Reaches |
| --- | --- | --- | --- | --- |
| `ModuleLoading` | s04 | `PreludeCapture` | l02 | `ModuleLoad` |
| `SourceModuleLoading` | s04 | `PreludeCapture` | l02 | `SourceModuleLoad` |
| `NameDefinition` | m02 | `EnumConstructorName` | n05 | `NameDefiner` |
| `BoundLowering` | v09 | `WrittenTypeBinder` | t03 | `BoundSelection` |
| `TypeParameterLowering` | v09 | `HeadForm` | t03 | `TypeParameters` |
| `HeadLowering` | v10 | `RustTypeLowering` | t03 | `HeadForm` |
| `TypeLowering` | v10 | `RustTypeLowering` | t03 | `TypeSelection` |
| `BinderLowering` | v12 | `MisplacedDef` | b01 | `WrittenBinder` |
| `RecoveredLowering` | v12 | `MisplacedDef` | e06 | `ExpressionSelection` |
| `ImplementorLowering` | m10 | `RustTraitEntries` | t02 | `RustTraitImplementor` |
| `MacroAnswer` | m12 | `TypeSignature` | n03 | `AnsweringMacroSearch` |
| `LoweredGlobal` | m13 | `ValueDefinition` | c01 | `GlobalLowering` |
| `BodyLowering` | m15 | `TextViewForm` | b01 | `Body` |
| `ExpressionLowering` | m15 | `MismatchHelpForm` | e06 | `ExpressionSelection` |
| `Importing` | m16 | `UseDefinition` | l03 | `Import` |
| `ImportBinding` | m18 | `StructDefinition` | n05 | `ImportBinder` |
| `LambdaLowering` | m21 | `TraitDefault` | e03 | `FunctionForm` |
| `FailedDefinitionBinding` | m26 | `WrittenFormRegistration` | n02 | `FailedDefiners` |
| `HeadExpansion` | m26 | `WrittenFormRegistration` | x03 | `HeadExpansionRun` |
| `DocumentedTermChecking` | m28 | `ModuleBodyExpansion` | c03 | `DocumentedTermCheck` |
| `PendingMacroCompilation` | m28 | `ModuleBodyExpansion` | x05 | `MacroCompilation` |
| `MacroApplication` | n02 | `FailedDefiners` | x03 | `MacroApplicationRun` |
| `TrialExpansion` | n03 | `AnsweringMacroSearch` | x03 | `TrialExpansionRun` |
| `MacroClosureRequest` | x02 | `MacroStep` | x05 | `MacroClosureLookup` |
| `CompileTimeChecking` | x05 | `MacroCompilation` | c02 | `CompileTimeCheck` |

### 11.3 Signatures each build fixes

A moved function is a new subject of `cargo xtask design-rules`. These 28 take more than 3 arguments today; each build fixes the ones it moves without changing output. None takes a `bool`.

| Function | Arguments today | New owner | Build | After |
| --- | ---: | --- | --- | --- |
| `define_variant` | 4 | `EnumConstructorName` | m02 | `EnumConstructorName::binder(variant_name)`; `EnumDefinition::at_top_level` defines it through `NameDefiner` |
| `lower_enum_rust` | 5 | `EnumRustClause` | m03 | `EnumRustClause::lower(binders, variants, name)`: shape and items are fields |
| `check_enum_rust_template` | 5 | `EnumRustClause` | m03 | `check_template(variants, rust, parameters)` |
| `lower_rust_trait_entry` | 4 | `RustTraitEntries` | m10 | `RustTraitEntries::lower_entry(context, entry)`: shape, scope and the lowered entries are fields |
| `register_definition` | 4 | `KernelForms` | m26 | the arms of `KernelForms` with `AtTopLevel`; `WrittenDefinition` carries the definition form, the form and the module, and `AtTopLevel` carries it with the use sites |
| `register_other_definition` | 4 | `KernelForms` | m26 | merged into the one match of `KernelForms` |
| `lower_def` | 4 | `ValueDefinition` | m13 | `ValueDefinition::lower(self, context, core)`: binding, annotation and span are fields |
| `export_name` | 4 | `ExportDefinition` | m17 | `ExportDefinition::export_name(context, name, core)`: the module is a field |
| `define_associated_types` | 4 | `TraitHeader` | m21 | `TraitHeader::define_associated_types(context)`: shape and scope are fields |
| `lower_trait_default` | 6 | `TraitDefault` | m21 | `TraitDefault::lower(context, core)`: `DefaultMethod` carries parameters, method, body and scheme |
| `trait_method_scheme` | 5 | `TraitMethodLowering` | m22 | `TraitMethodLowering::scheme(signature, span)`: the trait shape is a field |
| `lower_impl_associated` | 6 | `ImplAssociatedTypes` | m23 | `ImplAssociatedTypes::lower(context, entries)`: `ImplShape` is a field |
| `lower_associated_entry` | 4 | `ImplAssociatedTypes` | m23 | `lower_entry(context, entry)` |
| `report_missing_methods` | 4 | `ImplMethods` | m23 | `ImplMethods::report_missing(context)`: the implemented list is a field |
| `lower_impl_method` | 4 | `ImplMethods` | m23 | `ImplMethods::lower_method(context, method, core)` |
| `register_written_form` | 4 | `WrittenFormRegistration` | m26 | `WrittenFormRegistration::register(context, form)`: use sites, splice queue and declared list are fields |
| `register_spliced_forms` | 4 | `WrittenFormRegistration` | m26 | `register_spliced(context)`: the splice queue is a field |
| `register_spliced_form` | 4 | `WrittenFormRegistration` | m26 | `register_spliced_form(context, form)` |
| `register_top_level` | 4 | `WrittenFormRegistration` | m26 | `register_top_level(context, form)` |
| `lower_pending_group` | 4 | `ModuleBody` | m27 | `ModuleBody::lower_round(context, round, core)`: module and declared list are fields |
| `register_source_form` | 4 | `ModuleBody` | m27 | `ModuleBody::register_source_form(context, form)`: module, use sites and budgets are fields |
| `define` | 5 | `NameDefiner` | n05 | `NameDefiner::define(binder, declaration, site: DefinitionPhase)`: phase and use sites in one value |
| `bind_failed_name` | 4 | `FailedDefiners` | n02 | `FailedDefiners::bind_name(context, name, declaration)`: the module is a field |
| `lower_rust_type_clauses` | 4 | `RustTypeLowering` | v10 | `RustTypeLowering::lower_clauses(context, clauses)`: parameters are a field |
| `introduce_within_budget` | 5 | `MacroOutput` | x01 | `MacroOutput::introduce(output: AdmittedOutput, span)`: form, introduction and counted forms in one value |
| `import_names` | 5 | `Import` | l03 | `Import::import_names(context, request: ImportRequest)` |
| `import_name` | 4 | `ImportedName` | l03 | `ImportedName::bind(request: ImportRequest, name)` |
| `missing_export` | 4 | `MissingExport` | l03 | `MissingExport::diagnostic(request: ImportRequest, name)` |


### 11.4 Order

Slice 1 is `module_body.rs` and comes first, after rm-cd95. Its 44 builds run s01 to s04 (the state and the context), then the views, values and owners the module body's forms use (v01 to v12), then the module body's functions (m01 to m28); the order places v09, v10, v11, v12 among the first m-builds, after the owners they read (`FormHead` reads `DeclaredEnums`, built in m05). Later slices follow. A slice's builds need not be consecutive: e06 comes after x04 because `Call` uses `MacroValue`, b01 after e06 because a body lowers through `ExpressionLowering`, and n05 after l01 because `NameDefiner` reads `ImportingModule`. Each build runs after the one before it merges. rm-bde3 comes after the last build.

`check_design.py` checks the order object by object and call by call. An object may name another that a later build moves only under one of these rules, each a fact of section 11.2; it prints how many uses each rule covers (124 in all):

1. A group's field holds today's type until its owner moves (11 uses).
2. Moved code calls today's `ExpandProblems` until u01 to u03 split it (56).
3. A handlers or registry object gains each impl with its request or form; `KernelForms` names `UnmovedKernelForm` until a form moves (39).
4. A u-build carves the object out of a type that holds its code today (14).
5. The type exists today (2).
6. A concrete object calls the unmoved method through `Expander::over` (2).

Any other use of an object built later is a missing prerequisite: 0.

| Slice | Takes | Concern | Builds |
| ---: | --- | --- | --- |
| 1 | `module_body.rs`, and the views, values and owners it asks from `names.rs`, `introduced.rs`, `failed_definition.rs`, `type_expr.rs`, `rust_clauses.rs`, `rust_type.rs`, `expression.rs`, `misplaced_definition.rs`, `macro_call.rs`, `top_level_form.rs`, `module_loading.rs`, `prelude_state.rs` | the state, the context, the module body | s01 to s04, v01 to v12, m01 to m28 (44) |
| 2 | `failed_definition.rs`, `names.rs`, `defining_call.rs`, the lookups of `host.rs` | failed definitions, answering macros, the host's lookups, name definition | n01 to n05 |
| 3 | `type_expr.rs`, `type_parameters.rs` | written types | t01 to t03 |
| 4 | `rust_clauses.rs` | Rust leaf clauses | r01 |
| 5 | `expression.rs` (patterns) | patterns | p01, p02 |
| 6 | `expression.rs` (expression forms), `field_keyword.rs` | expression forms | e01 to e06 |
| 7 | `macro_call.rs`, `macro_function.rs`, `top_level_form.rs` | the macro step | x01 to x05 |
| 8 | `expression.rs` (body) | body items | b01 |
| 9 | `globals.rs`, `compile_time_check.rs`, the documented terms of `mod.rs` | compile-time values | c01 to c03 |
| 10 | `module_loading.rs` | loading and importing modules | l01 to l03 |
| 11 | `host.rs`, `interpret/` | the interpreter's host | h01, h02 |
| 12 | `mod.rs`, `classified_form.rs`, `module_survey.rs` | the program assembly and input classification | z01, z02 |
| 13 | `problems.rs`, `saved_definitions.rs`, `prelude_state.rs`, `structural_traits.rs`, `shape.rs`, `recur_check.rs`, `globals.rs`, `module_notes.rs` | files over 150 lines and owners over 7 public methods | u01 to u10 |
| 14 | `session.rs`, `mod.rs` | the session's views and the composition root | q01, z03 |

h01 makes the interpreter generic over its host and changes `Host` to lending methods, with `Expander::over(expansion)` still the host; h02 moves the 32 host functions to `MacroHost` and its facets.

### 11.5 Every build, with `Expander`'s count after it

The inherent count starts at 373 (95 non-private) on `59561cea0`, counting the one `#[cfg(test)]` helper; `migration_counts.py` recomputes every row from the appendix. From s04 to z03 it includes the private `over`. Until h01 `Expander<'s, &mut Expansion>` also implements `Host` and its eight facets (32 trait functions); from h01 to h02, `Host`, `HostDispatch` and the facets (27).

| Build | Slice | Objects | Final handlers added | `Expander` functions moved | `Expander` inherent after | Non-private after | Temporary handlers after |
| --- | ---: | --- | --- | ---: | ---: | ---: | ---: |
| s01 | 1 | `ExpansionContext` | - | 0 | 373 | 95 | 0 |
| s02 | 1 | `CompileTimeValues`, `ExpandedModules`, `MacroRecords`, `ModuleGraph`, `ProgramBindings`, `SavedModules`, `TypeDeclarations` | - | 1 | 372 | 95 | 0 |
| s03 | 1 | `DefParts`, `ExpansionLimits`, `FailedDefinitions`, `RejectedDefinitions`, `Reports`, `SessionRecords` | - | 0 | 372 | 95 | 0 |
| s04 | 1 | `Current`, `Expansion`, `ExpansionGroups`, `ExpansionReading`, `Handled`, `LonePreludeModule`, `ModuleLoading`, `PreludeBuild`, `PreludeCapture`, `PreludeInstall`, `PreludeSnapshot`, `PreludeState`, `ProjectFileModule`, `Request`, `SavedPrelude`, `ScopeChange`, `ScopeHandlers`, `Source`, `SourceHandlers`, `SourceModuleLoading` | `Current`, `Source<T>` | 1 | 372 | 95 | 2 |
| v01 | 1 | `Bindings`, `NameResolution`, `NameResolver`, `NameViewHandlers`, `OriginQueries`, `UnboundName` | `NameResolution` | 12 | 360 | 85 | 2 |
| v02 | 1 | `DuplicateDefinitions`, `FailedMacroUse`, `HiddenKernelType` | - | 1 | 359 | 84 | 2 |
| v03 | 1 | `AnsweringMacros` | - | 0 | 359 | 84 | 2 |
| v04 | 1 | `TypePlaceholders` | - | 1 | 358 | 83 | 2 |
| v05 | 1 | `EnumRustTemplate`, `TypeTemplate`, `UnsizedParameters` | - | 8 | 350 | 81 | 2 |
| v06 | 1 | `MacroHead`, `MacroTable`, `MacroViewHandlers`, `OriginLookup` | `OriginLookup` | 2 | 348 | 80 | 2 |
| v07 | 1 | `SourceFormScope` | - | 4 | 344 | 76 | 2 |
| v08 | 1 | `SourceFiles` | - | 4 | 340 | 76 | 2 |
| m01 | 1 | `RustTraitEntryKind` | - | 6 | 334 | 76 | 2 |
| m02 | 1 | `AssociatedTypeEntry`, `DefinitionHead`, `EnumConstructorName`, `NameDefinition` | - | 3 | 331 | 76 | 3 |
| v09 | 1 | `BoundLowering`, `HeadForm`, `TypeParameterLowering`, `WrittenTypeBinder` | - | 7 | 324 | 70 | 5 |
| v10 | 1 | `HeadLowering`, `RustTypeLowering`, `TypeLowering` | - | 4 | 320 | 69 | 7 |
| m03 | 1 | `EnumRustClause`, `TypeName` | - | 5 | 315 | 69 | 7 |
| m04 | 1 | `DeclaredTraits`, `TraitMethods` | - | 0 | 315 | 69 | 7 |
| m05 | 1 | `DeclaredEnums` | - | 3 | 312 | 69 | 7 |
| v11 | 1 | `FormHead`, `Placeholder` | - | 7 | 305 | 66 | 7 |
| v12 | 1 | `BinderLowering`, `MisplacedDef`, `MisplacedStruct`, `RecoveredLowering`, `WrittenBinder` | - | 5 | 300 | 62 | 9 |
| m06 | 1 | `IncludesClause`, `TraitPaths` | - | 1 | 299 | 62 | 9 |
| m07 | 1 | `FieldDeclaration`, `FieldLabel` | - | 2 | 297 | 61 | 9 |
| m08 | 1 | `EnumVariant` | - | 6 | 291 | 61 | 9 |
| m09 | 1 | `DeclarationViewHandlers`, `ImplementorBinders`, `ImplementorBinding`, `TypeVariableReading`, `WrittenTypeVariables` | `ImplementorBinding`, `TypeVariableReading` | 9 | 282 | 61 | 9 |
| m10 | 1 | `ImplementorLowering`, `RustTraitClauses`, `RustTraitEntries` | - | 8 | 274 | 61 | 10 |
| m11 | 1 | `BodyPlace`, `DeclaredDefinition`, `DefinitionContext`, `KernelFormKind`, `LoweringRound`, `TopLevelItem`, `WrittenDefinition` | - | 0 | 274 | 61 | 10 |
| m12 | 1 | `MacroAnswer`, `TypeSignature` | - | 2 | 272 | 61 | 11 |
| m13 | 1 | `LoweredGlobal`, `ValueDefinition` | - | 2 | 270 | 61 | 12 |
| m14 | 1 | `DeriveDefinition` | - | 2 | 268 | 61 | 12 |
| m15 | 1 | `BodyLowering`, `ExpressionLowering`, `MismatchHelpForm`, `RowDefinition`, `RowForm`, `TextViewForm` | - | 0 | 268 | 61 | 14 |
| m16 | 1 | `Importing`, `UseDefinition` | - | 0 | 268 | 61 | 15 |
| m17 | 1 | `ExportDefinition` | - | 4 | 264 | 61 | 15 |
| m18 | 1 | `ImportBinding`, `StructDefinition` | - | 2 | 262 | 61 | 16 |
| m19 | 1 | `RustTypeDefinition` | - | 1 | 261 | 61 | 16 |
| m20 | 1 | `EnumDefinition` | - | 4 | 257 | 61 | 16 |
| m21 | 1 | `LambdaLowering`, `MethodReceiver`, `TraitDefault`, `TraitHeader` | - | 4 | 253 | 61 | 17 |
| m22 | 1 | `TraitDefinition`, `TraitMethodLowering` | - | 5 | 248 | 61 | 17 |
| m23 | 1 | `ImplAssociatedTypes`, `ImplMethods` | - | 5 | 243 | 61 | 17 |
| m24 | 1 | `ImplDefinition` | - | 6 | 237 | 61 | 17 |
| m25 | 1 | `RustTraitDefinition`, `StructuralTraitChecking`, `StructuralTraits` | `StructuralTraitChecking` | 4 | 233 | 61 | 17 |
| m26 | 1 | `AtTopLevel`, `DefinitionDeclaring`, `DoForm`, `FailedDefinitionBinding`, `HeadExpansion`, `KernelForms`, `KernelOperation`, `SplicedDo`, `TopLevelSelection`, `UnmovedKernelForm`, `WrittenFormRegistration` | `DefinitionDeclaring` | 11 | 222 | 60 | 19 |
| m27 | 1 | `ModuleBody` | - | 6 | 216 | 60 | 19 |
| m28 | 1 | `DocumentedTermChecking`, `ModuleBodyExpansion`, `ModuleBodyRequest`, `ModuleHandlers`, `PendingMacroCompilation` | `ModuleBodyRequest` | 2 | 214 | 58 | 21 |
| n01 | 2 | `DeclaredNames` | - | 1 | 213 | 58 | 21 |
| n02 | 2 | `FailedBodyBinding`, `FailedBodyDefinitions`, `FailedDefiners`, `FailureHandlers`, `MacroApplication` | `FailedBodyBinding`, `FailedDefinitionBinding` | 10 | 203 | 54 | 21 |
| n03 | 2 | `AnsweringMacroSearch`, `MacroHandlers`, `TrialExpansion` | `MacroAnswer` | 2 | 201 | 53 | 21 |
| n04 | 2 | `DefiningCall`, `DefinitionScopes`, `TermLookup`, `WrittenModulePath` | - | 9 | 192 | 50 | 21 |
| t01 | 3 | `FunctionType`, `KernelApplication`, `NamedType`, `ReferenceType`, `TypeApplication`, `WhereType`, `WithType` | - | 10 | 182 | 50 | 21 |
| t02 | 3 | `LoweringHandlers`, `RustTraitImplementor` | `ImplementorLowering` | 4 | 178 | 49 | 20 |
| t03 | 3 | `BoundSelection`, `FieldBoundForm`, `TypeParameters`, `TypeSelection` | `BoundLowering`, `HeadLowering`, `TypeLowering`, `TypeParameterLowering` | 4 | 174 | 46 | 16 |
| r01 | 4 | `RustLeafClauses` | - | 6 | 168 | 42 | 16 |
| p01 | 5 | `FieldKeyword`, `NamePattern`, `PatternHead` | - | 10 | 158 | 38 | 16 |
| p02 | 5 | `PatternArguments`, `PatternLowering`, `PatternSelection`, `StructPattern`, `VariantPattern` | `PatternLowering` | 7 | 151 | 38 | 16 |
| e01 | 6 | `RecoveredErrors` | - | 1 | 150 | 37 | 16 |
| e02 | 6 | `BorrowForm`, `DerefForm`, `IfForm`, `InferForm`, `MacroForm`, `QuoteForm`, `RecurForm`, `TryForm` | - | 7 | 143 | 37 | 16 |
| e03 | 6 | `CollectionLowering`, `FunctionForm`, `MatchForm`, `RustLeafForm` | `LambdaLowering` | 5 | 138 | 36 | 15 |
| e04 | 6 | `FieldAccessForm`, `FieldKeywordCall`, `FieldReader`, `NewForm` | - | 9 | 129 | 34 | 15 |
| e05 | 6 | `CallArguments`, `VariantCall` | - | 4 | 125 | 34 | 15 |
| x01 | 7 | `ExpansionCheckpoint`, `ExpansionPlacement`, `ExpansionPlacing`, `MacroCall`, `MacroInput`, `MacroInputReading`, `MacroOutput`, `MacroOutputAdmission` | `ExpansionPlacing`, `MacroInputReading`, `MacroOutputAdmission` | 12 | 113 | 34 | 15 |
| x02 | 7 | `Interpretation`, `InterpreterRun`, `MacroClosureRequest`, `MacroStep` | `Interpretation` | 2 | 111 | 34 | 16 |
| x03 | 7 | `ExpansionLowering`, `HeadExpansionRun`, `MacroApplicationRun`, `TrialExpansionRun` | `ExpansionLowering`, `HeadExpansion`, `MacroApplication`, `TrialExpansion` | 8 | 103 | 28 | 13 |
| x04 | 7 | `MacroAsFunction`, `MacroValue` | - | 6 | 97 | 27 | 13 |
| e06 | 6 | `Call`, `ExpressionSelection`, `InExpression`, `SymbolReference`, `TypeNoteScope` | `ExpressionLowering`, `RecoveredLowering` | 19 | 78 | 24 | 11 |
| b01 | 8 | `Body`, `BodyItemLowering`, `BodyItemSelection`, `InBody`, `Let`, `RestOfBody` | `BinderLowering`, `BodyItemLowering`, `BodyLowering` | 8 | 70 | 22 | 9 |
| x05 | 7 | `CompileTimeChecking`, `MacroClosureLookup`, `MacroCompilation` | `MacroClosureRequest`, `PendingMacroCompilation` | 4 | 66 | 21 | 8 |
| c01 | 9 | `CompileTimeHandlers`, `EvaluatedGlobal`, `GlobalEvaluation`, `GlobalLowering` | `EvaluatedGlobal`, `LoweredGlobal` | 4 | 62 | 19 | 7 |
| c02 | 9 | `CompileTimeCheck` | `CompileTimeChecking` | 9 | 53 | 18 | 6 |
| c03 | 9 | `DocstringNotesLookup`, `DocumentedTermCheck`, `NotedTermReading` | `DocumentedTermChecking` | 6 | 47 | 18 | 5 |
| l01 | 10 | `HiddenModuleWarnings`, `ImportingModule` | - | 6 | 41 | 17 | 5 |
| n05 | 2 | `DefinitionOverFailed`, `DuplicateNote`, `HiddenTypeWarning`, `ImportBinder`, `NameDefiner` | `ImportBinding`, `NameDefinition` | 10 | 31 | 11 | 3 |
| l02 | 10 | `BuiltinExport`, `BuiltinModule`, `ModuleLoad`, `SourceModuleLoad` | `ModuleLoading`, `SourceModuleLoading` | 8 | 23 | 8 | 1 |
| l03 | 10 | `Import`, `ImportedName`, `MissingExport`, `UsePath` | `Importing` | 11 | 12 | 8 | 0 |
| h01 | 11 | (the interpreter's `Host` becomes generic; section 4.6) | - | 0 | 12 | 8 | 0 |
| h02 | 11 | `DefinitionQueriesFacet`, `ExpansionCallbacksFacet`, `GlobalValuesFacet`, `GroupLending`, `MacroHost`, `ModuleNotesFacet`, `ModuleQueriesFacet`, `NameComparisonFacet`, `SourceQueriesFacet`, `WarningsFacet` | - | 0 | 12 | 8 | 0 |
| z01 | 12 | `DiagnosticHandOver`, `LintHandOff`, `ProgramAssembly`, `ShadowedNames`, `TopLevelLookup` | - | 4 | 8 | 7 | 0 |
| z02 | 12 | `InputClassification`, `SurveyedInputs` | - | 0 | 8 | 7 | 0 |
| u01 | 13 | `NameProblems`, `RustTemplateProblems`, `SetAsideNotes`, `StructuralClauseProblems`, `StructuralKeyProblems`, `TemplateSpelling`, `TypePlaceholderProblems` | - | 0 | 8 | 7 | 0 |
| u02 | 13 | `FormPlacementProblems`, `LocalModuleProblems`, `MacroLimitProblems`, `ModuleProblems`, `RecurProblems`, `ValuePositionProblems` | - | 0 | 8 | 7 | 0 |
| u03 | 13 | `AssociatedTypeProblems`, `CompileTimeProblems`, `FieldKeywordProblems`, `ImplProblems`, `WrittenTypeProblems` | - | 0 | 8 | 7 | 0 |
| u04 | 13 | `DefinitionSaver`, `PendingDefinitions`, `SavedDefinitions`, `SavedTables` | - | 0 | 8 | 7 | 0 |
| u05 | 13 | `PreludeTables`, `UnreadablePrelude` | - | 0 | 8 | 7 | 0 |
| u06 | 13 | `ClauseReading` | - | 0 | 8 | 7 | 0 |
| u07 | 13 | `ShapeOrigin`, `ShapeProblems` | - | 0 | 8 | 7 | 0 |
| u08 | 13 | `RecurArguments` | - | 0 | 8 | 7 | 0 |
| u09 | 13 | `CompileTimeChecks`, `FailedGlobals` | - | 0 | 8 | 7 | 0 |
| u10 | 13 | `ModuleNoteLookup`, `PreludeNotes`, `WrittenNotes` | - | 0 | 8 | 7 | 0 |
| q01 | 14 | `EntryScope`, `ExpansionSession`, `SessionEntries`, `SessionLowering`, `SessionReading`, `SessionSources` | - | 0 | 8 | 7 | 0 |
| z03 | 14 | `Expander` | - | 0 | 7 | 7 | 0 |

### 11.6 rm-0f84, rm-ffe4 and rm-d586, and the other design-1 builds

| Item | What replaces it |
| --- | --- |
| rm-d586, module definitions one per pull request | slice 1 builds every definition kind (m12 to m25), `KernelForms` and the two passes (m26 to m28); slice 10 builds the loading and import forms that `UseDefinition` asks through `Importing`. Drop as replaced. |
| rm-ffe4, `PreludeSnapshot` replaces `ExpansionTables` | s02 and s03 take `ExpansionTables` apart into the groups; s04 makes `PreludeSnapshot`, `PreludeInstall`, `PreludeCapture` and `PreludeBuild`; u05 splits `prelude_state.rs`. Drop as replaced. |
| rm-0f84, `Expander` becomes the composition root | s01 to s04 give `Expander` one `Expansion`; z03 leaves it one field and the seven entry points; q01 moves the session onto `Expansion`. Drop as replaced. |
| rm-72d4, rm-b4c6, rm-9bee, rm-68ed, rm-11d9, rm-ecd5, rm-66bf | each moves `Expander` code this plan places, function by function, in the appendix. Drop as replaced, so no code moves twice. |

`rmap item show` reads all ten as open; none has started.

### 11.7 What earlier drafts had that this design makes wrong

No build of design-expander-2 to design-expander-6 was filed. This design makes these of them wrong:

- **A context that answers requests** (round 5's `Answers<R>` and `Scoped<S>` on `Expansion`, round 4's capability traits over `ExpansionSource`, round 3's 50 impls on `Expander`). The request is the receiver; the context has one method.
- **Handlers beside their forms** (round 5). Every handler is in `expansion/`, so no domain folder names the context.
- **`Expander` as the context until z03** (round 5). `Expansion` exists from s04; `Expander::over` replaces it for temporary handlers.
- **`DefinitionKinds`, `BodyItemKind` and a registry per position over the leaf variants** (rounds 4 and 5). `KernelForms` is the one match; positions are operations.
- **A boxed facet per host call** (round 5). The host lends a stack facet; the interpreter is generic.
- **`Expansion::restored` and `PreludeState::install(expansion)`** (round 5). `PreludeInstall` in `expansion/`; the saved prelude is data in `state/saved/`.
- **`SessionNames(&mut self)`** (round 5). `SessionReading(&self)` and `SessionLowering`.
- **View requests answered by forms** (round 5's `FailedBodyBinding` and `FailedDefinitionBinding`). They are recursive requests, handled by `FailureHandlers`.
- **The domain-first tree** (rounds 4 and 5): `names/`, `macros/` and `modules/` each held state, views and forms, and cycled. The tree is layered.
- **Round 6 itself**: `Host`'s eight lending methods (section 4.6); `Expansion`'s public fields (section 6); `FailedBodyNames` (main replaced it with `RejectedDefinitions`); `PreludeState` in `state/saved/` beside the read-back types the groups hold, and `SavedPrelude` there (section 4.9); and the order of `FieldKeyword`, `OriginQueries`, `TypeName` and `record_answering_macros` (section 1.3).
- **Unchanged in substance from round 5**: every form, kind, view, owner and value that takes a function of `Expander`, with its responsibility; the inventory and the call sites; the 28 signature fixes; the u-builds' splits.

## 12. Cost

Measured, not estimated. Branch `measure-rm-3f56` builds h01, the dispatch of section 4.6 with `Expander` lending itself, into today's interpreter and lint, in two variants that differ only in how the interpreter holds its host. It does not build h02's `MacroHost`, which builds a facet on the stack per call; h02 reads that cost from CI against this baseline. `cargo xtask bench measure` ran each under callgrind against `59561cea0`, in a clean worktree:

| Program, stage | main | Generic interpreter (`3de567973`) | `dyn HostDispatch` (`37ecaf446`) |
| --- | ---: | ---: | ---: |
| `macro_heavy`, expand | 772,395,920 | 737,524,419 (−4.51%) | 799,847,387 (+3.55%) |
| `macro_heavy`, total | 974,985,799 | 940,120,323 (−3.58%) | 1,002,437,892 (+2.82%) |
| `call_chain`, expand | 370,910,157 | 355,069,597 (−4.27%) | 383,281,620 (+3.34%) |
| `call_chain`, total | 738,577,156 | 722,754,811 (−2.14%) | 750,948,712 (+1.68%) |
| `deep_nesting`, expand | 297,256,951 | −1.96% | +1.52% |
| `documented_defn`, expand | 2,044,781 | −1.99% | +1.56% |
| `empty_program`, expand | 854,324 | −1.08% | +0.85% |
| `evaluator`, expand | 79,288,836 | −3.71% | +2.94% |
| `generic_types`, expand | 216,214,853 | −3.57% | +2.86% |
| `literal_inference`, expand | 261,777,600 | −4.05% | +3.22% |
| `many_modules`, expand | 452,782,093 | −3.77% | +3.08% |
| `matrix_geometry`, expand | 64,775,235 | −3.54% | +2.81% |
| `warehouse`, expand | 62,083,355 | −3.38% | +2.83% |

The generic interpreter is cheaper on all 11 corpus entries; the `dyn` variant is dearer on all 11 and crosses the 1% gate on most. `expand.lowered_forms` does not change in either. The design takes the generic interpreter, with no fallback: h01 is that build. The likely reason for the gain, not profiled, is that one interpreter per concrete host turns today's facet calls through `&mut dyn` into static calls.

Every request has one handler in production and every call through `handle` is static: forms are generic over one context type, compiled once, and the one-line handlers inline, as the type checker's forms measured within noise (design 1 section 8). `KernelForms` is a static match and the operation a generic call. One thing costs more than today: a box per top-level definition for its declared state, about 67,000 instructions on the largest corpus entry, under 0.01%. Memory does not change: no state is added, and `ExpansionTables`' fields move into groups of the same size. Each build reads the front end's instruction counts from CI, as `docs/pull-requests.md` says; h01, h02 and m26 report theirs.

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

## Appendix A. Every function of `Expander`

Every site is under `expand/src/` unless it names `tests/` or `src/`. "Arguments" counts arguments besides `self` today. A caller is named by the new owner of the function it calls from, or by its file when it is not an `Expander` function. Host functions are marked with their trait. 902 call sites in all, on `59561cea0`.

| Function (file, line, length) | Arguments | New place | Build | Call sites (caller's new owner) |
| --- | ---: | --- | --- | --- |
| `classify` (classified_form.rs:16, 21) | 3 | `Expander` | z03 | 5: expand/classified_form.rs, src/cli/expansion.rs 3, src/cli/repl.rs |
| `check_compile_time` (compile_time_check.rs:18, 6) | 1 | `CompileTimeCheck` | c02 | 1: MacroCompilation |
| `check_expr` (compile_time_check.rs:25, 7) | 2 | `CompileTimeCheck` | c02 | 3: CompileTimeCheck 3 |
| `check_node` (compile_time_check.rs:33, 20) | 2 | `CompileTimeCheck` | c02 | 1: CompileTimeCheck |
| `macro_program_only` (compile_time_check.rs:54, 8) | 1 | `CompileTimeCheck` | c02 | 3: CompileTimeCheck 3 |
| `check_value_form` (compile_time_check.rs:63, 12) | 2 | `CompileTimeCheck` | c02 | 1: CompileTimeCheck |
| `runtime_only_feature` (compile_time_check.rs:76, 11) | 1 | `CompileTimeCheck` | c02 | 1: CompileTimeCheck |
| `check_global` (compile_time_check.rs:88, 23) | 3 | `CompileTimeCheck` | c02 | 1: CompileTimeCheck |
| `check_helper` (compile_time_check.rs:112, 20) | 3 | `CompileTimeCheck` | c02 | 1: CompileTimeCheck |
| `routed` (compile_time_check.rs:133, 8) | 2 | `CompileTimeCheck` | c02 | 4: CompileTimeCheck 4 |
| `defining_call` (defining_call.rs:7, 5) | 1 | `DefiningCall` | n04 | 2: DefinitionQueriesFacet 2 |
| `module_level_name` (defining_call.rs:13, 4) | 1 | `DefiningCall` | n04 | 1: DefiningCall |
| `written_form` (defining_call.rs:18, 4) | 1 | `DefiningCall` | n04 | 1: DefiningCall |
| `lower_expr` (expression.rs:30, 9) | 1 | `ExpressionSelection` | e06 | 15: BorrowForm, DerefForm, ExpressionSelection, GlobalLowering, MacroApplicationRun, NewForm, expand/expression/collection_lowering.rs 5, expand/session.rs 4 |
| `nests_too_deep` (expression.rs:40, 5) | 1 | `OriginQueries` | v01 | 2: ExpressionSelection, WrittenFormRegistration |
| `lower_form` (expression.rs:46, 15) | 1 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `is_kernel_form` (expression.rs:62, 3) | 1 | `FormHead` | v11 | 4: EnumVariant, MacroOutput, MisplacedDef, ValueDefinition |
| `lower_lambda` (expression.rs:66, 22) | 1 | `FunctionForm` | e03 | 4: FunctionForm, ImplMethods, MacroCompilation, TraitDefault |
| `field_label` (expression.rs:89, 7) | 1 | `FieldLabel` | m07 | 3: FieldAccessForm, FieldDeclaration, NewForm |
| `kernel_head` (expression.rs:97, 8) | 1 | `FormHead` | v11 | 4: BodyItemSelection, ExpressionSelection, FormHead 2 |
| `lower_symbol` (expression.rs:106, 13) | 2 | `SymbolReference` | e06 | 1: ExpressionSelection |
| `noted_if_type` (expression.rs:120, 7) | 2 | `TypeNoteScope` | e06 | 1: SymbolReference |
| `without_type_note` (expression.rs:128, 6) | 1 | `TypeNoteScope` | e06 | 1: Call |
| `with_fresh_type_note` (expression.rs:135, 6) | 1 | `TypeNoteScope` | e06 | 2: Body, GlobalLowering |
| `written_binding` (expression.rs:142, 6) | 1 | `FormHead` | v11 | 1: ExpressionSelection |
| `lower_macro_value` (expression.rs:149, 11) | 3 | `MacroValue` | x04 | 1: SymbolReference |
| `macro_as_value` (expression.rs:161, 8) | 3 | `MacroValue` | x04 | 1: MacroValue |
| `lower_reference` (expression.rs:170, 18) | 2 | `SymbolReference` | e06 | 1: SymbolReference |
| `lower_list` (expression.rs:189, 15) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_call` (expression.rs:205, 18) | 2 | `Call` | e06 | 1: ExpressionSelection |
| `lower_callee` (expression.rs:224, 6) | 1 | `Call` | e06 | 1: Call |
| `names_struct` (expression.rs:231, 5) | 1 | `FormHead` | v11 | 1: Call |
| `lower_variant_call` (expression.rs:237, 15) | 3 | `VariantCall` | e05 | 1: Call |
| `reads_labels` (expression.rs:253, 5) | 2 | `DeclaredEnums` | m05 | 2: FormHead, VariantCall |
| `mislabels_payload` (expression.rs:259, 10) | 2 | `DeclaredEnums` | m05 | 1: DeclaredEnums |
| `lower_labeled_variant` (expression.rs:270, 15) | 3 | `VariantCall` | e05 | 1: VariantCall |
| `lower_labeled_value` (expression.rs:286, 24) | 3 | `VariantCall` | e05 | 1: VariantCall |
| `field_of` (expression.rs:311, 3) | 1 | `DeclaredEnums` | m05 | 3: DeclaredEnums 2, VariantCall |
| `lower_arguments` (expression.rs:315, 6) | 1 | `CallArguments` | e05 | 2: Call, VariantCall |
| `variant_head` (expression.rs:322, 12) | 1 | `FormHead` | v11 | 1: Call |
| `lower_recovered` (expression.rs:335, 6) | 1 | `ExpressionSelection` | e06 | 17: BodyItemSelection, Call 3, FieldAccessForm, FieldKeywordCall, IfForm 3, InferForm, Let, MatchForm, MisplacedDef, NewForm, RecurForm, TryForm, VariantCall |
| `recover` (expression.rs:342, 8) | 1 | `RecoveredErrors` | e01 | 3: BodyItemSelection 2, ExpressionSelection |
| `placeholder` (expression.rs:351, 3) | 1 | `Placeholder` | v11 | 5: FailedBodyDefinitions, MisplacedDef 2, MisplacedStruct, RecoveredErrors |
| `lower_kernel` (expression.rs:355, 18) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_expression_form` (expression.rs:374, 13) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_value_form` (expression.rs:388, 11) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_other_expression` (expression.rs:400, 10) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_simple_expression` (expression.rs:411, 13) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_leaf_form` (expression.rs:425, 6) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_control_form` (expression.rs:432, 10) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_borrow` (expression.rs:443, 5) | 2 | `BorrowForm` | e02 | 1: ExpressionSelection |
| `lower_deref` (expression.rs:449, 5) | 1 | `DerefForm` | e02 | 1: ExpressionSelection |
| `lower_struct_form` (expression.rs:455, 10) | 2 | `ExpressionSelection` | e06 | 1: ExpressionSelection |
| `lower_fn` (expression.rs:466, 5) | 1 | `FunctionForm` | e03 | 1: ExpressionSelection |
| `lower_do` (expression.rs:472, 4) | 1 | `DoForm` | m26 | 1: ExpressionSelection |
| `lower_quote` (expression.rs:477, 4) | 1 | `QuoteForm` | e02 | 1: ExpressionSelection |
| `lower_body` (expression.rs:482, 5) | 1 | `Body` | b01 | 5: DoForm, FunctionForm, MatchForm, expand/session.rs 2 |
| `lower_body_items` (body_items.rs:27, 11) | 1 | `Body` | b01 | 2: Body, SplicedDo |
| `lower_each_body_item` (body_items.rs:39, 17) | 2 | `Body` | b01 | 1: Body |
| `lower_body_item` (body_items.rs:57, 16) | 3 | `BodyItemSelection` | b01 | 1: Body |
| `lower_body_form` (body_items.rs:74, 19) | 3 | `BodyItemSelection` | b01 | 1: BodyItemSelection |
| `expand_body_head` (body_items.rs:94, 11) | 2 | `BodyItemSelection` | b01 | 1: BodyItemSelection |
| `recover_body_item` (body_items.rs:106, 10) | 2 | `BodyItemSelection` | b01 | 1: BodyItemSelection |
| `lower_let` (body_items.rs:117, 15) | 3 | `Let` | b01 | 1: BodyItemSelection |
| `scoped` (expression.rs:488, 5) | 1 | `WrittenBinder` | v12 | 4: Let, MisplacedDef 2, MisplacedStruct |
| `lower_binder` (expression.rs:494, 16) | 1 | `WrittenBinder` | v12 | 4: FailedBodyDefinitions, FunctionForm, Let, MisplacedDef |
| `lower_if` (expression.rs:511, 16) | 1 | `IfForm` | e02 | 1: ExpressionSelection |
| `lower_new` (expression.rs:528, 10) | 1 | `NewForm` | e04 | 1: ExpressionSelection |
| `lower_new_update` (expression.rs:539, 6) | 1 | `NewForm` | e04 | 1: NewForm |
| `lower_new_construction` (expression.rs:546, 14) | 1 | `NewForm` | e04 | 1: NewForm |
| `lower_fields` (expression.rs:561, 10) | 2 | `NewForm` | e04 | 2: NewForm 2 |
| `lower_field_value` (expression.rs:572, 13) | 2 | `NewForm` | e04 | 1: NewForm |
| `initializer_label` (expression.rs:586, 9) | 2 | `NewForm` | e04 | 1: NewForm |
| `lower_field_access` (expression.rs:596, 8) | 1 | `FieldAccessForm` | e04 | 1: ExpressionSelection |
| `lower_match` (expression.rs:605, 9) | 1 | `MatchForm` | e03 | 1: ExpressionSelection |
| `lower_arm` (expression.rs:615, 16) | 2 | `MatchForm` | e03 | 1: MatchForm |
| `lower_pattern` (expression.rs:632, 10) | 1 | `PatternSelection` | p02 | 3: MatchForm, PatternArguments 2 |
| `lower_symbol_pattern` (expression.rs:643, 28) | 2 | `NamePattern` | p01 | 1: PatternSelection |
| `named_symbol_pattern` (expression.rs:672, 19) | 2 | `NamePattern` | p01 | 1: NamePattern |
| `lower_list_pattern` (expression.rs:692, 16) | 2 | `PatternSelection` | p02 | 1: PatternSelection |
| `resolve_pattern_head_use` (expression.rs:709, 9) | 1 | `PatternHead` | p01 | 1: NameComparisonFacet |
| `variant_pattern_head` (expression.rs:719, 7) | 1 | `PatternHead` | p01 | 2: PatternHead, PatternSelection |
| `struct_pattern_head` (expression.rs:727, 4) | 1 | `PatternHead` | p01 | 2: PatternHead, PatternSelection |
| `variant_pattern` (expression.rs:732, 10) | 2 | `VariantPattern` | p02 | 1: PatternSelection |
| `struct_pattern` (expression.rs:743, 10) | 2 | `StructPattern` | p02 | 1: PatternSelection |
| `short_variant_pattern` (expression.rs:754, 16) | 3 | `VariantPattern` | p02 | 1: PatternSelection |
| `lower_pattern_arguments` (expression.rs:771, 13) | 1 | `PatternArguments` | p02 | 3: StructPattern, VariantPattern 2 |
| `lower_labeled_part` (expression.rs:785, 15) | 3 | `PatternArguments` | p02 | 1: PatternArguments |
| `lower_rust` (expression.rs:801, 14) | 1 | `RustLeafForm` | e03 | 1: ExpressionSelection |
| `lower_recur` (expression.rs:816, 7) | 1 | `RecurForm` | e02 | 1: ExpressionSelection |
| `lower_try` (expression.rs:824, 5) | 1 | `TryForm` | e02 | 1: ExpressionSelection |
| `lower_infer` (expression.rs:830, 5) | 1 | `InferForm` | e02 | 1: ExpressionSelection |
| `apply_definer` (failed_definition.rs:35, 13) | 1 | `FailedDefiners` | n02 | 1: HeadExpansionRun |
| `failed_macro_use` (failed_definition.rs:49, 11) | 1 | `FailedMacroUse` | v02 | 2: Call, WrittenFormRegistration |
| `bind_failed_call_names` (failed_definition.rs:61, 11) | 1 | `FailedDefiners` | n02 | 1: WrittenFormRegistration |
| `is_unbound_name` (failed_definition.rs:73, 4) | 1 | `FailedDefiners` | n02 | 1: FailedDefiners |
| `bind_over_failed` (failed_definition.rs:78, 15) | 1 | `DefinitionOverFailed` | n05 | 1: NameDefiner |
| `forget_failed` (failed_definition.rs:94, 4) | 1 | `DefinitionOverFailed` | n05 | 1: DefinitionOverFailed |
| `bind_failed_body_names` (failed_definition.rs:122, 16) | 1 | `FailedBodyDefinitions` | n02 | 1: BodyItemSelection |
| `bind_failed_body_name` (failed_definition.rs:159, 12) | 3 | `FailedBodyDefinitions` | n02 | 1: FailedBodyDefinitions |
| `bind_rejected_definitions` (failed_definition.rs:99, 22) | 1 | `FailedBodyDefinitions` | n02 | 1: Body |
| `bind_failed_body_values` (failed_definition.rs:139, 19) | 3 | `FailedBodyDefinitions` | n02 | 2: FailedBodyDefinitions 2 |
| `declared_value_names` (failed_definition.rs:172, 7) | 0 | `DeclaredNames` | n01 | 1: FailedBodyDefinitions |
| `bind_failed_names` (failed_definition.rs:180, 10) | 1 | `FailedDefiners` | n02 | 1: FailedDefiners |
| `bind_failed_name` (failed_definition.rs:191, 15) | 4 | `FailedDefiners` | n02 | 2: FailedDefiners 2 |
| `failed_kind` (failed_definition.rs:207, 6) | 2 | `FailedDefiners` | n02 | 1: FailedDefiners |
| `lower_field_keyword_call` (field_keyword.rs:16, 13) | 1 | `FieldKeywordCall` | e04 | 1: ExpressionSelection |
| `lower_field_reader` (field_keyword.rs:30, 22) | 1 | `FieldReader` | e04 | 1: SymbolReference |
| `reject_keyword_binder` (field_keyword.rs:53, 6) | 1 | `FieldKeyword` | p01 | 1: NameDefiner |
| `written_field_keyword` (field_keyword.rs:60, 3) | 1 | `FieldKeyword` | p01 | 2: PatternArguments 2 |
| `field_keyword_arity` (field_keyword.rs:64, 7) | 2 | `FieldKeyword` | p01 | 1: FieldKeywordCall |
| `keyword_label` (field_keyword.rs:72, 7) | 1 | `FieldKeyword` | p01 | 5: FieldKeywordCall, FieldReader, NewForm, PatternArguments, VariantCall |
| `field_read` (field_keyword.rs:80, 6) | 3 | `FieldKeyword` | p01 | 2: FieldKeywordCall, FieldReader |
| `lowered_global` (globals.rs:159, 35) | 1 | `GlobalLowering` | c01 | 3: CompileTimeCheck, GlobalEvaluation, ValueDefinition |
| `decode_saved_global` (globals.rs:195, 8) | 1 | `GlobalLowering` | c01 | 1: GlobalLowering |
| `evaluate_global` (globals.rs:204, 27) | 1 | `GlobalEvaluation` | c01 | 3: DocstringNotesLookup, GlobalValuesFacet, expand/globals.rs |
| `lower_global` (globals.rs:232, 31) | 2 | `GlobalLowering` | c01 | 1: GlobalLowering |
| `global_values` [Host] (host.rs:23, 3) | 0 | `MacroHost` | h02 | 2: interpret/mod.rs, src/lint/rule_host.rs |
| `module_queries` [Host] (host.rs:27, 3) | 0 | `MacroHost` | h02 | 7: interpret/builtins/mod.rs 6, src/lint/rule_host.rs |
| `definition_queries` [Host] (host.rs:31, 3) | 0 | `MacroHost` | h02 | 5: interpret/builtins/mod.rs 4, src/lint/rule_host.rs |
| `module_notes` [Host] (host.rs:35, 3) | 0 | `MacroHost` | h02 | 3: expand/interpret/builtins/mod.rs 2, `MacroHost` test |
| `name_comparison` [Host] (host.rs:39, 3) | 0 | `MacroHost` | h02 | 3: interpret/builtins/mod.rs 2, src/lint/rule_host.rs |
| `expansion_callbacks` [Host] (host.rs:43, 3) | 0 | `MacroHost` | h02 | 7: interpret/builtins/mod.rs 6, src/lint/rule_host.rs |
| `source_queries` [Host] (host.rs:47, 3) | 0 | `MacroHost` | h02 | 5: interpret/builtins/mod.rs 4, src/lint/rule_host.rs |
| `warnings` [Host] (host.rs:51, 3) | 0 | `MacroHost` | h02 | 3: interpret/builtin_host.rs, interpret/builtins/mod.rs, src/lint/rule_host.rs |
| `global_value` [GlobalValues] (host.rs:57, 10) | 2 | `GlobalValuesFacet` | h02 | 3: src/lint/rule_host.rs 3 |
| `report_warning` [Warnings] (host.rs:70, 3) | 1 | `WarningsFacet` | h02 | 3: interpret/builtins/warning.rs, src/lint/linter.rs, src/lint/rule_host.rs |
| `program_modules` [ModuleQueries] (host.rs:76, 7) | 0 | `ModuleQueriesFacet` | h02 | 2: interpret/builtins/host_queries.rs, interpret/builtins/mod.rs |
| `project_modules` [ModuleQueries] (host.rs:84, 10) | 0 | `ModuleQueriesFacet` | h02 | 2: interpret/builtins/host_queries.rs, interpret/builtins/mod.rs |
| `module_exports` [ModuleQueries] (host.rs:95, 12) | 2 | `ModuleQueriesFacet` | h02 | 2: interpret/builtins/host_queries.rs, interpret/builtins/mod.rs |
| `module_definitions` [ModuleQueries] (host.rs:108, 14) | 2 | `ModuleQueriesFacet` | h02 | 2: interpret/builtins/host_queries.rs, interpret/builtins/mod.rs |
| `current_module` [ModuleQueries] (host.rs:123, 6) | 0 | `ModuleQueriesFacet` | h02 | 2: interpret/builtins/host_queries.rs, interpret/builtins/mod.rs |
| `module_symbol` [ModuleQueries] (host.rs:130, 7) | 2 | `ModuleQueriesFacet` | h02 | 1: interpret/builtins/mod.rs |
| `definition_symbol` [DefinitionQueries] (host.rs:140, 9) | 3 | `DefinitionQueriesFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `type_definition_symbol` [DefinitionQueries] (host.rs:150, 6) | 2 | `DefinitionQueriesFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `definition_call` [DefinitionQueries] (host.rs:157, 4) | 2 | `DefinitionQueriesFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `type_definition_call` [DefinitionQueries] (host.rs:162, 4) | 1 | `DefinitionQueriesFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `add_module_note` [ModuleNotes] (host.rs:169, 6) | 2 | `ModuleNotesFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `module_notes` [ModuleNotes] (host.rs:176, 5) | 2 | `ModuleNotesFacet` | h02 | 2: expand/interpret/builtins/text.rs, expand/interpret/builtins/mod.rs |
| `same_binding` [NameComparison] (host.rs:184, 7) | 2 | `NameComparisonFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `is_pattern_head` [NameComparison] (host.rs:192, 3) | 1 | `NameComparisonFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `expand_call` [ExpansionCallbacks] (host.rs:198, 25) | 1 | `ExpansionCallbacksFacet` | h02 | 2: interpret/builtins/mod.rs, interpret/builtins/text.rs |
| `set_macro_step_limit` [ExpansionCallbacks] (host.rs:224, 3) | 1 | `ExpansionCallbacksFacet` | h02 | 1: interpret/builtins/mod.rs |
| `declare_definition` [ExpansionCallbacks] (host.rs:228, 8) | 2 | `ExpansionCallbacksFacet` | h02 | 4: interpret/builtins/mod.rs 3, interpret/builtins/text.rs |
| `require_module` [ExpansionCallbacks] (host.rs:237, 8) | 2 | `ExpansionCallbacksFacet` | h02 | 1: interpret/builtins/mod.rs |
| `form_location` [SourceQueries] (host.rs:248, 9) | 1 | `SourceQueriesFacet` | h02 | 2: interpret/builtins/host_queries.rs, interpret/builtins/mod.rs |
| `project_folders` [SourceQueries] (host.rs:258, 4) | 1 | `SourceQueriesFacet` | h02 | 2: interpret/builtins/host_queries.rs, interpret/builtins/mod.rs |
| `introducing_macro` [SourceQueries] (host.rs:263, 8) | 1 | `SourceQueriesFacet` | h02 | 5: interpret/builtins/host_queries.rs 2, interpret/builtins/mod.rs, src/lint/declared_functions.rs, src/lint/rule_host.rs |
| `read_literal_form` [SourceQueries] (host.rs:272, 9) | 3 | `SourceQueriesFacet` | h02 | 1: interpret/builtins/host_queries.rs |
| `read_module_by_path` (host.rs:284, 17) | 2 | `WrittenModulePath` | n04 | 3: ModuleQueriesFacet 3 |
| `definition_scopes` (host.rs:302, 11) | 1 | `DefinitionScopes` | n04 | 2: DefinitionQueriesFacet 2 |
| `prelude_scopes` (host.rs:314, 7) | 0 | `DefinitionScopes` | n04 | 1: DefinitionScopes |
| `bound_term` (host.rs:322, 4) | 2 | `TermLookup` | n04 | 2: DefinitionQueriesFacet 2 |
| `term_binding` (host.rs:327, 5) | 1 | `TermLookup` | n04 | 2: TermLookup, expand/session.rs |
| `namespace_binding` (host.rs:333, 14) | 1 | `TermLookup` | n04 | 5: DefinitionQueriesFacet 2, TermLookup, expand/session.rs 2 |
| `note_global` (introduced.rs:6, 10) | 1 | `NameDefiner` | n05 | 1: NameDefiner |
| `record_answering_macros` (introduced.rs:17, 13) | 1 | `ModuleBodyExpansion` | m28 | 1: ModuleBodyExpansion |
| `answered_global` (introduced.rs:31, 11) | 1 | `AnsweringMacroSearch` | n03 | 1: TypeSignature |
| `answered_function` (introduced.rs:43, 6) | 2 | `AnsweringMacroSearch` | n03 | 2: AnsweringMacroSearch, ModuleBodyExpansion |
| `expand_head` (macro_call.rs:89, 9) | 1 | `HeadExpansionRun` | x03 | 1: BodyItemSelection |
| `expand_top_level_head` (macro_call.rs:99, 12) | 1 | `HeadExpansionRun` | x03 | 1: WrittenFormRegistration |
| `expand_head_with` (macro_call.rs:112, 16) | 2 | `HeadExpansionRun` | x03 | 2: HeadExpansionRun 2 |
| `lower_expansion` (macro_call.rs:129, 6) | 1 | `MacroApplicationRun` | x03 | 2: Call, MacroValue |
| `macro_head` (macro_call.rs:136, 5) | 1 | `MacroHead` | v06 | 4: BodyItemSelection, Call, ExpansionCallbacksFacet, HeadExpansionRun |
| `apply_macro` (macro_call.rs:142, 10) | 1 | `MacroApplicationRun` | x03 | 3: Call, FailedDefiners, HeadExpansionRun |
| `value_expansion` (macro_call.rs:153, 12) | 1 | `MacroApplicationRun` | x03 | 1: MacroValue |
| `place_expansion` (macro_call.rs:166, 7) | 3 | `ExpansionPlacement` | x01 | 2: MacroApplicationRun 2 |
| `discarded_expansion` (macro_call.rs:174, 15) | 1 | `TrialExpansionRun` | x03 | 3: AnsweringMacroSearch, ExpansionCallbacksFacet, MacroAsFunction |
| `trial_expansion` (macro_call.rs:190, 10) | 2 | `TrialExpansionRun` | x03 | 2: MacroApplicationRun, TrialExpansionRun |
| `run_macro` (macro_call.rs:201, 13) | 3 | `MacroStep` | x02 | 2: MacroApplicationRun, TrialExpansionRun |
| `macro_expansion` (macro_call.rs:215, 50) | 3 | `MacroStep` | x02 | 1: MacroStep |
| `counted_definition_forms` (macro_call.rs:266, 7) | 2 | `MacroOutput` | x01 | 1: MacroStep |
| `output_form` (macro_call.rs:274, 15) | 3 | `MacroOutput` | x01 | 1: MacroStep |
| `introduce_within_budget` (macro_call.rs:290, 17) | 5 | `MacroOutput` | x01 | 1: MacroStep |
| `exhaust_budget` (macro_call.rs:308, 4) | 2 | `MacroOutput` | x01 | 2: MacroOutput 2 |
| `output_nests_too_deep` (macro_call.rs:313, 4) | 2 | `MacroOutput` | x01 | 1: MacroOutput |
| `expansion_too_large` (macro_call.rs:318, 4) | 2 | `MacroOutput` | x01 | 2: MacroOutput, MacroStep |
| `macro_origin` (macro_call.rs:323, 13) | 2 | `MacroInput` | x01 | 2: ExpansionPlacement, MacroStep |
| `prepare_input` (macro_call.rs:337, 14) | 2 | `MacroInput` | x01 | 1: MacroStep |
| `macro_module` (macro_call.rs:352, 6) | 1 | `MacroInput` | x01 | 1: MacroInput |
| `macro_origin_at` (macro_call.rs:359, 3) | 1 | `OriginQueries` | v01 | 2: DefiningCall, StructDefinition |
| `definition_shape` (macro_call.rs:363, 16) | 1 | `OriginQueries` | v01 | 8: EnumDefinition 2, RustTraitDefinition 2, RustTypeDefinition, RustTypeLowering, TraitDefinition 2 |
| `introduced_name` (macro_call.rs:380, 3) | 1 | `OriginQueries` | v01 | 1: UnboundName |
| `record_introduced_names` (macro_call.rs:384, 16) | 2 | `ExpansionPlacement` | x01 | 2: ExpansionPlacement 2 |
| `point_at_call` (macro_call.rs:401, 11) | 2 | `MacroOutput` | x01 | 4: MacroStep 2, expand/macro_call.rs 2 |
| `macro_closure` (macro_call.rs:413, 25) | 2 | `MacroClosureLookup` | x05 | 1: MacroStep |
| `decode_saved_macro` (macro_call.rs:439, 6) | 1 | `MacroTable` | v06 | 1: MacroClosureLookup |
| `compile_pending_macros` (macro_call.rs:446, 9) | 1 | `MacroCompilation` | x05 | 1: ModuleBodyExpansion |
| `compile_macro` (macro_call.rs:456, 27) | 2 | `MacroCompilation` | x05 | 2: MacroClosureLookup, MacroCompilation |
| `lower_macro_lambda` (macro_call.rs:484, 11) | 1 | `MacroCompilation` | x05 | 1: MacroCompilation |
| `macro_function` (macro_function.rs:11, 11) | 1 | `MacroAsFunction` | x04 | 1: MacroValue |
| `trial_form` (macro_function.rs:23, 7) | 2 | `MacroAsFunction` | x04 | 1: MacroAsFunction |
| `output_function` (macro_function.rs:31, 12) | 3 | `MacroAsFunction` | x04 | 1: MacroAsFunction |
| `resolves_to` (macro_function.rs:44, 14) | 2 | `MacroAsFunction` | x04 | 1: MacroAsFunction |
| `lower_misplaced_def` (body_items.rs:151, 20) | 1 | `MisplacedDef` | v12 | 1: BodyItemSelection |
| `misplaced_definition` (body_items.rs:172, 5) | 1 | `OriginQueries` | v01 | 3: ExpressionSelection, MisplacedDef, MisplacedStruct |
| `lower_misplaced_value` (body_items.rs:178, 6) | 1 | `MisplacedDef` | v12 | 1: MisplacedDef |
| `lower_misplaced_struct` (body_items.rs:185, 30) | 1 | `MisplacedStruct` | v12 | 1: BodyItemSelection |
| `holds_definition` (body_items.rs:133, 5) | 1 | `FormHead` | v11 | 1: BodyItemSelection |
| `lower_spliced_do` (body_items.rs:139, 11) | 3 | `SplicedDo` | m26 | 1: BodyItemSelection |
| `new` (mod.rs:325, 29) | 2 | `Expander` | z03 | 22: Expander, expand/bindings.rs, expand/classified_form.rs, expand/documented_terms.rs, expand/expanded_module.rs, expand/failed_definition.rs, expand/host.rs, expand/macro_value_limits.rs, expand/module_survey.rs, expand/notes_module.rs 2, expand/prelude_state.rs 2, expand/saved_definitions.rs, expand/saved_prelude/lone_prelude_module.rs, expand/session.rs, expand/top_level_form.rs, src/lint/expanded_source.rs, src/lint/needless_type_fixture.rs, src/lint/rule_program.rs, src/types/typed_source.rs, tests/prelude_names.rs |
| `evaluating` (mod.rs:355, 6) | 1 | `Expander` | z03 | 1: src/cli/expansion.rs |
| `take_diagnostics_with_code` (mod.rs:363, 11) | 1 | `DiagnosticHandOver` | z01 | 1: expand/macro_value_limits.rs |
| `with_prelude` (mod.rs:375, 10) | 3 | `Expander` | z03 | 18: expand/expanded_module.rs, expand/globals.rs, expand/lint_records/macro_references.rs, expand/prelude_state.rs 10, expand/saved_definitions.rs, expand/saved_values.rs, src/cli/expansion.rs, src/lint/rule_program.rs, src/types/typed_source.rs |
| `expand` (mod.rs:387, 4) | 2 | `Expander` | z03 | 4: expand/prelude_state.rs 2, src/lint/rule_program.rs 2 |
| `into_program` (mod.rs:392, 34) | 1 | `ProgramAssembly` | z01 | 3: Expander 2, expand/session.rs |
| `take_diagnostics` (mod.rs:427, 4) | 0 | `DiagnosticHandOver` | z01 | 6: DiagnosticHandOver 2, Expander, ProgramAssembly, expand/saved_prelude/lone_prelude_module.rs, expand/session.rs |
| `structural_traits` (mod.rs:432, 7) | 0 | `StructuralTraitChecking` | m25 | 1: RustTraitDefinition |
| `check_documented_terms` (mod.rs:440, 5) | 2 | `DocumentedTermCheck` | c03 | 2: ModuleBodyExpansion, expand/session.rs |
| `documented_terms` (mod.rs:446, 8) | 2 | `DocumentedTermCheck` | c03 | 2: DocumentedTermCheck, expand/documented_terms.rs |
| `bindings` (mod.rs:455, 3) | 0 | `NameResolver` | v01 | 28: AnsweringMacroSearch, HeadForm, DocstringNotesLookup, DocumentedTermCheck, ExpansionCallbacksFacet, FailedDefiners, FailedMacroUse, FormHead 3, MacroAsFunction, MacroHead, NamePattern 2, NameResolver 2, PatternHead 3, TypeNoteScope, UnboundName, VariantPattern, WrittenTypeVariables 3, expand/bindings.rs, expand/notes_module.rs 2 |
| `noted_terms` (mod.rs:459, 18) | 2 | `DocumentedTermCheck` | c03 | 2: DocumentedTermCheck, Expander |
| `docstring_notes` (mod.rs:478, 8) | 0 | `DocstringNotesLookup` | c03 | 1: DocumentedTermCheck |
| `exported_value` (mod.rs:487, 5) | 2 | `DocstringNotesLookup` | c03 | 3: DocstringNotesLookup 3 |
| `noted_term` (mod.rs:493, 12) | 2 | `NotedTermReading` | c03 | 1: DocumentedTermCheck |
| `take_modules` (mod.rs:506, 7) | 0 | `ExpandedModules` | s02 | 1: ProgramAssembly |
| `expand_module_body` (module_body.rs:71, 17) | 1 | `ModuleBodyExpansion` | m28 | 1: SourceModuleLoad |
| `lower_pending_group` (module_body.rs:89, 13) | 4 | `ModuleBody` | m27 | 3: ModuleBodyExpansion 3 |
| `lower_source_run` (module_body.rs:103, 11) | 3 | `ModuleBody` | m27 | 1: ModuleBody |
| `register_definitions` (module_body.rs:115, 22) | 2 | `ModuleBody` | m27 | 1: ModuleBodyExpansion |
| `register_source_form` (module_body.rs:138, 13) | 4 | `ModuleBody` | m27 | 1: ModuleBody |
| `register_written_form` (module_body.rs:152, 15) | 4 | `WrittenFormRegistration` | m26 | 1: ModuleBody |
| `report_misplaced_expressions` (module_body.rs:168, 8) | 1 | `WrittenFormRegistration` | m26 | 1: WrittenFormRegistration |
| `register_spliced_forms` (module_body.rs:177, 18) | 4 | `WrittenFormRegistration` | m26 | 1: WrittenFormRegistration |
| `register_spliced_form` (module_body.rs:196, 12) | 4 | `WrittenFormRegistration` | m26 | 1: WrittenFormRegistration |
| `register_top_level` (module_body.rs:209, 33) | 4 | `WrittenFormRegistration` | m26 | 2: WrittenFormRegistration 2 |
| `register_definition` (module_body.rs:243, 16) | 4 | `KernelForms` | m26 | 1: WrittenFormRegistration |
| `register_other_definition` (module_body.rs:260, 18) | 4 | `KernelForms` | m26 | 1: KernelForms |
| `register_struct` (module_body.rs:279, 10) | 3 | `StructDefinition` | m18 | 1: KernelForms |
| `register_enum` (module_body.rs:290, 30) | 3 | `EnumDefinition` | m20 | 1: KernelForms |
| `first_enum_variant` (module_body.rs:321, 7) | 1 | `EnumDefinition` | m20 | 2: EnumDefinition 2 |
| `define_variant` (module_body.rs:329, 25) | 4 | `EnumConstructorName` | m02 | 1: EnumDefinition |
| `variant_shape` (module_body.rs:355, 19) | 2 | `EnumVariant` | m08 | 2: EnumDefinition 2 |
| `named_fields` (module_body.rs:375, 7) | 1 | `EnumVariant` | m08 | 2: EnumDefinition, EnumVariant |
| `declared_field` (module_body.rs:383, 4) | 1 | `EnumVariant` | m08 | 1: EnumDefinition |
| `is_struct_payload` (module_body.rs:388, 3) | 1 | `EnumVariant` | m08 | 2: EnumVariant 2 |
| `register_rust_trait` (module_body.rs:392, 26) | 3 | `RustTraitDefinition` | m25 | 1: KernelForms |
| `rust_trait_marker` (module_body.rs:419, 7) | 1 | `RustTraitEntryKind` | m01 | 5: RustTraitEntryKind 5 |
| `is_rust_trait_method` (module_body.rs:427, 3) | 1 | `RustTraitEntryKind` | m01 | 2: RustTraitDefinition, RustTraitEntries |
| `is_rust_trait_help` (module_body.rs:431, 3) | 1 | `RustTraitEntryKind` | m01 | 1: RustTraitClauses |
| `is_rust_trait_requires` (module_body.rs:435, 3) | 1 | `RustTraitEntryKind` | m01 | 1: RustTraitClauses |
| `is_rust_trait_associated` (module_body.rs:439, 3) | 1 | `RustTraitEntryKind` | m01 | 2: RustTraitDefinition, RustTraitEntries |
| `is_rust_trait_structural` (module_body.rs:443, 3) | 1 | `RustTraitEntryKind` | m01 | 1: RustTraitClauses |
| `register_rust_type` (module_body.rs:447, 10) | 3 | `RustTypeDefinition` | m19 | 1: KernelForms |
| `register_trait` (module_body.rs:458, 29) | 3 | `TraitDefinition` | m22 | 1: KernelForms |
| `register_impl` (module_body.rs:488, 6) | 1 | `ImplDefinition` | m24 | 1: KernelForms |
| `definition_head` (module_body.rs:495, 12) | 1 | `WrittenFormRegistration` | m26 | 1: WrittenFormRegistration |
| `register_def` (module_body.rs:508, 27) | 3 | `ValueDefinition` | m13 | 1: KernelForms |
| `register_type_name` (module_body.rs:536, 10) | 3 | `TypeName` | m03 | 3: RustTraitDefinition, RustTypeDefinition, StructDefinition |
| `lower_pending` (module_body.rs:547, 22) | 3 | `ModuleBody` | m27 | 1: ModuleBody |
| `lower_other_pending` (module_body.rs:570, 16) | 3 | `ModuleBody` | m27 | 1: KernelForms |
| `lower_def` (module_body.rs:587, 26) | 4 | `ValueDefinition` | m13 | 1: KernelForms |
| `lower_signature` (module_body.rs:614, 17) | 3 | `TypeSignature` | m12 | 1: KernelForms |
| `signature_binding` (module_body.rs:632, 18) | 3 | `TypeSignature` | m12 | 1: TypeSignature |
| `lower_struct` (module_body.rs:651, 29) | 3 | `StructDefinition` | m18 | 1: expand/module_body/pending_item.rs |
| `lower_enum` (module_body.rs:681, 38) | 3 | `EnumDefinition` | m20 | 1: expand/module_body/pending_item.rs |
| `lower_enum_rust` (module_body.rs:720, 37) | 5 | `EnumRustClause` | m03 | 1: EnumDefinition |
| `check_enum_rust_template` (module_body.rs:758, 34) | 5 | `EnumRustClause` | m03 | 1: EnumRustClause |
| `enum_rust_template_example` (module_body.rs:793, 16) | 3 | `EnumRustClause` | m03 | 1: EnumRustClause |
| `enum_parameter_names` (module_body.rs:810, 7) | 1 | `EnumRustClause` | m03 | 1: EnumRustClause |
| `lower_variant` (module_body.rs:818, 19) | 3 | `EnumDefinition` | m20 | 1: EnumDefinition |
| `variant_binding` (module_body.rs:838, 12) | 3 | `EnumConstructorName` | m02 | 1: EnumDefinition |
| `lower_variant_payload` (module_body.rs:851, 27) | 2 | `EnumVariant` | m08 | 1: EnumDefinition |
| `lower_named_payload` (module_body.rs:879, 16) | 3 | `EnumVariant` | m08 | 1: EnumVariant |
| `lower_derive` (module_body.rs:896, 30) | 3 | `DeriveDefinition` | m14 | 1: KernelForms |
| `derived_trait` (module_body.rs:927, 14) | 2 | `DeriveDefinition` | m14 | 1: DeriveDefinition |
| `lower_field_declaration` (module_body.rs:942, 13) | 2 | `FieldDeclaration` | m07 | 2: EnumVariant, StructDefinition |
| `lower_trait` (module_body.rs:956, 68) | 3 | `TraitDefinition` | m22 | 1: expand/module_body/pending_item.rs |
| `define_associated_types` (module_body.rs:1025, 24) | 4 | `TraitHeader` | m21 | 1: TraitDefinition |
| `is_associated_entry` (module_body.rs:1050, 7) | 1 | `AssociatedTypeEntry` | m02 | 4: ImplAssociatedTypes, TraitDefinition 2, TraitHeader |
| `lower_supertraits` (module_body.rs:1058, 18) | 2 | `TraitHeader` | m21 | 1: TraitDefinition |
| `lower_trait_methods` (module_body.rs:1077, 13) | 3 | `TraitMethodLowering` | m22 | 1: TraitDefinition |
| `lower_trait_method` (module_body.rs:1091, 62) | 3 | `TraitMethodLowering` | m22 | 1: TraitMethodLowering |
| `lower_trait_default` (module_body.rs:1154, 42) | 6 | `TraitDefault` | m21 | 1: TraitMethodLowering |
| `is_receiver` (module_body.rs:1197, 9) | 2 | `MethodReceiver` | m21 | 2: TraitDefault, TraitMethodLowering |
| `trait_method_scheme` (module_body.rs:1207, 27) | 5 | `TraitMethodLowering` | m22 | 1: TraitMethodLowering |
| `lower_impl` (module_body.rs:1235, 47) | 3 | `ImplDefinition` | m24 | 1: KernelForms |
| `impl_trait` (module_body.rs:1283, 7) | 2 | `ImplDefinition` | m24 | 1: ImplDefinition |
| `impl_type` (module_body.rs:1291, 19) | 3 | `ImplDefinition` | m24 | 1: ImplDefinition |
| `reject_bare_implementor` (module_body.rs:1311, 8) | 1 | `ImplDefinition` | m24 | 1: ImplDefinition |
| `bind_implementor_variables` (module_body.rs:1320, 19) | 2 | `ImplDefinition` | m24 | 1: ImplDefinition |
| `unresolved_type_variables` (module_body.rs:1340, 5) | 1 | `WrittenTypeVariables` | m09 | 1: ImplDefinition |
| `collect_unresolved_type_variables` (module_body.rs:1346, 12) | 2 | `WrittenTypeVariables` | m09 | 2: WrittenTypeVariables 2 |
| `collect_unresolved_variable` (module_body.rs:1359, 5) | 3 | `WrittenTypeVariables` | m09 | 1: WrittenTypeVariables |
| `already_found` (module_body.rs:1365, 7) | 2 | `WrittenTypeVariables` | m09 | 1: WrittenTypeVariables |
| `type_arguments` (module_body.rs:1373, 7) | 1 | `WrittenTypeVariables` | m09 | 1: WrittenTypeVariables |
| `is_type_variable` (module_body.rs:1381, 4) | 1 | `WrittenTypeVariables` | m09 | 2: ImplDefinition, WrittenTypeVariables |
| `lower_impl_associated` (module_body.rs:1386, 45) | 6 | `ImplAssociatedTypes` | m23 | 1: ImplDefinition |
| `lower_associated_entry` (module_body.rs:1432, 30) | 4 | `ImplAssociatedTypes` | m23 | 1: ImplAssociatedTypes |
| `lower_impl_methods` (module_body.rs:1463, 16) | 3 | `ImplMethods` | m23 | 1: ImplDefinition |
| `report_missing_methods` (module_body.rs:1480, 20) | 4 | `ImplMethods` | m23 | 1: ImplDefinition |
| `lower_impl_method` (module_body.rs:1501, 74) | 4 | `ImplMethods` | m23 | 1: ImplMethods |
| `implementor_variables` (module_body.rs:1576, 5) | 1 | `ImplementorBinders` | m09 | 1: ImplMethods |
| `collect_implementor_variables` (module_body.rs:1582, 12) | 2 | `ImplementorBinders` | m09 | 2: ImplementorBinders 2 |
| `wrap_implementor_binders` (module_body.rs:1595, 17) | 2 | `ImplementorBinders` | m09 | 1: ImplMethods |
| `lower_rust_trait` (module_body.rs:1613, 63) | 3 | `RustTraitDefinition` | m25 | 1: expand/module_body/pending_item.rs |
| `lower_rust_trait_entries` (module_body.rs:1677, 17) | 3 | `RustTraitEntries` | m10 | 1: RustTraitDefinition |
| `lower_rust_trait_entry` (module_body.rs:1695, 25) | 4 | `RustTraitEntries` | m10 | 1: RustTraitEntries |
| `lower_rust_trait_clause` (module_body.rs:1721, 17) | 3 | `RustTraitClauses` | m10 | 1: RustTraitEntries |
| `single_structural_clause` (module_body.rs:1739, 14) | 3 | `RustTraitClauses` | m10 | 1: RustTraitClauses |
| `lower_rust_trait_associated` (module_body.rs:1754, 18) | 2 | `RustTraitEntries` | m10 | 1: RustTraitEntries |
| `lower_rust_trait_method` (module_body.rs:1773, 24) | 3 | `RustTraitEntries` | m10 | 1: RustTraitEntries |
| `lower_rust_trait_requires` (module_body.rs:1798, 25) | 3 | `RustTraitClauses` | m10 | 1: RustTraitClauses |
| `lower_rust_trait_help` (module_body.rs:1824, 11) | 2 | `RustTraitClauses` | m10 | 1: RustTraitClauses |
| `warn_second_trait_path` (module_body.rs:1836, 10) | 3 | `RustTraitDefinition` | m25 | 1: RustTraitDefinition |
| `trait_binding_with_path` (module_body.rs:1847, 17) | 3 | `TraitPaths` | m06 | 2: RustTraitDefinition 2 |
| `lower_exports` (module_body.rs:1865, 8) | 3 | `ExportDefinition` | m17 | 1: KernelForms |
| `export_name` (module_body.rs:1874, 27) | 4 | `ExportDefinition` | m17 | 1: ExportDefinition |
| `export_trait_methods` (module_body.rs:1902, 23) | 3 | `ExportDefinition` | m17 | 1: ExportDefinition |
| `export_enum_constructors` (module_body.rs:1926, 23) | 3 | `ExportDefinition` | m17 | 1: ExportDefinition |
| `register_module_definition` (module_loading.rs:36, 12) | 1 | `KernelForms` | m26 | 1: KernelForms |
| `load_module` (module_loading.rs:49, 63) | 1 | `ModuleLoad` | l02 | 7: ExpansionCallbacksFacet, Import 2, PreludeCapture, expand/saved_prelude/lone_prelude_module.rs, expand/session.rs 2 |
| `load_source_module` (module_loading.rs:113, 22) | 1 | `SourceModuleLoad` | l02 | 17: Expander 4, ModuleLoad, expand/bindings.rs, expand/documented_terms.rs, expand/failed_definition.rs, expand/globals.rs, expand/lint_records/macro_references.rs, expand/macro_value_limits.rs, expand/notes_module.rs, expand/prelude_state.rs 3, expand/saved_values.rs, expand/session.rs |
| `read_sources` (module_loading.rs:136, 11) | 1 | `SourceModuleLoad` | l02 | 1: SourceModuleLoad |
| `module_start` (module_loading.rs:148, 4) | 1 | `SourceModuleLoad` | l02 | 1: SourceModuleLoad |
| `register_source_module` (module_loading.rs:153, 7) | 1 | `SourceModuleLoad` | l02 | 2: PreludeCapture, SourceModuleLoad |
| `import` (module_loading.rs:161, 39) | 2 | `Import` | l03 | 1: KernelForms |
| `import_names` (module_loading.rs:201, 23) | 5 | `Import` | l03 | 1: Import |
| `use_path` (module_loading.rs:225, 28) | 2 | `UsePath` | l03 | 1: Import |
| `report_hidden_local_module` (module_loading.rs:254, 16) | 3 | `HiddenModuleWarnings` | l01 | 1: UsePath |
| `report_hidden_source_module` (module_loading.rs:271, 16) | 3 | `HiddenModuleWarnings` | l01 | 1: UsePath |
| `written_by_user` (module_loading.rs:288, 3) | 1 | `SourceFiles` | v08 | 1: HiddenModuleWarnings |
| `importing_from_prelude` (module_loading.rs:292, 5) | 0 | `ImportingModule` | l01 | 1: UsePath |
| `expands_library_module` (module_loading.rs:298, 3) | 1 | `ImportingModule` | l01 | 2: ImportBinder, NameDefiner |
| `local_file_diagnosis` (module_loading.rs:302, 3) | 0 | `ImportingModule` | l01 | 2: Import, ModuleLoad |
| `importing_owner` (module_loading.rs:306, 4) | 0 | `ImportingModule` | l01 | 4: ImportingModule 2, ModuleLoad, UsePath |
| `loaded` (module_loading.rs:311, 13) | 3 | `ModuleLoad` | l02 | 2: ModuleLoad 2 |
| `read_module` (module_loading.rs:325, 9) | 1 | `SourceFiles` | v08 | 2: SourceModuleLoad 2 |
| `import_base` (module_loading.rs:335, 11) | 3 | `Import` | l03 | 1: SourceModuleLoad |
| `import_everything` (module_loading.rs:347, 18) | 2 | `ImportedName` | l03 | 1: Import |
| `import_name` (module_loading.rs:366, 16) | 4 | `ImportedName` | l03 | 1: Import |
| `bind_exported_namespaces` (module_loading.rs:383, 15) | 3 | `ImportedName` | l03 | 1: ImportedName |
| `bind_members` (module_loading.rs:399, 12) | 3 | `ImportedName` | l03 | 1: ImportedName |
| `missing_export` (module_loading.rs:412, 18) | 4 | `MissingExport` | l03 | 1: ImportedName |
| `missing_export_remedy` (module_loading.rs:431, 12) | 2 | `MissingExport` | l03 | 1: MissingExport |
| `internal_modules_export` (module_loading.rs:444, 12) | 1 | `MissingExport` | l03 | 1: MissingExport |
| `create_builtin` (module_loading.rs:457, 17) | 2 | `BuiltinModule` | l02 | 1: ModuleLoad |
| `builtin_exports` (module_loading.rs:475, 19) | 1 | `BuiltinModule` | l02 | 1: BuiltinModule |
| `survey` (module_survey.rs:14, 18) | 3 | `Expander` | z03 | 7: expand/module_survey.rs, src/cli/definition_rounds.rs, src/cli/expansion.rs 5 |
| `resolve_use` (names.rs:18, 18) | 1 | `NameResolver` | v01 | 18: BoundSelection, DeriveDefinition 2, EnumConstructorName, ExportDefinition, ImplDefinition, NamedType, NewForm, ReferenceType, RustTraitEntries 2, RustTraitImplementor, SymbolReference, TraitMethodLowering, TypeApplication, TypeSignature, WrittenFormRegistration, expand/field_bound_form.rs |
| `try_resolve_use` (names.rs:37, 7) | 1 | `NameResolver` | v01 | 4: ExportDefinition 3, NamePattern |
| `kind` (names.rs:45, 3) | 1 | `NameResolver` | v01 | 39: AnsweringMacroSearch, AnsweringMacros 2, BoundSelection 2, CompileTimeCheck, DeclaredEnums, HeadForm, DefinitionScopes, DeriveDefinition 2, EnumConstructorName, ExpansionCallbacksFacet, ExportDefinition 2, FormHead 3, GlobalValuesFacet, ImplDefinition, ImplementorBinders, ImportBinder, MacroAsFunction, MacroHead, MacroInput, NamePattern, NamedType 2, NewForm, PatternHead 2, SymbolReference 2, TraitPaths, TypeApplication, WrittenTypeBinder, TypeSignature, WrittenFormRegistration, expand/field_bound_form.rs |
| `define_local` (names.rs:49, 9) | 1 | `NameDefiner` | n05 | 6: WrittenBinder, MisplacedStruct, NamePattern, TraitHeader, WrittenTypeBinder, expand/session.rs |
| `define_global` (names.rs:59, 12) | 1 | `NameDefiner` | n05 | 9: EnumConstructorName, EnumDefinition, RustTraitDefinition 2, TraitDefinition 2, TypeName, ValueDefinition 2 |
| `define_unrecorded_global` (names.rs:72, 9) | 1 | `NameDefiner` | n05 | 1: FailedDefiners |
| `bind_import` (names.rs:82, 37) | 1 | `ImportBinder` | n05 | 2: ImportedName 2 |
| `note_bound` (names.rs:120, 13) | 2 | `NameDefiner` | n05 | 1: NameDefiner |
| `define` (names.rs:134, 41) | 5 | `NameDefiner` | n05 | 3: NameDefiner 3 |
| `remember_duplicate_definition` (names.rs:176, 5) | 2 | `DuplicateNote` | n05 | 1: NameDefiner |
| `unbound` (names.rs:182, 22) | 1 | `UnboundName` | v01 | 2: NameResolver, TermLookup |
| `is_public` (names.rs:205, 8) | 3 | `UnboundName` | v01 | 1: UnboundName |
| `definition_module` (names.rs:214, 3) | 1 | `NameResolver` | v01 | 4: DefiningCall, DefinitionScopes, DuplicateNote, UnboundName |
| `capture_prelude` (prelude_state.rs:154, 41) | 1 | `PreludeCapture` | s04 | 1: expand/prelude_state.rs |
| `assert_no_problems` (prelude_state.rs:196, 9) | 0 | `DiagnosticHandOver` | z01 | 1: PreludeCapture |
| `add_prelude_sources` (prelude_state.rs:206, 11) | 2 | `SourceFiles` | v08 | 1: expand/prelude_state.rs |
| `holds_prelude_sources` (prelude_state.rs:218, 6) | 2 | `SourceFiles` | v08 | 1: SourceFiles |
| `lower_rust_clauses` (rust_clauses.rs:118, 25) | 1 | `RustLeafClauses` | r01 | 1: RustLeafForm |
| `clause_pair` (rust_clauses.rs:144, 6) | 2 | `RustLeafClauses` | r01 | 1: RustLeafClauses |
| `lower_rust_clause` (rust_clauses.rs:151, 29) | 3 | `RustLeafClauses` | r01 | 1: RustLeafClauses |
| `parse_rust_template` (rust_clauses.rs:181, 6) | 1 | `RustLeafClauses` | r01 | 2: RustLeafForm, RustLeafClauses |
| `check_template_type_placeholders` (rust_clauses.rs:188, 21) | 1 | `RustLeafClauses` | r01 | 2: RustLeafForm, RustLeafClauses |
| `where_binders` (rust_clauses.rs:210, 6) | 1 | `RustLeafClauses` | r01 | 2: RustLeafClauses, expand/rust_clauses.rs |
| `lower_rust_type` (rust_type.rs:24, 45) | 1 | `RustTypeLowering` | v10 | 1: expand/module_body/pending_item.rs |
| `mark_unsized_parameters` (rust_type.rs:70, 20) | 1 | `UnsizedParameters` | v05 | 1: RustTypeLowering |
| `is_unsized_word` (rust_type.rs:91, 4) | 1 | `UnsizedParameters` | v05 | 1: UnsizedParameters |
| `reject_misplaced_where` (rust_type.rs:96, 9) | 2 | `RustTypeLowering` | v10 | 1: RustTypeLowering |
| `lower_rust_type_clauses` (rust_type.rs:106, 24) | 4 | `RustTypeLowering` | v10 | 1: RustTypeLowering |
| `lower_rust_type_clause` (rust_type.rs:131, 24) | 3 | `RustTypeLowering` | v10 | 1: RustTypeLowering |
| `starts_rust_clause` (rust_type.rs:156, 6) | 1 | `EnumRustTemplate` | v05 | 2: EnumDefinition, EnumRustClause |
| `enum_rust` (rust_type.rs:163, 35) | 1 | `EnumRustTemplate` | v05 | 1: EnumRustClause |
| `bare_clause` (rust_type.rs:199, 13) | 3 | `EnumRustTemplate` | v05 | 1: EnumRustTemplate |
| `enum_rust_template` (rust_type.rs:213, 12) | 2 | `EnumRustTemplate` | v05 | 1: EnumRustTemplate |
| `malformed_rust_clause` (rust_type.rs:226, 3) | 2 | `EnumRustTemplate` | v05 | 4: EnumRustTemplate 4 |
| `type_template` (rust_type.rs:230, 30) | 2 | `TypeTemplate` | v05 | 3: EnumRustTemplate, RustTypeLowering 2 |
| `check_type_placeholders` (rust_type.rs:261, 39) | 1 | `TypePlaceholders` | v04 | 2: EnumRustClause, RustTypeLowering |
| `open` (session.rs:28, 11) | 2 | `Expander` | z03 | 25: expand/session.rs, expand/top_level_form.rs, src/build/crate_lock.rs, src/cli/expansion.rs 2, src/lint/composite_forms.rs 8, src/lint/core_forms.rs 10, src/ownership/regions/result_borrows.rs, tests/cli.rs |
| `within_top_level_form` (top_level_form.rs:6, 7) | 1 | `SourceFormScope` | v07 | 3: MacroClosureLookup, MacroCompilation, expand/session.rs |
| `within_source_form` (top_level_form.rs:14, 9) | 1 | `SourceFormScope` | v07 | 2: ModuleBody, SourceFormScope |
| `within_source_run` (top_level_form.rs:24, 10) | 1 | `SourceFormScope` | v07 | 1: ModuleBody |
| `spending` (top_level_form.rs:35, 11) | 1 | `SourceFormScope` | v07 | 3: GlobalLowering, SourceFormScope 2 |
| `lower_type` (type_expr.rs:23, 11) | 1 | `TypeSelection` | t03 | 29: WrittenBinder, BoundSelection, EnumVariant, FieldDeclaration, FunctionType 2, ImplAssociatedTypes, ImplDefinition 2, ReferenceType, RustLeafForm, RustTraitEntries, RustTraitImplementor 3, RustTypeLowering, TraitMethodLowering, TypeApplication, TypeSignature, ValueDefinition, WhereType, WithType 2, expand/field_bound_form.rs, expand/mismatch_help.rs 2, expand/text_view.rs 2, expand/type_expr/kernel_application.rs |
| `lower_type_name` (type_expr.rs:35, 4) | 2 | `NamedType` | t01 | 1: TypeSelection |
| `lower_type_binding` (type_expr.rs:40, 19) | 3 | `NamedType` | t01 | 1: NamedType |
| `named_type_binding` (type_expr.rs:60, 16) | 3 | `NamedType` | t01 | 1: NamedType |
| `lower_type_application` (type_expr.rs:77, 23) | 2 | `TypeApplication` | t01 | 1: TypeSelection |
| `type_constructor` (type_expr.rs:101, 14) | 2 | `TypeApplication` | t01 | 1: TypeApplication |
| `lower_named_application` (type_expr.rs:116, 11) | 2 | `TypeApplication` | t01 | 1: TypeApplication |
| `lower_function_type` (type_expr.rs:128, 18) | 3 | `FunctionType` | t01 | 1: expand/type_expr/kernel_application.rs |
| `lower_reference_type` (type_expr.rs:147, 24) | 3 | `ReferenceType` | t01 | 1: expand/type_expr/kernel_application.rs |
| `lower_where` (type_expr.rs:172, 12) | 2 | `WhereType` | t01 | 1: expand/type_expr/kernel_application.rs |
| `lower_rust_trait_implementor` (type_expr.rs:185, 14) | 1 | `RustTraitImplementor` | t02 | 1: RustTraitEntries |
| `lower_valued_implementor` (type_expr.rs:200, 26) | 2 | `RustTraitImplementor` | t02 | 1: RustTraitImplementor |
| `lower_associated_value` (type_expr.rs:227, 13) | 1 | `RustTraitImplementor` | t02 | 1: RustTraitImplementor |
| `malformed_associated_value` (type_expr.rs:241, 8) | 1 | `RustTraitImplementor` | t02 | 2: RustTraitImplementor 2 |
| `lower_with_type` (type_expr.rs:250, 14) | 2 | `WithType` | t01 | 1: expand/type_expr/kernel_application.rs |
| `define_binder_variable` (type_expr.rs:265, 16) | 1 | `WrittenTypeBinder` | v09 | 4: ImplDefinition, RustTraitDefinition, TraitDefinition, TypeParameters |
| `lower_type_binder` (type_expr.rs:282, 20) | 1 | `WrittenTypeBinder` | v09 | 1: TypeParameters |
| `lower_bound` (type_expr.rs:303, 26) | 1 | `BoundSelection` | t03 | 5: RustTraitClauses, RustTraitEntries, TraitHeader 2, WrittenTypeBinder |
| `misplaced_where` (type_parameters.rs:18, 5) | 1 | `HeadForm` | v09 | 3: EnumDefinition, RustTypeLowering, StructDefinition |
| `head_name` (type_parameters.rs:24, 7) | 1 | `HeadForm` | v09 | 7: EnumDefinition 2, MisplacedStruct, RustTypeLowering, TraitDefinition 2, TypeName |
| `lower_head` (type_parameters.rs:32, 9) | 1 | `HeadForm` | v09 | 3: EnumDefinition, RustTypeLowering, StructDefinition |
| `lower_parameters` (type_parameters.rs:42, 9) | 1 | `TypeParameters` | t03 | 2: RustTraitImplementor, WhereType |
| `lower_parameterized` (type_parameters.rs:52, 32) | 2 | `TypeParameters` | t03 | 2: HeadForm, TypeParameters |
| `head_parts` (type_parameters.rs:85, 10) | 2 | `HeadForm` | v09 | 2: HeadForm 2 |
| `is_where` (type_parameters.rs:96, 8) | 1 | `HeadForm` | v09 | 2: HeadForm, RustTraitImplementor |
