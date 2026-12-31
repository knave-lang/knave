use std::rc::Rc;

use super::iterated_items::IteratedItems;
use super::side_by_side_borrows::SideBySideBorrows;
use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loans::call_rules::exit_templates::ExitTemplates;
use crate::ownership::loans::call_rules::template_places::TemplatePlaces;
use crate::ownership::loans::type_variables::FilledVariables;
use crate::ownership::result_ties::ResultTies;
use crate::types::{DefinitionTable, PassedCall, Pipelines, TemplateTies, Type, TypedExpr};

pub struct UndividedTies<'p> {
    ties: Rc<ResultTies<'p>>,
    borrows: SideBySideBorrows<'p>,
    items: IteratedItems<'p>,
    variables: Rc<FilledVariables<'p>>,
    definitions: DefinitionTable<'p>,
}

impl<'p> UndividedTies<'p> {
    pub fn new(ties: Rc<ResultTies<'p>>, variables: Rc<FilledVariables<'p>>) -> Self {
        let program = ties.program();
        Self {
            borrows: SideBySideBorrows::new(program),
            definitions: DefinitionTable::of(program),
            items: IteratedItems::new(Pipelines::new(program.declarations.types().rust_types())),
            ties,
            variables,
        }
    }

    fn keep_every_borrow(&self, argument: &Type, result: &Type) -> bool {
        self.borrows.part_keeps_every_borrow(result, argument)
            && (self.items.exist_in(result) || self.items.borrow_from_the_source(argument))
    }
}

impl CallTies for UndividedTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        let ties =
            (self.ties.of(call)).or_else(|| self.ties.of_a_closure_of_one_lifetime(call.callee))?;
        let ties = ties | self.variables.ties_of(call);
        let Type::Function(_, _, result) = &call.callee.ty else {
            return Some(ties);
        };
        Some(ties.keeping(|position, _| {
            (call.arguments.get(position))
                .is_some_and(|argument| self.keep_every_borrow(&argument.value.ty, result))
        }))
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.ties.kept_by_the_result_of(callee)
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.ties.leave_out(callee, position)
    }

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize {
        self.ties.references_declared(callee, position)
    }

    fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool {
        self.ties.lends_a_written_mut_at_the_call(callee, position)
    }

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize> {
        self.ties.emitted_order(call)
    }

    fn gives_a_lent_place(&self, value: &TypedExpr) -> bool {
        TemplatePlaces::new(&self.definitions).are_lent_by(value)
    }

    fn may_return_from(&self, call: PassedCall<'_>) -> bool {
        !ExitTemplates::new(TemplatePlaces::new(&self.definitions)).are_run_by(call)
    }
}
