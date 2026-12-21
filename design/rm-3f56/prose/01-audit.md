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

Round 6's answers to rm-be46 hold, as rm-c91a states. The table is round 6's, unchanged.

