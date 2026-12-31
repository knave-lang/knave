use super::borrow_edits::BorrowEdits;
use super::function_modes::FunctionModes;
use super::lender::Lender;
use super::lent_parameter_search::LentParameterSearch;
use super::lent_parameters::LentParameters;
use crate::core::BindingId;
use crate::diagnostic::ProposedEdit;
use crate::types::{DefinitionTable, TypedProgram};

pub struct LendingEdits<'p> {
    parameters: LentParameters<'p>,
    edits: BorrowEdits<'p>,
}

impl<'p> LendingEdits<'p> {
    pub fn new(
        program: &'p TypedProgram,
        modes: FunctionModes<'p>,
        definitions: &'p DefinitionTable<'p>,
    ) -> Self {
        Self {
            parameters: LentParameters::new(program, modes),
            edits: BorrowEdits::new(program, definitions),
        }
    }

    pub fn to_lend(&self, parameter: BindingId) -> Vec<ProposedEdit> {
        self.of_each(self.lenders_of(parameter))
    }

    pub fn to_lend_through(&self, passing: BindingId) -> Vec<ProposedEdit> {
        let lenders = self.lenders_of(passing);
        if (lenders.iter()).any(|lender| lender.parameter() == passing) {
            return Vec::new();
        }
        self.of_each(lenders)
    }

    pub fn functions_given(&self, parameter: BindingId) -> Vec<BindingId> {
        let lenders = self.lenders_of(parameter);
        (std::iter::once(parameter).chain(lenders.iter().map(|lender| lender.parameter())))
            .filter_map(|given| Some(self.parameters.place(given)?.function))
            .collect()
    }

    fn lenders_of(&self, parameter: BindingId) -> Vec<Lender> {
        LentParameterSearch::new(&self.parameters).lenders_of(parameter)
    }

    fn of_each(&self, lenders: Vec<Lender>) -> Vec<ProposedEdit> {
        (lenders.iter())
            .filter_map(|lender| Some((lender, self.parameters.place(lender.parameter())?)))
            .flat_map(|(lender, place)| self.edits.of(lender, place))
            .collect()
    }
}
