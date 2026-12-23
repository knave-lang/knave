use super::definition_borrows::DefinitionBorrows;
use super::kept_parts::KeptParts;
use super::passage::Passage;
use super::sought_borrow::SoughtBorrow;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedStructExpr};

pub(super) struct PassedValue<'e> {
    pub value: &'e TypedExpr,
    pub sought: SoughtBorrow,
    pub passage: Passage,
}

pub(super) struct ValueParts<'s, 'e> {
    borrows: &'s DefinitionBorrows<'e>,
    sought: SoughtBorrow,
}

impl<'s, 'e> ValueParts<'s, 'e> {
    pub(super) fn new(borrows: &'s DefinitionBorrows<'e>, sought: SoughtBorrow) -> Self {
        Self { borrows, sought }
    }

    pub(super) fn call(&self, value: &'e TypedExpr) -> Option<PassedCall<'e>> {
        PassedCall::of(value).filter(|call| !matches!(call.callee.kind, TypedExprKind::Fn(_)))
    }

    pub(super) fn of(&self, value: &'e TypedExpr) -> Vec<PassedValue<'e>> {
        match &value.kind {
            TypedExprKind::Try { value: tried, .. } => vec![self.owner(tried, &value.ty)],
            TypedExprKind::Assoc(collection, keys, item) => {
                let mut parts = self.passed([collection.as_ref(), item], Passage::Certain);
                parts.extend(self.passed(keys, Passage::Possible));
                parts
            }
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => {
                self.updated(base, fields.iter().map(|(_, field)| field).collect())
            }
            _ => {
                let parts =
                    (self.borrows.values.chosen_values(value)).unwrap_or_else(|| value.children());
                self.passed(parts, Passage::Certain)
            }
        }
    }

    pub(super) fn owner(&self, owner: &'e TypedExpr, part: &Type) -> PassedValue<'e> {
        let sought = KeptParts::new(self.borrows.layers).sought_in(&owner.ty, part, self.sought);
        PassedValue {
            value: owner,
            sought: sought.beneath(owner.ty.reference_depth()),
            passage: Passage::Certain,
        }
    }

    fn updated(&self, base: &'e TypedExpr, fields: Vec<&'e TypedExpr>) -> Vec<PassedValue<'e>> {
        let mut parts = self.passed([base], Passage::Possible);
        parts.extend(self.passed(fields, Passage::Certain));
        parts
    }

    fn passed(
        &self,
        values: impl IntoIterator<Item = &'e TypedExpr>,
        passage: Passage,
    ) -> Vec<PassedValue<'e>> {
        (values.into_iter())
            .filter(|value| {
                self.borrows
                    .layers
                    .hold_a_borrow(&value.ty, self.sought.depth)
            })
            .map(|value| PassedValue {
                value,
                sought: self.sought,
                passage,
            })
            .collect()
    }
}
