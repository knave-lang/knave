use super::coerced_arguments::CoercedArguments;
use super::exit_templates::ExitTemplates;
use super::iterated_items::IteratedItems;
use super::side_by_side_borrows::SideBySideBorrows;
use super::template_places::TemplatePlaces;
use crate::ownership::call_ties::{CallTies, CoercedValue};
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    DefinitionTable, PassedCall, Pipelines, TemplateTies, Type, TypedExpr, TypedProgram,
};

pub struct UndividedTies<'p> {
    ties: ResultTies<'p>,
    borrows: SideBySideBorrows<'p>,
    items: IteratedItems<'p>,
    definitions: DefinitionTable<'p>,
}

impl<'p> UndividedTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            ties: ResultTies::new(program),
            borrows: SideBySideBorrows::new(program),
            definitions: DefinitionTable::of(program),
            items: IteratedItems::new(Pipelines::new(program.declarations.types().rust_types())),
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

    fn coerced_by<'e>(&self, call: PassedCall<'e>) -> Vec<CoercedValue<'e>> {
        CoercedArguments::new(&self.definitions).taken_by(call)
    }

    fn may_return_from(&self, call: PassedCall<'_>) -> bool {
        !ExitTemplates::new(TemplatePlaces::new(&self.definitions)).are_run_by(call)
    }
}
