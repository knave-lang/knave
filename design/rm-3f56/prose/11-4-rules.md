
`check_design.py` checks the order object by object and call by call. An object may name another that a later build moves only under one of these rules, each a fact of section 11.2; it prints how many uses each rule covers (124 in all):

1. A group's field holds today's type until its owner moves (11 uses).
2. Moved code calls today's `ExpandProblems` until u01 to u03 split it (56).
3. A handlers or registry object gains each impl with its request or form; `KernelForms` names `UnmovedKernelForm` until a form moves (39).
4. A u-build carves the object out of a type that holds its code today (14).
5. The type exists today (2).
6. A concrete object calls the unmoved method through `Expander::over` (2).

Any other use of an object built later is a missing prerequisite: 0.
