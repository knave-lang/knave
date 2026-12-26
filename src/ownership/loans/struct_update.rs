use super::loan_rules::LoanRules;
use crate::core::FieldLabel;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct StructUpdate<'w> {
    update: &'w TypedExpr,
    base: &'w TypedExpr,
    fields: &'w [(FieldLabel, TypedExpr)],
}

impl<'w> StructUpdate<'w> {
    pub fn of(update: &'w TypedExpr) -> Option<Self> {
        match &update.kind {
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => Some(Self {
                update,
                base,
                fields,
            }),
            _ => None,
        }
    }

    pub fn base(&self) -> &'w TypedExpr {
        self.base
    }

    pub fn written(&self) -> impl Iterator<Item = &'w TypedExpr> + use<'w> {
        self.fields.iter().map(|(_, value)| value)
    }

    pub fn keeps_borrows_of_its_base(
        &self,
        rules: &LoanRules<'_>,
        kept_borrows: &dyn KeptBorrows,
    ) -> bool {
        let unlisted = (rules.update_bases()).unlisted_fields(&self.update.ty, self.fields);
        let mut kept = (unlisted.iter())
            .map(|(_, field)| field)
            .filter(|field| rules.borrow_holding_types().include(field));
        if self.replaces_a_borrow(rules) {
            kept.any(|field| kept_borrows.part_keeps_every_borrow(field, &self.update.ty))
        } else {
            kept.next().is_some()
        }
    }

    fn replaces_a_borrow(&self, rules: &LoanRules<'_>) -> bool {
        self.written()
            .any(|value| rules.borrow_holding_types().include(&value.ty))
    }
}
