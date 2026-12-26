use crate::types::{BorrowingTypes, Pipelines, ReturnedValues, Type, TypedLambda, TypedProgram};

pub(in crate::ownership) struct BorrowCarriers<'p> {
    program: &'p TypedProgram,
    reach: CarrierReach,
}

enum CarrierReach {
    Closures,
    Holders,
}

impl<'p> BorrowCarriers<'p> {
    pub(super) fn closures(program: &'p TypedProgram) -> Self {
        Self {
            program,
            reach: CarrierReach::Closures,
        }
    }

    pub(in crate::ownership) fn closures_and_their_holders(program: &'p TypedProgram) -> Self {
        Self {
            program,
            reach: CarrierReach::Holders,
        }
    }

    pub(super) fn returned_values(&self) -> ReturnedValues<'p> {
        ReturnedValues::new(self.program)
    }

    pub(super) fn are_returned_by(&self, lambda: &TypedLambda) -> bool {
        (lambda.body.tail()).is_some_and(|tail| self.include(&tail.ty))
    }

    pub(super) fn may_hold_borrow(&self, ty: &Type) -> bool {
        self.include(ty) || BorrowingTypes::of(self.program).keeps_borrow(ty)
    }

    fn include(&self, ty: &Type) -> bool {
        match self.reach {
            CarrierReach::Closures => matches!(ty, Type::Function(..)),
            CarrierReach::Holders => Pipelines::new(self.program.declarations.types().rust_types())
                .may_hold_a_closure(ty),
        }
    }
}
