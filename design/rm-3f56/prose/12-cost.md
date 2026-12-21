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
