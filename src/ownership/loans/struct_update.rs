use std::slice;

use super::access::Move;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::move_rules::MoveRules;
use super::moved_part::MovedPart;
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

    pub fn written(&self) -> impl Iterator<Item = &'w TypedExpr> + use<'w> {
        self.fields.iter().map(|(_, value)| value)
    }

    pub fn moved_fields(&self, rules: &MoveRules<'_>) -> Vec<MovedPart> {
        let Some(base) = LoanPlace::of(self.base).filter(|_| !self.base.ty.is_reference()) else {
            return Vec::new();
        };
        (rules.update_bases())
            .unlisted_fields(&self.update.ty, self.fields)
            .into_iter()
            .filter(|(name, _)| !rules.is_undivided(self.base, slice::from_ref(name)))
            .filter_map(|(name, field)| {
                Some(MovedPart {
                    place: base.at(base.path().joined(&[name])),
                    access: &Move,
                    moving: rules.moving(&field)?,
                    span: self.base.span,
                })
            })
            .collect()
    }

    pub fn keeps_borrows_of_its_base(&self, rules: &LoanRules<'_>) -> bool {
        let unlisted =
            (rules.move_rules().update_bases()).unlisted_fields(&self.update.ty, self.fields);
        let mut kept = (unlisted.iter())
            .map(|(_, field)| field)
            .filter(|field| rules.borrow_holding_types().include(field));
        if self.replaces_a_borrow(rules) {
            kept.any(|field| (rules.kept_borrows()).part_keeps_every_borrow(field, &self.update.ty))
        } else {
            kept.next().is_some()
        }
    }

    fn replaces_a_borrow(&self, rules: &LoanRules<'_>) -> bool {
        self.written()
            .any(|value| rules.borrow_holding_types().include(&value.ty))
    }
}
