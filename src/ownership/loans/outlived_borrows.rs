use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use crate::core::ArgumentArrangement;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
use crate::types::{Type, TypedExpr};

pub struct OutlivedBorrows<'r> {
    rules: &'r LoanRules<'r>,
}

impl<'r> OutlivedBorrows<'r> {
    pub fn new(rules: &'r LoanRules<'r>) -> Self {
        Self { rules }
    }

    pub fn links_given_by(&self, callee: &TypedExpr) -> SlotLinks {
        match &callee.ty {
            Type::Function(_, _, result)
                if self.nests_a_borrow(result) && !self.only_arranges_arguments(callee) =>
            {
                self.links_in(result)
            }
            _ => SlotMove::STAY.into(),
        }
    }

    pub fn kept_as(&self, ty: &Type, held: Holdings) -> Holdings {
        if held.is_empty() {
            return held;
        }
        held.moved(&self.links_in(ty))
    }

    pub fn links_in(&self, ty: &Type) -> SlotLinks {
        if self.nests_a_borrow(ty) {
            (self.rules.fields().parts().slots()).outlived_by_references(ty)
        } else {
            SlotMove::STAY.into()
        }
    }

    fn nests_a_borrow(&self, ty: &Type) -> bool {
        match ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => {
                self.rules.borrow_holding_types().include(referent)
            }
            Type::Named(_, arguments) => {
                (arguments.iter()).any(|argument| self.nests_a_borrow(argument))
            }
            _ => false,
        }
    }

    fn only_arranges_arguments(&self, callee: &TypedExpr) -> bool {
        let templates = &self.rules.fields().parts().program().template_borrows;
        templates.read_template(callee, false, |template, _| {
            ArgumentArrangement::of(template).is_the_whole_template()
        })
    }
}
