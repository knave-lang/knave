use crate::ownership::BorrowHoldingTypes;
use crate::source::Span;
use crate::types::{ClosureHolders, CopyRules, ProgramDefinitions, Type, TypedExpr, TypedProgram};

#[derive(PartialEq)]
pub(super) struct ValueTypes(Vec<Type>);

impl ValueTypes {
    pub(super) fn at(value: Span, program: &TypedProgram) -> Self {
        let mut types = Vec::new();
        let definitions = ProgramDefinitions::new(program).iter();
        for definition in definitions.filter(|definition| definition.span.contains(value)) {
            Self::collect(&definition.value, value, &mut types);
        }
        Self(types)
    }

    pub(super) fn of_scopes(values: Vec<Type>) -> Self {
        Self(values)
    }

    fn collect(expr: &TypedExpr, value: Span, types: &mut Vec<Type>) {
        if expr.span == value {
            types.push(expr.ty.clone());
        }
        for child in expr.children() {
            Self::collect(child, value, types);
        }
    }

    pub(super) fn are_copied(&self, program: &TypedProgram) -> bool {
        let copy = CopyRules::new(&program.declarations, &program.generics);
        !self.0.is_empty() && self.0.iter().all(|ty| copy.is_copy(ty))
    }

    pub(super) fn may_hold_a_borrow(&self, program: &TypedProgram) -> bool {
        let holding = BorrowHoldingTypes::new(program, ClosureHolders::KnownToHold);
        self.0.is_empty() || (self.0.iter()).any(|ty| !ty.is_concrete() || holding.include(ty))
    }

    pub(super) fn hold_a_function(&self) -> bool {
        self.0.iter().any(Self::holds_a_function)
    }

    fn holds_a_function(ty: &Type) -> bool {
        matches!(ty, Type::Function(..)) || ty.parts().into_iter().any(Self::holds_a_function)
    }

    pub(super) fn are_learned_after(&self, program: &TypedProgram) -> bool {
        self.0.iter().any(|ty| Self::is_learned_after(ty, program))
    }

    fn is_learned_after(ty: &Type, program: &TypedProgram) -> bool {
        if let Type::Generic(generic) = ty {
            let pins = &program.ownership.single_instantiations;
            return pins.type_of(*generic).is_some()
                || program.generic_origins.is_literal(*generic);
        }
        (ty.parts().into_iter()).any(|part| Self::is_learned_after(part, program))
    }

    pub(super) fn are_known(&self) -> bool {
        !self.0.is_empty() && self.0.iter().all(Type::is_concrete)
    }
}
