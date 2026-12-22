use super::type_memo::TypeMemo;
use crate::ownership::built_temporary::BuiltTemporary;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    Borrow, BorrowingTypes, CopyRules, Pipelines, Type, TypedArgument, TypedExpr, TypedExprKind,
    TypedProgram, TypedStructExpr,
};

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    copy: CopyRules<'p>,
    pipelines: Pipelines<'p>,
    moved: TypeMemo,
    borrowing: TypeMemo,
}

impl<'p> LoanRules<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: ResultTies::new(program),
            copy: CopyRules::new(&program.declarations, &program.generics),
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            moved: TypeMemo::default(),
            borrowing: TypeMemo::default(),
        }
    }

    pub fn result_ties(&self) -> &ResultTies<'p> {
        &self.ties
    }

    pub fn temporary_lent_by<'e>(&self, argument: &'e TypedArgument) -> Option<&'e TypedExpr> {
        let built = match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.built_temporary(&argument.value),
            Borrow::None => self.temporary_behind(&argument.value),
            _ => None,
        };
        built.filter(|built| !self.holds_a_borrow(built.ty.referent()))
    }

    fn temporary_behind<'e>(&self, reference: &'e TypedExpr) -> Option<&'e TypedExpr> {
        match &reference.kind {
            _ if !reference.ty.is_reference() => None,
            TypedExprKind::Borrow(_, lent) => self.built_temporary(lent),
            TypedExprKind::Control(control) => (BuiltTemporary::branch_values(control).into_iter())
                .find_map(|branch| self.temporary_behind(branch)),
            TypedExprKind::Struct(TypedStructExpr::Field(..))
                if !self.reads_through_a_stored_reference(reference) =>
            {
                self.built_temporary(reference)
            }
            _ => None,
        }
    }

    fn built_temporary<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        (BuiltTemporary::new(self.program).is_built_by(value)).then_some(value)
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn reads_through_a_stored_reference(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.stores_reference(&owner.ty, &label.name)
                    || self.reads_through_a_stored_reference(owner)
            }
            _ => read.ty.is_reference(),
        }
    }

    fn stores_reference(&self, owner: &Type, field: &str) -> bool {
        self.program
            .declarations
            .types()
            .structs()
            .behind(owner)
            .is_some_and(|found| found.definition.holds_reference_in(field, found.arguments))
    }

    pub fn holds_a_borrow(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .borrowing
                .answer(ty, |ty| BorrowingTypes::of(self.program).keeps_borrow(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }
}
