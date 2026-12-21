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
