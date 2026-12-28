use super::borrow_path::BorrowPath;
use super::computed_values::ComputedValues;
use super::returning_function::FunctionForm;
use crate::core::PrimitiveType;
use crate::types::{DefinitionTable, Pipelines, Type, TypedExpr, TypedProgram};

pub struct ReturnedValues<'p> {
    program: &'p TypedProgram,
    computed: ComputedValues<'p>,
    path: BorrowPath<'p>,
}

impl<'p> ReturnedValues<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            computed: ComputedValues::new(program, definitions),
            path: BorrowPath::new(program),
        }
    }

    pub fn is_dropped_by(&self, form: FunctionForm, lent: &'p TypedExpr) -> bool {
        self.is_dropped(lent)
            || form == FunctionForm::OneTypeDefinition && self.is_typed_as_created(lent)
    }

    pub fn is_dropped(&self, lent: &'p TypedExpr) -> bool {
        !self.path.may_hold_a_borrow(&lent.ty) && self.computed.include(lent)
    }

    fn is_typed_as_created(&self, lent: &TypedExpr) -> bool {
        !self.path.may_hold_a_borrow(&lent.ty) && self.computed.include_by_type(lent)
    }

    pub fn may_return_a_borrow(&self, value: &TypedExpr) -> bool {
        self.holds_a_borrow(value) || matches!(value.ty, Type::Primitive(PrimitiveType::String))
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
