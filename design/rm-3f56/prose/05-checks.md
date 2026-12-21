## 5. The checks

Every row reruns from `design/rm-3f56/` on `prototype-rm-3f56` (header).

| Check | Result | Script |
| --- | --- | --- |
| Functions of `Expander` placed | 405 of 405 (373 inherent, 32 trait) on `59561cea0`, 0 missing, 0 duplicate | `inventory.py`, `design_data.py` |
| Call sites counted | 902 | appendix |
| Field reads and writes | 396 inside `Expander`'s functions, 30 outside them in production, 13 in tests (section 7) | `field_reads.py`, `outside_uses.py` |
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
