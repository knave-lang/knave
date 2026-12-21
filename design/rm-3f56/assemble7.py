import re
import sys

from revise7 import Draft


class Assembly:
    def __init__(self, draft, prose):
        self.draft = draft
        self.prose = prose

    def text(self, name):
        return open(f"{self.prose}/{name}").read()

    def section(self, heading, until):
        start = self.draft.text.index(heading)
        return self.draft.text[start : self.draft.text.index(until, start)]

    def apply(self):
        draft = self.draft
        head_end = draft.text.index("## 1. The audit of decision rm-be46")
        draft.text = self.text("00-head.md") + "\n" + draft.text[head_end:]
        draft.replace("## 1. The audit of decision rm-be46, finding by finding\n\n", self.text("01-audit.md"))
        draft.replace("- `Expansion` implements no trait. Its methods: `new`. Its fields: the nine groups and `ExpansionContext`.\n", self.text("02-counting-bullets.md"))
        draft.replace(self.section("### 4.6 The interpreter's host", "### 4.7"), self.text("04-6-host.md") + "\n")
        draft.replace("\n### 4.10 Why no object", self.text("04-9-add.md") + "\n### 4.10 Why no object")
        draft.replace("- `Expansion` holds the nine groups and the context value and has one method, its constructor.",
                      "- `Expansion` holds the nine groups and the context value and has three methods: its constructor and the two handoffs. Only `expansion/` reads its fields.")
        draft.replace("- Only `expansion/` and the roots name `Expansion`; no form, kind, view or owner does.",
                      "- Only `expansion/` and the roots name `Expansion`, and only `expansion/` reads its fields; no form, kind, view or owner does.")
        draft.replace(self.section("### 4.11 The prototype", "## 5."), self.text("04-11-proto.md") + "\n")
        draft.replace(self.section("## 5. The checks", "## 6."), self.text("05-checks.md") + "\n")
        draft.replace(self.section("## 6. The end state", "## 7."), self.text("06-roots.md") + "\n")
        draft.replace("\n## 8. The module tree", self.text("07-3-add.md") + "\n## 8. The module tree")
        draft.replace("**`expansion/runs/`** \n",
                      "**`expansion/runs/`** groups the handlers of the requests that run one step of the stage, a macro application, a module load, a failed definition's names, a compile-time evaluation, and the prelude install. Each builds the form its request names and runs it with the context; they change together when such a step is added. It hides which form answers each request. They are apart from `expansion/lowering/`, whose registries choose a form by its head.\n")
        draft.replace("**`requests/operations/`** \n",
                      "**`requests/operations/`** groups the three operation requests, whose handlers build a view that writes more than one owner and keep it inside the handler (rm-2fc2). They change together when that rule changes, and the folder keeps them apart from the view requests of `views/`, whose answers leave the handler. It hides nothing beyond their values.\n")
        draft.replace("| `sources.rs` | `SourceHandlers` | nothing | 125 |", "| `sources.rs` | `SourceHandlers` | nothing | 131 |")
        draft.replace("| `TypeNote` | Reports | 4 |", "| `TypeNote` | Reports | 4 |\n| `PreludeSnapshot` | ModuleGraph | 1 (`Expander`, holding the loaded prelude) |")
        draft.replace("Source<T>` is one generic request; its 20 handlers", "Source<T>` is one generic request; its 21 handlers")
        draft.replace("\nTemporary handlers, in the order they appear:", self.text("11-2-add.md") + "\nTemporary handlers, in the order they appear:")
        draft.replace("`migrate6.py` places v09, v10, v11, v12 among the first m-builds",
                      "the order places v09, v10, v11, v12 among the first m-builds")
        draft.replace("rm-bde3 comes after the last build.\n", "rm-bde3 comes after the last build.\n" + self.text("11-4-rules.md"))
        draft.replace("The inherent count starts at 373 (96 non-private), counting the one `#[cfg(test)]` helper.",
                      "The inherent count starts at 373 (95 non-private) on `59561cea0`, counting the one `#[cfg(test)]` helper; `migration_counts.py` recomputes every row from the appendix.")
        draft.replace("Until h02 `Expander<'s, &mut Expansion>` also implements `Host` and its eight facets (32 trait functions).",
                      "Until h01 `Expander<'s, &mut Expansion>` also implements `Host` and its eight facets (32 trait functions); from h01 to h02, `Host`, `HostDispatch` and the facets (27).")
        draft.replace("- **Unchanged in substance from round 5**", self.text("11-7-add.md") + "- **Unchanged in substance from round 5**")
        draft.replace("No build of design-expander-2 to design-expander-5 was filed.", "No build of design-expander-2 to design-expander-6 was filed.")
        draft.replace(self.section("## 12. Cost", "## 13."), self.text("12-cost.md") + "\n")
        draft.replace(self.section("## 13. Decisions", "## Appendix A"), self.text("13-decisions.md") + "\n")
        draft.replace("`check6.py` builds the file graph from every object's uses, bounds, asks and state, from each request's answer type, from each trait a type implements (`Request`, `Handled`, `ScopeChange`, `KernelFormKind`) and from today's imports of every file that stays (`scan_imports.py` drops the imports only `impl Expander` blocks use), then checks the file graph and, at every folder, the graph of its child folders and files. Result: 0 file cycles, 0 sibling cycles at any of the 56 levels.",
                      "`check_design.py` builds the file graph from every object's uses, bounds and asks in section 9.2, from each request's answer type in section 10, from each trait a kind of object implements (`Request`, `Handled`) and from today's imports of every file that stays, then checks the file graph and, at every folder, the graph of its child folders and files.")
        draft.replace("is named by 35 of 303 objects", "is named by 35 of 311 objects")
        draft.replace("counts the objects that name it, of 303.", "counts the objects that name it, of 311 (round 6's counts; the requests did not change).")
        draft.replace("D, it depends on `FailedBodyNames`, `TypeNoteScope`,", "D, it depends on `RejectedDefinitions`, `TypeNoteScope`,")
        draft.replace("D, it depends on `DeclaredNames`, `DuplicateDefinitions`, `FailedBodyNames`;", "D, it depends on `DeclaredNames`, `DuplicateDefinitions`, `RejectedDefinitions`;")
        draft.replace("Round 6's answers to rm-be46 hold, as rm-c91a states. The table is round 6's, unchanged.",
                      "Round 6's answers to rm-be46 hold, as rm-c91a states. The table is round 6's, unchanged; the scripts it names (`check6.py`, `migrate6.py`) were never pushed, and `check_design.py` and `migration_counts.py` replace them.")
        draft.replace("901 call sites in all.", "902 call sites in all, on `59561cea0`.")



class AuditFixes:
    def __init__(self, draft):
        self.draft = draft

    def apply(self):
        draft = self.draft
        draft.replace("| Field reads and writes | 396 inside `Expander`'s functions, 30 outside them in production, 12 in tests (section 7) | `field_reads.py`, `outside_uses.py` |",
                      "| Field reads and writes | 396 inside `Expander`'s functions; 30 outside them in production, 28 found by `outside_uses.py` and 2 multi-line reads it misses (`session.rs:186`, `:220`), found by reading; 12 in tests (section 7) | `field_reads.py`, `outside_uses.py` |")
        draft.replace("`Expansion` implements no trait: 1 inherent method (`new`), 0 trait methods. The request is the receiver",
                      "`Expansion` implements no trait: 1 inherent method (`new`) in round 6, 3 in round 7 (section 6), 0 trait methods. The request is the receiver")
        draft.replace("The kinds table is computed from the object list and sums to 303.", "The kinds table is computed from the object list and summed to 303 in round 6; 311 in round 7.")
        draft.replace_every("a new facet is a new view and one method of `Host`", "a new group is a new view and one `Lent` impl per host")
        draft.replace("// expansion.rs\npub(in crate::expand) struct Expansion<'s> {",
                      "// expansion.rs, during the migration; section 6 gives the end state, with private fields\npub struct Expansion<'s> {")
        draft.replace("- Responsibility: Holds the ten state groups of one expansion run.", "- Responsibility: Holds the nine state groups and the context of one expansion run.")
        draft.replace("**s04 `Expansion`** (group, `expansion.rs`)", "**s04 `Expansion`** (context, `expansion.rs`)")
        draft.replace("| s04 | `Expansion` | group | `expansion.rs` |", "| s04 | `Expansion` | context | `expansion.rs` |")
        draft.replace("| group | 12 |", "| group | 11 |")
        draft.replace("| host | 1 |", "| context | 1 |\n| host | 1 |")
        draft.replace("A **group** is plain data with public fields and no method but a constructor (rule 4).",
                      "A **group** is plain data with public fields and no method but a constructor (rule 4). The **context**, `Expansion`, holds the groups with private fields and has its constructor and two handoffs (section 6).")
        draft.replace("From s05 to z03 it is `Expander<'s, E = Expansion<'s>>`", "From s04 to z03 it is `Expander<'s, E = Expansion<'s>>`")
        draft.replace("""    pub fn expand(mut self, path: ModulePath, entry: SourceId) -> Result<Program, Diagnostics> {
        let entry = Expander::over(&mut self.expansion).load_source_module(path, &[entry]);
        Expander::over(&mut self.expansion).into_program(entry)
    }
}""", """    pub fn expand(mut self, path: ModulePath, entry: SourceId) -> Result<Program, Diagnostics> {
        let entry = Expander::over(&mut self.expansion).load_source_module(path, &[entry]);
        self.into_program(entry)
    }

    fn into_program(self, entry: ModuleId) -> Result<Program, Diagnostics> {
        /* today's body, moving self.expansion.<group>.<owner> out by value, until z01 */
    }
}""")
        draft.replace("Every `impl Expander<'_>` header in the 24 files becomes",
                      "`Expansion` is a `pub` struct, not re-exported, with no public field or method: `Expander` is `pub` and names it as its default parameter, which a `pub(in crate::expand)` type cannot be, while nothing outside the stage can name or reach it. The methods that consume `self` (`into_program`, today in `mod.rs`) stay on `impl<'s> Expander<'s>`, the owned form, until their build. Every `impl Expander<'_>` header in the 24 files becomes")
        draft.replace("- Shape: 0 fields, 0 inherent methods, 0 trait methods (0 non-private counting trait methods). `check_included_path` takes `&TraitPaths` and the arena in place of `&ExpansionTables`.",
                      "- Shape: 2 fields, 3 inherent methods, unchanged. `check_included_path` reads `tables.trait_paths` and `tables.bindings`, so s02, which removes `ExpansionTables`, changes its argument to the trait-path map and `&BindingArena` (2 arguments besides `self`); m06 changes the map to `&TraitPaths`.")
        draft.replace("| m06 | `IncludesClause` | existing | `views/declarations/includes_clause.rs` | 0 | 0 | 0 | 0 | 0 |",
                      "| m06 | `IncludesClause` | existing | `views/declarations/includes_clause.rs` | 2 | 3 | 0 | 3 | 0 |")
        draft.replace("**The saved prelude keeps its bytes.**",
                      "s02 also changes the one function outside `Expander` that takes `&ExpansionTables`, `IncludesClause::check_included_path`, to take the trait-path map and the arena.\n\n**The saved prelude keeps its bytes.**")


def main():
    if len(sys.argv) != 4:
        sys.exit("usage: assemble7.py <draft.md> <prose folder> <report.md>")
    draft = Draft(sys.argv[1])
    Assembly(draft, sys.argv[2]).apply()
    AuditFixes(draft).apply()
    draft.save(sys.argv[3])


if __name__ == "__main__":
    main()
