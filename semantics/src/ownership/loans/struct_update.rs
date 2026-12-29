use std::rc::Rc;

use super::loan_rules::LoanRules;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::loan_slots::{SlotLinks, TracedPart};
use crate::ownership::update_bases::UpdateBases;
use crate::types::{CopyRules, Type, TypedExpr, TypedExprKind, TypedStructExpr};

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
        let unlisted = self.unlisted_borrows(rules);
        let mut kept = unlisted.iter().map(|(_, field)| field);
        if self.replaces_a_borrow(rules) {
            kept.any(|field| (rules.kept_reads()).part_keeps_every_borrow(field, &self.update.ty))
        } else {
            kept.next().is_some()
        }
    }

    pub fn links_of_the_kept_fields(&self, rules: &LoanRules<'_>) -> SlotLinks {
        (self.unlisted_borrows(rules).iter())
            .map(|(name, _)| TracedPart::NamedField(self.structure, name))
            .map(|field| rules.values().moves_of(field))
            .map(|moves| moves.read().then(moves.built()))
            .fold(SlotLinks::default(), SlotLinks::merged)
    }

    fn unlisted_borrows(&self, rules: &LoanRules<'_>) -> Vec<(Rc<str>, Type)> {
        let program = rules.kept_reads().program();
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let bases = UpdateBases::new(program.declarations.types().structs(), &copy);
        let mut unlisted = bases.unlisted_fields(&self.update.ty, self.fields);
        unlisted.retain(|(_, field)| rules.borrow_holding_types().include(field));
        unlisted
    }

    fn replaces_a_borrow(&self, rules: &LoanRules<'_>) -> bool {
        (self.fields.iter()).any(|(_, value)| rules.borrow_holding_types().include(&value.ty))
    }
}
