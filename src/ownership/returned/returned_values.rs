use super::borrow_path::BorrowPath;
use super::computed_values::ComputedValues;
use super::emitted_value::EmittedValue;
use super::generic_flows::GenericFlows;
use super::returning_function::FunctionForm;
use crate::types::{DefinitionTable, Pipelines, TypedExpr, TypedProgram};

pub struct ReturnedValues<'p> {
    program: &'p TypedProgram,
    computed: ComputedValues<'p>,
    path: BorrowPath<'p>,
    flows: GenericFlows<'p>,
}

impl<'p> ReturnedValues<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            computed: ComputedValues::new(program, definitions),
            path: BorrowPath::new(program),
            flows: GenericFlows::new(program, definitions),
        }
    }

    pub fn is_dropped_by(&self, form: FunctionForm, lent: &'p TypedExpr) -> bool {
        !self.path.may_hold_a_borrow(&lent.ty)
            && (self.computed.include(&EmittedValue::of(lent, self.flows))
                || form == FunctionForm::OneTypeDefinition && self.computed.include_by_type(lent))
    }

    pub fn is_dropped(&self, choice: &EmittedValue<'p>) -> bool {
        !self.path.may_hold_a_borrow(&choice.value().ty) && self.computed.include(choice)
    }

    pub fn text(&self, value: &'p TypedExpr) -> Option<EmittedValue<'p>> {
        EmittedValue::of_text(value, self.flows)
    }

    pub fn holds_a_borrow(&self, value: &TypedExpr) -> bool {
        self.program.type_holds_borrow(&value.ty)
    }

    pub fn holds_an_iterator(&self, value: &TypedExpr) -> bool {
        Pipelines::new(self.program.declarations.types().rust_types()).holds_an_iterator(&value.ty)
    }

    pub fn holds_one_borrow_path(&self, value: &TypedExpr) -> bool {
        self.path.is_the_only_one_of(&value.ty)
    }
}
