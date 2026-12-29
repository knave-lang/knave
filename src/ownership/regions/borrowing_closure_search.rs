use super::borrowing_closure::BorrowingClosure;
use super::covered_definition::CoveredDefinition;
use crate::ownership::subtree::ChildVisit;
use crate::types::{
    BorrowingTypes, RecordedClosures, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram,
};

pub(super) struct BorrowingClosureSearch<'p> {
    program: &'p TypedProgram,
}

impl<'p> BorrowingClosureSearch<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn covering<'e>(&self, definition: &'e TypedDefinition) -> CoveredDefinition<'e> {
        let mut closures = Vec::new();
        for child in definition.value.children() {
            self.collect(child, &mut closures);
        }
        CoveredDefinition {
            definition,
            closures,
        }
    }

    fn collect<'e>(&self, expr: &'e TypedExpr, closures: &mut Vec<BorrowingClosure<'e>>) {
        ChildVisit::of(expr).each(&mut |child| self.collect(child, closures));
        if let TypedExprKind::Fn(lambda) = &expr.kind
            && !lambda.params.is_empty()
            && self.may_return_borrow(&expr.ty)
        {
            closures.push(BorrowingClosure {
                lambda,
                ty: &expr.ty,
            });
        }
    }

    fn may_return_borrow(&self, closure: &Type) -> bool {
        matches!(closure, Type::Function(_, _, result)
            if BorrowingTypes::of(self.program).keeps_borrow(result))
            || RecordedClosures::new(self.program).includes(closure)
    }
}
