mod clash_search;
mod held_closures;
mod moved_loans;
mod operand_clashes;
mod place_names;
mod problems;
mod run_forms;
mod spent_functions;
mod sure_operands;
mod sure_uses;
mod tail_call_clashes;

use rustc_hash::FxHashSet;

use self::clash_search::ClashSearch;
use self::moved_loans::MovedLoans;
use self::operand_clashes::OperandClashes;
use self::spent_functions::SpentFunctions;
use self::tail_call_clashes::TailCallClashes;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{ProgramDefinitions, TypedDefinition, TypedProgram};

pub struct ClosureClashes;

impl ClosureClashes {
    pub fn in_program(program: &TypedProgram) -> Diagnostics {
        let makers: FxHashSet<BindingId> = (program.closure_types.iter())
            .map(|closure| closure.definition)
            .collect();
        if makers.is_empty() {
            return Diagnostics::default();
        }
        let unreached = &program.ownership.reach.unreached;
        let search = ClashSearch::new(program);
        ProgramDefinitions::new(program)
            .judged_of_user()
            .filter(|definition| makers.contains(&definition.binding))
            .filter(|definition| !unreached.include(definition.binding))
            .flat_map(|definition| Self::in_definition(&search, definition))
            .collect()
    }

    fn in_definition<'p>(
        search: &ClashSearch<'p>,
        definition: &'p TypedDefinition,
    ) -> Vec<Diagnostic> {
        let Some((_, function)) = definition.with_lambda() else {
            return Vec::new();
        };
        if (function.body.expressions()).any(|value| search.operands().may_end_a_path_in(value)) {
            return Vec::new();
        }
        let forms = search.forms().in_block(&function.body);
        let operands = OperandClashes::new(search);
        let moved = MovedLoans::new(search, &forms);
        let mut found: Vec<Diagnostic> = (forms.values.iter())
            .flat_map(|value| operands.at(value))
            .collect();
        found.extend(forms.blocks.iter().flat_map(|block| moved.in_block(block)));
        found.extend(
            TailCallClashes::new(search, definition.binding, function).in_body(&function.body),
        );
        found.extend(SpentFunctions::new(search, function).among(&forms));
        found
    }
}
