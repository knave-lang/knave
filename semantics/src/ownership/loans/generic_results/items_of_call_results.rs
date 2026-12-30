use crate::ownership::loan_slots::{AddedReference, FieldReads};
use crate::ownership::loans::loan_place::LoanPlace;
use crate::types::{ClauseChoice, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct ItemsOfCallResults<'p> {
    clauses: ClauseChoice<'p>,
    fields: FieldReads<'p>,
}

impl<'p> ItemsOfCallResults<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            clauses: ClauseChoice::new(program),
            fields: FieldReads::new(program),
        }
    }

    pub fn include(&self, lent: &TypedExpr) -> bool {
        match &lent.kind {
            TypedExprKind::Call(callee, _) => self.clauses.indexes_in_place(callee),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                LoanPlace::of(lent).is_none()
                    && owner.ty.is_reference()
                    && self.fields.added_reference(lent) != AddedReference::ToTheField
            }
            _ => false,
        }
    }
}
