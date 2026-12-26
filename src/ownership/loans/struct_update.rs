use super::loan_rules::LoanRules;
use crate::core::{BindingId, FieldLabel};
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct StructUpdate<'w> {
    update: &'w TypedExpr,
    structure: BindingId,
    base: &'w TypedExpr,
    fields: &'w [(FieldLabel, TypedExpr)],
}

impl<'w> StructUpdate<'w> {
    pub fn of(update: &'w TypedExpr) -> Option<Self> {
        match &update.kind {
            TypedExprKind::Struct(TypedStructExpr::Update(structure, base, fields)) => Some(Self {
                update,
                structure: *structure,
                base,
                fields,
            }),
            _ => None,
        }
    }

    pub fn base(&self) -> &'w TypedExpr {
        self.base
    }

    pub fn structure(&self) -> BindingId {
        self.structure
    }

    pub fn fields(&self) -> &'w [(FieldLabel, TypedExpr)] {
        self.fields
    }

    pub fn keeps_borrows_of_its_base(&self, rules: &LoanRules<'_>) -> bool {
        let unlisted = (rules.update_bases()).unlisted_fields(&self.update.ty, self.fields);
        let mut kept = (unlisted.iter())
            .map(|(_, field)| field)
            .filter(|field| rules.borrow_holding_types().include(field));
        if self.replaces_a_borrow(rules) {
            kept.any(|field| (rules.kept_reads()).part_keeps_every_borrow(field, &self.update.ty))
        } else {
            kept.next().is_some()
        }
    }

    fn replaces_a_borrow(&self, rules: &LoanRules<'_>) -> bool {
        (self.fields.iter()).any(|(_, value)| rules.borrow_holding_types().include(&value.ty))
    }
}
