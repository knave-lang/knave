use super::declared_parts::DeclaredParts;
use super::loan_rules::LoanRules;
use super::part_moves::PartMoves;
use crate::core::FieldLabel;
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

    fn written(&self) -> impl Iterator<Item = &'w TypedExpr> + use<'w> {
        self.fields.iter().map(|(_, value)| value)
    }

    pub fn kept_from_its_base(&self, rules: &LoanRules<'_>) -> PartMoves {
        let declared = DeclaredParts::from(rules);
        let replaces_a_borrow = self.replaces_a_borrow(rules);
        (rules
            .update_bases()
            .unlisted_fields(&self.update.ty, self.fields)
            .iter())
        .filter(|(_, field)| rules.borrow_holding_types().include(field))
        .filter(|(_, field)| {
            !replaces_a_borrow
                || (rules.kept_borrows()).part_keeps_every_borrow(field, &self.update.ty)
        })
        .map(|(name, _)| declared.kept_field(&self.update.ty, name))
        .collect()
    }

    fn replaces_a_borrow(&self, rules: &LoanRules<'_>) -> bool {
        self.written()
            .any(|value| rules.borrow_holding_types().include(&value.ty))
    }
}
