import re
import sys


class Draft:
    def __init__(self, path):
        self.path = path
        self.text = open(path).read()

    def replace(self, old, new, count=1):
        found = self.text.count(old)
        if found != count:
            raise ValueError(f"expected {count} of {old!r}, found {found}")
        self.text = self.text.replace(old, new)

    def replace_every(self, old, new):
        if old not in self.text:
            raise ValueError(f"no {old!r}")
        self.text = self.text.replace(old, new)

    def entry(self, name):
        match = re.search(r"\n\*\*[a-z]\d\d `" + re.escape(name) + r"`\*\*.*?(?=\n\*\*[a-z]\d\d `|\n## )", self.text, re.S)
        if not match:
            raise ValueError(f"no entry for {name}")
        return match

    def move_entry(self, name, build, before):
        block = self.entry(name).group(0)
        self.text = self.text.replace(block, "")
        block = re.sub(r"^\n\*\*[a-z]\d\d `", f"\n**{build} `", block)
        anchor = self.entry(before).start()
        self.text = self.text[:anchor] + block + self.text[anchor:]

    def set_object_build(self, name, build):
        self.text, found = re.subn(
            r"^\| [a-z]\d\d \| `" + re.escape(name) + r"` \|", f"| {build} | `{name}` |", self.text, flags=re.M
        )
        if found != 1:
            raise ValueError(f"no object row for {name}")

    def move_build_object(self, name, source, target):
        self.edit_build_objects(source, lambda names: [other for other in names if other != name])
        self.edit_build_objects(target, lambda names: sorted(names + [name]))

    def edit_build_objects(self, build, change):
        pattern = re.compile(r"^(\| " + build + r" \| \d+ \| )([^|]*)( \|.*)$", re.M)
        match = pattern.search(self.text)
        names = re.findall(r"`([^`]+)`", match.group(2))
        changed = ", ".join(f"`{name}`" for name in change(names)) or "-"
        self.text = self.text[: match.start()] + match.group(1) + changed + match.group(3) + self.text[match.end() :]

    def set_function(self, name, owner, build):
        pattern = re.compile(r"^(\| `" + name + r"` \([^)]*\) \| \d+ \| )`[^`]+`( \| )[a-z]\d\d( \|)", re.M)
        self.text, found = pattern.subn(r"\g<1>`" + owner + r"`\g<2>" + build + r"\g<3>", self.text)
        if found != 1:
            raise ValueError(f"no appendix row for {name}")

    def report_functions_of(self, owner):
        return re.findall(r"^\| `([a-z_0-9]+)`(?: \[[A-Za-z]+\])? \([^)]*\) \| \d+ \| `" + owner + r"` \|", self.text, re.M)

    def save(self, path):
        open(path, "w").write(self.text)


class OrderFixes:
    def __init__(self, draft):
        self.draft = draft

    def apply(self):
        self.field_keyword_before_patterns()
        self.origin_queries_with_unbound_name()
        self.type_name_after_head_form()
        self.answering_macros_without_forms()
        self.temporary_handlers_name_what_they_reach()

    def field_keyword_before_patterns(self):
        self.draft.set_object_build("FieldKeyword", "p01")
        self.draft.move_build_object("FieldKeyword", "e04", "p01")
        self.draft.move_entry("FieldKeyword", "p01", "NamePattern")
        for name in ("reject_keyword_binder", "written_field_keyword", "field_keyword_arity", "keyword_label", "field_read"):
            self.draft.set_function(name, "FieldKeyword", "p01")

    def origin_queries_with_unbound_name(self):
        self.draft.set_object_build("OriginQueries", "v01")
        self.draft.move_build_object("OriginQueries", "v06", "v01")
        self.draft.move_entry("OriginQueries", "v01", "UnboundName")
        for function in self.draft.report_functions_of("OriginQueries"):
            self.draft.set_function(function, "OriginQueries", "v01")

    def type_name_after_head_form(self):
        self.draft.set_object_build("TypeName", "m03")
        self.draft.move_build_object("TypeName", "m02", "m03")
        self.draft.move_entry("TypeName", "m03", "EnumRustClause")
        for function in self.draft.report_functions_of("TypeName"):
            self.draft.set_function(function, "TypeName", "m03")

    REACHES = {
        "ModuleLoading": "ModuleLoad", "SourceModuleLoading": "SourceModuleLoad",
        "NameDefinition": "NameDefiner", "BoundLowering": "BoundSelection",
        "TypeParameterLowering": "TypeParameters", "HeadLowering": "HeadForm",
        "TypeLowering": "TypeSelection", "BinderLowering": "WrittenBinder",
        "RecoveredLowering": "ExpressionSelection", "ImplementorLowering": "RustTraitImplementor",
        "MacroAnswer": "AnsweringMacroSearch", "LoweredGlobal": "GlobalLowering",
        "BodyLowering": "Body", "ExpressionLowering": "ExpressionSelection", "Importing": "Import",
        "ImportBinding": "ImportBinder", "LambdaLowering": "FunctionForm",
        "FailedDefinitionBinding": "FailedDefiners", "HeadExpansion": "HeadExpansionRun",
        "DocumentedTermChecking": "DocumentedTermCheck", "PendingMacroCompilation": "MacroCompilation",
        "MacroApplication": "MacroApplicationRun", "TrialExpansion": "TrialExpansionRun",
        "MacroClosureRequest": "MacroClosureLookup", "CompileTimeChecking": "CompileTimeCheck",
    }

    def temporary_handlers_name_what_they_reach(self):
        self.draft.replace(
            "| Request | First asked in | By | Final handler in |\n| --- | --- | --- | --- |",
            "| Request | First asked in | By | Final handler in | Reaches |\n| --- | --- | --- | --- | --- |",
        )
        for request, reached in self.REACHES.items():
            pattern = re.compile(r"^(\| `" + request + r"` \| [a-z]\d\d \| `[A-Za-z]+` \| [a-z]\d\d \|)$", re.M)
            self.draft.text, found = pattern.subn(r"\g<1> `" + reached + "` |", self.draft.text)
            if found != 1:
                raise ValueError(f"no temporary handler row for {request}")

    def answering_macros_without_forms(self):
        self.draft.set_function("record_answering_macros", "ModuleBodyExpansion", "m28")
        self.draft.set_function("note_global", "NameDefiner", "n05")



class DriftEdits:
    def __init__(self, draft):
        self.draft = draft

    def apply(self):
        self.rejected_definitions()
        self.new_files_of_main()
        self.answering_macros_entries()
        self.field_reads()

    def rejected_definitions(self):
        draft = self.draft
        draft.replace("| `FailedBodyNames` | FailedDefinitions | 2 |", "| `RejectedDefinitions` | FailedDefinitions | 2 |")
        draft.replace("`DeclaredNames`, `FailedBodyNames`, `DuplicateDefinitions` | the macro step", "`DeclaredNames`, `RejectedDefinitions`, `DuplicateDefinitions` | the macro step")
        draft.replace(
            "| `failed_body_definitions` | 3 | `failed` | `FailedBodyNames` | `Source<FailedBodyNames>` |",
            "| `rejected_definitions` | 3 | `failed` | `RejectedDefinitions` | `Source<RejectedDefinitions>`, asked by `Body` and `ExpressionSelection` |",
        )
        draft.replace(
            "| `failed_body_names.rs` | `FailedBodyNames` | `FailedBodyNames` pub(in crate::expand) | 20 |",
            "| `rejected_definitions.rs` | existing `rejected_definitions.rs` | `RejectedDefinitions` pub(in crate::expand) | 29 |",
        )
        draft.replace(
            "| n01 | `FailedBodyNames` | owner | `state/failed/failed_body_names.rs` | 0 | 0 | 0 | 0 | 20 |\n",
            "",
        )
        draft.replace(
            "| s03 | `FailedDefinitions` |",
            "| s03 | `RejectedDefinitions` | existing | `state/failed/rejected_definitions.rs` | 0 | 0 | 0 | 0 | 0 |\n| s03 | `FailedDefinitions` |",
        )
        draft.edit_build_objects("n01", lambda names: [name for name in names if name != "FailedBodyNames"])
        draft.edit_build_objects("s03", lambda names: sorted(names + ["RejectedDefinitions"]))
        draft.replace("- State: declared: DeclaredNames, failed_body: FailedBodyNames, duplicates: DuplicateDefinitions. Injected: default.",
                      "- State: declared: DeclaredNames, rejected: RejectedDefinitions, duplicates: DuplicateDefinitions. Injected: default.")
        draft.replace("Uses: `DeclaredNames`, `DuplicateDefinitions`, `FailedBodyNames`. Used by: `Expansion`, `NameDefiner`.",
                      "Uses: `DeclaredNames`, `DuplicateDefinitions`, `RejectedDefinitions`. Used by: `Expansion`, `NameDefiner`.")
        old_entry = draft.entry("FailedBodyNames").group(0)
        draft.text = draft.text.replace(old_entry, "")
        anchor = draft.entry("FailedDefinitions").start()
        draft.text = draft.text[:anchor] + self.REJECTED_ENTRY + draft.text[anchor:]
        draft.replace_every("`Source<DeclaredNames>`, `Source<FailedBodyNames>`, `Source<Scopes>`", "`Source<DeclaredNames>`, `Source<Scopes>`")
        draft.replace_every("`Source<DeclaredNames>`, `Source<FailedBodyNames>`, `Source<ModuleNotes>`", "`Source<DeclaredNames>`, `Source<ModuleNotes>`")
        draft.replace("- Bounds: `BodyItemLowering`, `FailedBodyBinding`, `TypeNoteScope`, `Source<TypeNote>`. Uses: `FailedBodyNames`, `TypeNoteScope`.",
                      "- Bounds: `BodyItemLowering`, `FailedBodyBinding`, `TypeNoteScope`, `Source<RejectedDefinitions>`, `Source<TypeNote>`. Uses: `TypeNoteScope`.")
        draft.replace("- Takes: `bind_failed_body_names` (1), `bind_failed_body_name` (1), `forget_failed_body_definitions` (1).",
                      "- Takes: `bind_failed_body_names` (1), `bind_failed_body_name` (1), `bind_rejected_definitions` (1), `bind_failed_body_values` (2).")
        draft.replace("| n02 | `FailedBodyDefinitions` | form | `failed/failed_body_definitions.rs` | 1 | 4 | 0 | 3 | 38 |",
                      "| n02 | `FailedBodyDefinitions` | form | `failed/failed_body_definitions.rs` | 1 | 5 | 0 | 3 | 65 |")
        draft.replace("| `failed_body_definitions.rs` | `FailedBodyDefinitions` | `FailedBodyDefinitions` pub(in crate::expand) | 38 |",
                      "| `failed_body_definitions.rs` | `FailedBodyDefinitions` | `FailedBodyDefinitions` pub(in crate::expand) | 65 |")
        selection = draft.entry("ExpressionSelection")
        block = selection.group(0)
        changed = re.sub(r"(- Asks: )([^.]*)\.", lambda match: match.group(1) + self.with_name(match.group(2), "`Source<RejectedDefinitions>`") + ".", block, count=1)
        draft.text = draft.text.replace(block, changed)

    REJECTED_ENTRY = """
**s03 `RejectedDefinitions`** (existing, `state/failed/rejected_definitions.rs`)

- Responsibility: Collects the `def` forms a body rejected while one body item lowers, so the body binds their names as placeholders.
- State: names: Option<Vec<Form>>. Injected: default.
- Bounds: none. Uses: `DefParts`. Used by: `Body`, `ExpressionSelection`, `FailedDefinitions`, `SourceHandlers`.
- SOLID: S, collects the rejected `def` forms of one body item; O, unchanged by this plan beyond its move to `state/failed/rejected_definitions.rs`; it changes only when what it holds changes; L, no trait; `FailedDefinitions` holds it by its concrete type; I, it names no request; D, it depends on `DefParts` only; never on `Expansion` or `Expander`.
- Shape: 1 field, 3 inherent methods, 0 trait methods (3 non-private counting trait methods). Today's `rejected_definitions.rs`, which replaced the `failed_body_definitions` vector after round 6 measured; its owner `FailedBodyNames` is gone, and `RestOfBody` records the failed bindings it forgets.
"""

    def with_name(self, written, name):
        names = re.findall(r"`[^`]+`", written)
        return ", ".join(sorted(set(names + [name]), key=lambda item: item.strip("`")))

    def new_files_of_main(self):
        draft = self.draft
        draft.replace("| `binder_site.rs` | existing `binder_site.rs` | nothing | 26 |\n",
                      "| `binder_site.rs` | existing `binder_site.rs` | nothing | 26 |\n| `def_parts.rs` | existing `def_parts.rs` | `DefParts` pub(in crate::expand) | 23 |\n")
        draft.replace("| `program_entry.rs` | existing `program_entry.rs` | nothing | 6 |\n",
                      "| `program_entry.rs` | existing `program_entry.rs` | nothing | 6 |\n"
                      "| `shadowed_names.rs` | existing `shadowed_names.rs` | `ShadowedNames` pub (the crate's API, through `mod.rs`) | 47 |\n"
                      "| `top_level_lookup.rs` | existing `top_level_lookup.rs` | nothing | 42 |\n")
        draft.replace("| s03 | `RejectedDefinitions` |", "| s03 | `DefParts` | existing | `shape/def_parts.rs` | 0 | 0 | 0 | 0 | 0 |\n| s03 | `RejectedDefinitions` |")
        draft.edit_build_objects("s03", lambda names: sorted(names + ["DefParts"]))
        draft.replace("| z01 | `DiagnosticHandOver` |",
                      "| z01 | `ShadowedNames` | existing | `assembly/shadowed_names.rs` | 0 | 0 | 0 | 0 | 0 |\n"
                      "| z01 | `TopLevelLookup` | existing | `assembly/top_level_lookup.rs` | 0 | 0 | 0 | 0 | 0 |\n"
                      "| z01 | `DiagnosticHandOver` |")
        draft.edit_build_objects("z01", lambda names: sorted(names + ["ShadowedNames", "TopLevelLookup"]))
        anchor = draft.entry("RejectedDefinitions").start()
        draft.text = draft.text[:anchor] + self.DEF_PARTS_ENTRY + draft.text[anchor:]
        anchor = draft.entry("DiagnosticHandOver").start()
        draft.text = draft.text[:anchor] + self.ASSEMBLY_ENTRIES + draft.text[anchor:]
        assembly = draft.entry("ProgramAssembly")
        block = assembly.group(0)
        changed = re.sub(r"(Uses: )([^.]*)\.", lambda match: match.group(1) + self.with_name(self.with_name(match.group(2), "`ShadowedNames`"), "`TopLevelLookup`") + ".", block, count=1)
        draft.text = draft.text.replace(block, changed)
        draft.replace("`misplaced_definition.rs` (`MisplacedDef`, `MisplacedStruct`, `SplicedDo`; its `module_level_problems.rs` moves to `problems/`)",
                      "`body_items.rs` (today's name of round 6's `misplaced_definition.rs`, which also took the body-item functions of `expression.rs`: `Body`, `BodyItemSelection`, `MisplacedDef`, `MisplacedStruct`, `SplicedDo`; its `module_level_problems.rs` moves to `problems/`)")
        draft.replace("existing `misplaced_definition/module_level_problems.rs`", "existing `body_items/module_level_problems.rs`")

    DEF_PARTS_ENTRY = """
**s03 `DefParts`** (existing, `shape/def_parts.rs`)

- Responsibility: Reads a written `def` form's binder and value.
- State: binder and value forms. Injected: `of(form)`.
- Bounds: none. Uses: none. Used by: `MisplacedDef`, `RejectedDefinitions`.
- SOLID: S, reads a written `def` form's parts; O, unchanged by this plan beyond its move to `shape/def_parts.rs`; L, no trait; I, it names no request; D, it depends on `BinderForm` only.
- Shape: 2 fields, 2 inherent methods, 0 trait methods (2 non-private counting trait methods). Today's `def_parts.rs`; it replaced `Expander::misplaced_def_parts` after round 6 measured.
"""

    ASSEMBLY_ENTRIES = """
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
"""

    def field_reads(self):
        for field, before, after in (("tables.bindings", 53, 54), ("modules", 37, 38), ("form_budgets", 17, 16), ("tables.table", 12, 13)):
            self.draft.replace(f"| `{field}` | {before} |", f"| `{field}` | {after} |")
        self.draft.replace("| total | 394 | | | |", "| total | 396 | | | |")
        self.draft.replace("The stage's functions read `Expander`'s fields 394 times", "The stage's functions read `Expander`'s fields 396 times on `59561cea0` (394 on round 6's `b6822b834`; `field_reads.py` counts both)")

    def answering_macros_entries(self):
        draft = self.draft
        draft.replace("- Takes: `note_global` (1), `record_answering_macros` (1).\n", "- Takes: nothing of `Expander`'s; it takes the `global_macros` field.\n")
        draft.replace("Holds the answering macros' rows; `AnsweringMacroSearch` asks `MacroAnswer` and reads them.",
                      "Holds the answering macros' rows: `note(binding, binder)`, `take_module(module, resolver)` and `keep(rows)`. `NameDefiner` notes a row; `ModuleBodyExpansion` takes a module's rows and asks `MacroAnswer` for each.")
        draft.replace("| v03 | `AnsweringMacros` | owner | `state/macros/answering_macros.rs` | 1 | 4 | 0 | 3 | 23 |",
                      "| v03 | `AnsweringMacros` | owner | `state/macros/answering_macros.rs` | 1 | 3 | 0 | 3 | 20 |")
        draft.replace("| `answering_macros.rs` | `AnsweringMacros` | `AnsweringMacros` pub(in crate::expand) | 23 |",
                      "| `answering_macros.rs` | `AnsweringMacros` | `AnsweringMacros` pub(in crate::expand) | 20 |")
        expansion = draft.entry("ModuleBodyExpansion")
        block = expansion.group(0)
        changed = re.sub(r"(- Bounds: )([^.]*)\.", lambda match: match.group(1) + self.with_name(self.with_name(self.with_name(match.group(2), "`MacroAnswer`"), "`NameResolution`"), "`Source<BindingArena>`") + ".", block, count=1)
        changed = re.sub(r"- Takes: (.*)\n", lambda match: "- Takes: " + match.group(1).rstrip(".") + ", `record_answering_macros` (1), which takes the module's rows from `AnsweringMacros` and asks `MacroAnswer` for each in place of today's `answered_function`.\n", changed, count=1) if "- Takes:" in changed else changed.rstrip("\n") + "\n- Takes: `record_answering_macros` (1), which takes the module's rows from `AnsweringMacros` and asks `MacroAnswer` for each in place of today's `answered_function`.\n"
        draft.text = draft.text.replace(block, changed)
        definer = draft.entry("NameDefiner")
        block = definer.group(0)
        changed = re.sub(r"- Takes: (.*)\n", lambda match: "- Takes: " + match.group(1).rstrip(".") + ", `note_global` (1).\n", block, count=1)
        draft.text = draft.text.replace(block, changed)
        draft.replace("| `answered_function` (introduced.rs:43, 6) | 2 | `AnsweringMacroSearch` | n03 | 2: AnsweringMacroSearch, AnsweringMacros |",
                      "| `answered_function` (introduced.rs:43, 6) | 2 | `AnsweringMacroSearch` | n03 | 2: AnsweringMacroSearch, ModuleBodyExpansion |")



class HostAndHandoffEdits:
    def __init__(self, draft):
        self.draft = draft
        self.drift = DriftEdits(draft)

    def apply(self):
        self.macro_host()
        self.expansion_handoffs()
        self.saved_modules()
        self.prelude_state_beside_the_graph()

    MOVED_TO_GRAPH = {
        "prelude_state.rs": ("PreludeState", "`PreludeState`, existing `prelude_state.rs` | `PreludeState` pub (the crate's API) | 99"),
        "prelude_tables.rs": ("PreludeTables", "`PreludeTables` | `PreludeTables` pub(in crate::expand) | 40"),
        "saved_modules.rs": ("SavedModules", "`SavedModules` | `SavedModules` pub(in crate::expand) | 14"),
        "unreadable_prelude.rs": ("UnreadablePrelude", "`UnreadablePrelude` | `UnreadablePrelude` pub (the crate's API) | 15"),
    }

    def prelude_state_beside_the_graph(self):
        draft = self.draft
        rows = []
        for file, (name, row) in self.MOVED_TO_GRAPH.items():
            draft.replace(f"| `{file}` | {row} |\n", "")
            rows.append(f"| `{file}` | {row} |")
            draft.replace_every(f"`state/saved/{file}`", f"`state/modules/saved_prelude/{file}`")
        folder = ("**`state/modules/saved_prelude/`** groups the saved prelude a run is given: its state, the tables it serializes and the error of reading it. "
                  "It sits under the module graph because the graph holds the pending prelude until the prelude path first loads, and it names the groups it serializes, "
                  "which name nothing of the module graph; the read-back layers the groups keep (`SavedDefinitions`, `SavedValues`) stay in `state/saved/`. "
                  "It hides the serialized layout.\n\n| File | Holds | Exposed beyond the folder | Lines |\n| --- | --- | --- | ---: |\n" + "\n".join(sorted(rows)) + "\n\n")
        anchor = draft.text.index("**`state/records/`**")
        draft.text = draft.text[:anchor] + folder + draft.text[anchor:]
        draft.replace("| `saved_prelude.rs` | `SavedPrelude`, existing `saved_prelude.rs` | `SavedPrelude` pub (the crate's API) | 54 |\n", "")
        draft.replace("| `project_file_module.rs` |", "| `saved_prelude.rs` | `SavedPrelude`, existing `saved_prelude.rs` | `SavedPrelude` pub (the crate's API) | 54 |\n| `project_file_module.rs` |")
        draft.replace_every("`state/saved/saved_prelude.rs`", "`prelude/saved_prelude.rs`")
        block = draft.entry("PreludeState").group(0)
        changed = re.sub(r"(Uses: )([^.]*)\.", lambda match: match.group(1) + ", ".join(
            sorted(set(re.findall(r"`[^`]+`", match.group(2)) + ["`ProgramBindings`", "`MacroRecords`", "`TypeDeclarations`", "`CompileTimeValues`", "`SavedModules`"]), key=lambda item: item.strip("`"))) + ".", block, count=1)
        draft.text = draft.text.replace(block, changed)

    def saved_modules(self):
        draft = self.draft
        draft.replace("| `saved_definitions.rs` | `SavedDefinitions`, existing `saved_definitions.rs` |",
                      "| `saved_modules.rs` | `SavedModules` | `SavedModules` pub(in crate::expand) | 14 |\n| `saved_definitions.rs` | `SavedDefinitions`, existing `saved_definitions.rs` |")
        draft.replace("| s02 | `CompileTimeValues` |",
                      "| s02 | `SavedModules` | value | `state/saved/saved_modules.rs` | 2 | 0 | 0 | 0 | 14 |\n| s02 | `CompileTimeValues` |")
        draft.edit_build_objects("s02", lambda names: sorted(names + ["SavedModules"]))
        anchor = draft.entry("CompileTimeValues").start()
        draft.text = draft.text[:anchor] + self.SAVED_MODULES_ENTRY + draft.text[anchor:]

    def macro_host(self):
        draft = self.draft
        draft.replace("| h02 | `MacroHost` | host | `expansion/host.rs` | 1 | 1 | 8 | 9 | 70 |",
                      "| h02 | `GroupLending` | handlers | `expansion/host/group_lending.rs` | 0 | 0 | 0 | 0 | 75 |\n"
                      "| h02 | `MacroHost` | host | `expansion/host.rs` | 1 | 1 | 3 | 4 | 20 |")
        draft.edit_build_objects("h02", lambda names: sorted(names + ["GroupLending"]))
        draft.replace("| `host.rs` | `MacroHost`, module declarations | `MacroHost` pub(in crate::expand::expansion) | 70 |",
                      "| `host.rs` | `MacroHost`, module declarations | `MacroHost` pub(in crate::expand::expansion) | 20 |")
        draft.replace("| `global_values_facet.rs` | `GlobalValuesFacet` | `GlobalValuesFacet` pub(in crate::expand::expansion) | 10 |\n",
                      "| `global_values_facet.rs` | `GlobalValuesFacet` | `GlobalValuesFacet` pub(in crate::expand::expansion) | 10 |\n"
                      "| `group_lending.rs` | `GroupLending` | nothing | 75 |\n")
        draft.replace("**`expansion/host/`** groups the host's recursive facets and the interpreter run.",
                      "**`expansion/host/`** groups the host's recursive facets, the eight `Lent<MacroHost>` impls and the interpreter run. It hides how each group's facet is built: the interpreter sees only `Host::lend`.")
        old = draft.entry("MacroHost").group(0)
        draft.text = draft.text.replace(old, self.MACRO_HOST_ENTRY)
        anchor = draft.entry("MacroHost").start()
        draft.text = draft.text[:anchor] + self.GROUP_LENDING_ENTRY + draft.text[anchor:]

    SAVED_MODULES_ENTRY = """
**s02 `SavedModules`** (value, `state/saved/saved_modules.rs`)

- Responsibility: The part of the module graph the saved prelude keeps: the module notes and the expanded modules in load order.
- State: notes: ModuleNotes, expanded: ExpandedModules, serialized in that order. Injected: `PreludeCapture`, from the `ModuleGraph` it takes; `PreludeInstall` moves both back into the graph.
- Bounds: none. Uses: `ExpandedModules`. Used by: `PreludeCapture`, `PreludeInstall`, `PreludeState`.
- SOLID: S, the saved part of the module graph; O, a new saved module table is one more field; L, plain data; I, it names no request; D, it depends on owner types only.
- Shape: 2 fields, 0 methods. `ModuleGraph` holds `&'s mut SourceMap` and cannot be deserialized, so its two saved tables travel in this value. With `ProgramBindings`, `MacroRecords`, `TypeDeclarations` and `CompileTimeValues` it replaces `PreludeState`'s field `tables: ExpansionTables`, in today's field order, so `prelude-state.bin` keeps its bytes.
"""

    MACRO_HOST_ENTRY = """
**h02 `MacroHost`** (host, `expansion/host.rs`)

- Responsibility: The interpreter's host for one run over the context. It holds the context and nothing else; each group a built-in asks for is lent by that group's `Lent<MacroHost>` impl in `GroupLending`.
- State: `expansion: &mut Expansion<'s>`. Injected: `MacroHost::new(expansion)`, by `InterpreterRun`.
- Asks: none. Uses: none, since trait resolution finds the impls of GroupLending through the bound of Host::lend. Used by: `GroupLending`, `InterpreterRun`.
- SOLID: S, the host of one interpreter run; O, a new group of built-ins is one `Lent<MacroHost>` impl in `GroupLending` and one bound of `HostDispatch`'s blanket impl; no method of `MacroHost` changes; L, it implements `Host` (no required method), as `RuleHost` and the test `PartialHost` do, and receives `HostDispatch` from its one blanket impl; the interpreter runs the three the same way; I, it asks nothing of the context; D, it depends on `Expansion` only.
- Shape: 1 field, 1 inherent method (`new`), 3 trait methods: `Host::lend` (provided, generic over the group) and `HostDispatch::run_builtin` and `read_global` (blanket): 4 non-private counting trait methods. Round 6's eight lending methods of `Host` are gone: a group is the receiver of its own `lend`, as a request is of its own `handle`.
- Takes: `global_values` (2), `module_queries` (7), `definition_queries` (5), `module_notes` (3), `name_comparison` (3), `expansion_callbacks` (7), `source_queries` (5), `warnings` (3): each becomes the `lend` of its group's impl in `GroupLending`.
"""

    GROUP_LENDING_ENTRY = """
**h02 `GroupLending`** (handlers, `expansion/host/group_lending.rs`)

- Responsibility: Lends each of the eight groups of built-ins to a `MacroHost` call: `impl Lent<MacroHost<'_, 's>> for dyn Warnings` builds `WarningsFacet` on the stack from the one owner it writes and passes it to the built-in, and likewise for the other seven.
- State: none. Injected: none; each impl takes the host as its argument.
- Asks: none. Uses: `MacroHost`, `GlobalValuesFacet`, `ExpansionCallbacksFacet`, `WarningsFacet`, `ModuleQueriesFacet`, `DefinitionQueriesFacet`, `ModuleNotesFacet`, `NameComparisonFacet`, `SourceQueriesFacet`. Used by: no file names it: `Host::lend` reaches each impl through the bound `G: Lent<Self>`.
- SOLID: S, lends the groups to the macro host; O, a new group is one impl here; L, `RuleHost` and `PartialHost` implement `Lent` for the same eight groups, granting or refusing each; I, it asks nothing of the context; D, it depends on `Expansion`, `MacroHost` and the facets.
- Shape: no type of its own. Each group trait object (`dyn Warnings` and the seven others) receives one `lend` per host it is lent to: 3 (`MacroHost`, `RuleHost`, `PartialHost`).
"""

    def expansion_handoffs(self):
        draft = self.draft
        draft.replace("| s04 | `Expansion` | group | `expansion.rs` | 10 | 1 | 0 | 1 | 70 |",
                      "| s04 | `Expansion` | group | `expansion.rs` | 10 | 3 | 0 | 3 | 95 |\n"
                      "| s04 | `ExpansionGroups` | group | `expansion/groups.rs` | 9 | 0 | 0 | 0 | 25 |")
        draft.replace("| s04 | `ExpansionGroups` |",
                      "| s04 | `ExpansionReading` | group | `expansion/reading.rs` | 4 | 0 | 0 | 0 | 15 |\n| s04 | `ExpansionGroups` |")
        draft.edit_build_objects("s04", lambda names: sorted(names + ["ExpansionGroups", "ExpansionReading"]))
        draft.replace("| `expansion.rs` | `Expansion`, module declarations | `Expansion` pub(in crate::expand) | 70 |",
                      "| `expansion.rs` | `Expansion`, module declarations | `Expansion` pub(in crate::expand); its fields private to `expansion/` | 95 |")
        draft.replace("| `host.rs` | `MacroHost`, module declarations |",
                      "| `groups.rs` | `ExpansionGroups` | `ExpansionGroups` pub(in crate::expand) | 25 |\n| `host.rs` | `MacroHost`, module declarations |")
        draft.replace("| `lowering.rs` | module declarations | nothing | 0 |\n| `runs.rs` |",
                      "| `lowering.rs` | module declarations | nothing | 0 |\n| `reading.rs` | `ExpansionReading` | `ExpansionReading` pub(in crate::expand) | 15 |\n| `runs.rs` |")
        old = draft.entry("Expansion").group(0)
        draft.text = draft.text.replace(old, self.EXPANSION_ENTRY + self.GROUPS_ENTRY)
        anchor = draft.entry("Handled").start()
        draft.text = draft.text[:anchor] + self.READING_ENTRY + draft.text[anchor:]
        for name in ("PreludeCapture", "LonePreludeModule", "ProgramAssembly"):
            self.add_use(name, "`ExpansionGroups`")
        self.add_use("SessionReading", "`ExpansionReading`")
        draft.replace("- State: `expansion: &Expansion<'s>`, `entry: EntryScope`. Injected: `ExpansionSession::reading(&self)`.",
                      "- State: `reading: ExpansionReading<'a, 's>`, `entry: EntryScope`. Injected: `ExpansionSession::reading(&self)`, from `Expansion::reading`.")
        draft.replace("**`expansion/`** groups the context and every impl that names it: the handlers of every request, the registries, the scope changes, the sources, the host and the prelude install. Nothing outside the roots names this folder.",
                      "**`expansion/`** groups the context and every impl that reads its fields: the handlers of every request, the registries, the scope changes, the sources, the host and the prelude install. It hides the context's fields: they are private to `expansion.rs`, so only this folder reads them, and the roots get the groups only through `Expansion::into_groups` and `Expansion::reading`. Nothing outside the roots names this folder.")

    def add_use(self, name, used):
        block = self.draft.entry(name).group(0)
        changed = re.sub(r"(Uses: )([^.]*)\.", lambda match: match.group(1) + self.drift.with_name(match.group(2), used) + ".", block, count=1)
        self.draft.text = self.draft.text.replace(block, changed)

    EXPANSION_ENTRY = """
**s04 `Expansion`** (group, `expansion.rs`)

- Responsibility: Holds the ten state groups of one expansion run. Only `expansion/` reads them; the roots take them through two handoffs.
- State: the ten groups, as private fields from z03 (until then `pub(in crate::expand)`, because the unmoved methods of `Expander` read them). Injected: `Expansion::new(sources, module_sources)`; `PreludeInstall` fills it from a saved prelude.
- Bounds: none. Uses: `ProgramBindings`, `MacroRecords`, `CompileTimeValues`, `TypeDeclarations`, `ModuleGraph`, `Reports`, `FailedDefinitions`, `ExpansionLimits`, `SessionRecords`, `ExpansionContext`, `ExpansionGroups`, `ExpansionReading`.
- SOLID: S, holds the state of one run; O, a new handoff is a new group and one field here (10 of 10); a new request adds a type and a handler, never a method here; L, the concrete context: every handler is written for it, and a form's test substitutes a fixture context that handles the form's requests; I, it names no request; D, it depends on the ten groups and the two handoff types.
- Shape: 10 fields, 3 inherent methods, 0 trait methods (3 non-private): `new`; `into_groups(self) -> ExpansionGroups<'s>`, for the three roots that consume a finished expansion (`ProgramAssembly`, `PreludeCapture`, `LonePreludeModule`); `reading(&self) -> ExpansionReading<'_, 's>`, for `SessionReading`'s shared queries. Every other root reaches state through requests. Rust makes a private field visible to the module that declares it and its descendants, so the compiler, not a convention, keeps every other folder off the fields once z03 drops their visibility.
"""

    GROUPS_ENTRY = """
**s04 `ExpansionGroups`** (group, `expansion/groups.rs`)

- Responsibility: The groups of a finished expansion, handed by value to the root that consumes it.
- State: the nine groups but the context, as public fields (rule 4). Injected: `Expansion::into_groups`.
- Bounds: none. Uses: `ProgramBindings`, `MacroRecords`, `CompileTimeValues`, `TypeDeclarations`, `ModuleGraph`, `Reports`, `FailedDefinitions`, `ExpansionLimits`, `SessionRecords`. Used by: `Expansion`, `LonePreludeModule`, `PreludeCapture`, `ProgramAssembly`.
- SOLID: S, the handoff of a finished expansion; O, a new group is one more field (9 of 10); L, plain data; I, it names no request; D, it depends on the groups only.
- Shape: 9 fields, 0 methods.
"""

    READING_ENTRY = """
**s04 `ExpansionReading`** (group, `expansion/reading.rs`)

- Responsibility: Shared borrows of the groups a session's read-only queries and the stage's unit tests read.
- State: `bindings: &ProgramBindings`, `modules: &ModuleGraph<'s>`, `records: &SessionRecords`, `context: &ExpansionContext`. Injected: `Expansion::reading(&self)`.
- Bounds: none. Uses: `ProgramBindings`, `ModuleGraph`, `SessionRecords`, `ExpansionContext`. Used by: `Expansion`, `SessionReading`.
- SOLID: S, the shared handoff for `&self` queries; O, a new query over another group is one more field (4 of 10); L, plain data; I, it names no request; D, it depends on the groups only.
- Shape: 4 fields, 0 methods. It keeps `session.reading()` a `&self` call, as rm-be46 asked, and lets a unit test read several owners at once from s04.
"""



class ComputedLines:
    LISTED = 12

    def __init__(self, path):
        self.path = path

    def apply(self, draft):
        from design_data import DesignReport
        from check_design import ObjectDependencies
        draft.save(self.path)
        report = DesignReport(self.path)
        dependencies = ObjectDependencies(report)
        users = {name: set() for name in report.objects}
        for design_object in report.objects.values():
            for name in dependencies.named(design_object):
                users[name].add(design_object.name)
        for name, names in users.items():
            self.rewrite_used_by(draft, name, sorted(names))
        self.rewrite_kinds(draft, report)

    def rewrite_used_by(self, draft, name, names):
        try:
            block = draft.entry(name).group(0)
        except ValueError:
            return
        match = re.search(r"Used by: ((?:`[^`]+`(?:, )?)+(?:, and \d+ more)?)\.\n", block)
        if not match or not names:
            return
        shown = ", ".join(f"`{other}`" for other in names[: self.LISTED])
        if len(names) > self.LISTED:
            shown += f", and {len(names) - self.LISTED} more"
        changed = block[: match.start(1)] + shown + block[match.end(1) :]
        draft.text = draft.text.replace(block, changed)

    def rewrite_kinds(self, draft, report):
        from collections import Counter
        counts = Counter(design_object.kind for design_object in report.objects.values())
        rows = "\n".join(f"| {kind} | {count} |" for kind, count in sorted(counts.items(), key=lambda item: (-item[1], item[0])))
        table = f"| Kind | Count |\n| --- | ---: |\n{rows}\n| total | {sum(counts.values())} |\n"
        draft.text = re.sub(r"\| Kind \| Count \|\n\| --- \| ---: \|\n(?:\|.*\|\n)+", lambda _: table, draft.text, count=1)


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: revise7.py <draft.md> <output.md>")
    draft = Draft(sys.argv[1])
    OrderFixes(draft).apply()
    DriftEdits(draft).apply()
    HostAndHandoffEdits(draft).apply()
    ComputedLines(sys.argv[2]).apply(draft)
    draft.save(sys.argv[2])


if __name__ == "__main__":
    main()
