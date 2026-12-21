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


def main():
    if len(sys.argv) != 4:
        sys.exit("usage: assemble7.py <draft.md> <prose folder> <report.md>")
    draft = Draft(sys.argv[1])
    Assembly(draft, sys.argv[2]).apply()
    draft.save(sys.argv[3])


if __name__ == "__main__":
    main()
