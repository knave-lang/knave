use std::cell::RefCell;

use rustc_hash::FxHashSet;

use super::generic_parts::GenericParts;
use super::place_path::PlacePath;
use super::received_values::{ReceivedValue, ReceivedValues};
use super::region_rules::RegionRules;
use super::store_target::StoreTarget;
use crate::core::{BindingId, FieldLabel};
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(super) struct RestoredPlace<'c, 'r, 'e> {
    rules: &'r dyn RegionRules,
    received: &'c ReceivedValues<'r, 'e>,
    root: BindingId,
    path: PlacePath,
    assumed: RefCell<FxHashSet<(BindingId, PlacePath)>>,
}

impl<'c, 'r, 'e> RestoredPlace<'c, 'r, 'e> {
    pub(super) fn of(
        target: &StoreTarget<'e>,
        rules: &'r dyn RegionRules,
        received: &'c ReceivedValues<'r, 'e>,
    ) -> Option<Self> {
        let replaced_part = target.replaced_part()?;
        let (root, outer) = Self::place_of(target.expr(), received)?;
        Some(Self {
            rules,
            received,
            root,
            path: outer.join(replaced_part),
            assumed: RefCell::default(),
        })
    }

    fn place_of(place: &TypedExpr, received: &ReceivedValues) -> Option<(BindingId, PlacePath)> {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => Self::place_of_local(*local, received),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let (root, outer) = Self::place_of(owner, received)?;
                Some((root, outer.join(&PlacePath::of_field(&label.name))))
            }
            TypedExprKind::Borrow(_, inner) | TypedExprKind::Deref(inner) => {
                Self::place_of(inner, received)
            }
            _ => None,
        }
    }

    fn place_of_local(
        local: BindingId,
        received: &ReceivedValues,
    ) -> Option<(BindingId, PlacePath)> {
        match received.of(local) {
            None => Some((local, PlacePath::default())),
            Some([ReceivedValue { value, part }]) => {
                let (root, outer) = Self::place_of(value, received)?;
                Some((root, outer.join(part)))
            }
            Some(_) => None,
        }
    }

    pub(super) fn is_restored_by(&self, value: &TypedExpr) -> bool {
        self.holds(value, &self.path)
    }

    fn holds(&self, value: &TypedExpr, path: &PlacePath) -> bool {
        !self.rules.carries_borrow(&value.ty)
            || match &value.kind {
                TypedExprKind::Borrow(_, inner)
                | TypedExprKind::Deref(inner)
                | TypedExprKind::Infer(inner) => self.holds(inner, path),
                TypedExprKind::Control(control) => {
                    (control.tails().into_iter()).all(|tail| self.holds(tail, path))
                }
                _ => self.held_without_a_branch(value, path),
            }
    }

    fn held_without_a_branch(&self, value: &TypedExpr, path: &PlacePath) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.held_by_local(*local, path),
            TypedExprKind::Leaf(_) | TypedExprKind::Recur(_) => true,
            TypedExprKind::Variant(variant, payloads, order) => {
                self.held_by_payloads(*variant, &order.in_field_order(payloads), path)
            }
            TypedExprKind::Struct(structure) => self.held_by_struct(structure, path),
            _ => PassedCall::of(value)
                .is_some_and(|call| self.takes_no_borrow(call) || self.held_by_result(call, path)),
        }
    }

    fn held_by_payloads(
        &self,
        variant: BindingId,
        payloads: &[&TypedExpr],
        path: &PlacePath,
    ) -> bool {
        (payloads.iter().enumerate()).all(|(position, payload)| {
            let part = self.received.payload_of(variant, position);
            self.holds(payload, &path.join(&part))
        })
    }

    fn held_by_local(&self, local: BindingId, path: &PlacePath) -> bool {
        if local == self.root {
            return path.is_whole();
        }
        let is_assumed = !(self.assumed.borrow_mut()).insert((local, path.clone()));
        is_assumed
            || (self.received.of_unchanged(local)).is_some_and(|received| {
                (received.iter()).all(|ReceivedValue { value, part }| {
                    (path.owner_of(part)).is_some_and(|owner| self.holds(value, &owner))
                })
            })
    }

    fn held_by_struct(&self, structure: &TypedStructExpr, path: &PlacePath) -> bool {
        match structure {
            TypedStructExpr::New(_, fields) => self.held_by_fields(fields, path),
            TypedStructExpr::Update(_, base, fields) => {
                self.holds(base, path) && self.held_by_fields(fields, path)
            }
            TypedStructExpr::Field(owner, label) => (path
                .owner_of(&PlacePath::of_field(&label.name)))
            .is_some_and(|owner_path| self.holds(owner, &owner_path)),
        }
    }

    fn held_by_fields(&self, fields: &[(FieldLabel, TypedExpr)], path: &PlacePath) -> bool {
        (fields.iter())
            .all(|(label, field)| self.holds(field, &path.join(&PlacePath::of_field(&label.name))))
    }

    fn takes_no_borrow(&self, call: PassedCall<'_>) -> bool {
        matches!(call.callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(..)))
            && !(call.arguments.iter())
                .any(|argument| self.rules.carries_borrow(&argument.value.ty))
    }

    fn held_by_result(&self, call: PassedCall<'_>, path: &PlacePath) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(callee, _)) = call.callee.kind else {
            return false;
        };
        let Some(Type::Function(_, parameters, result)) =
            (self.rules.definition(callee)).map(|definition| &definition.value.ty)
        else {
            return false;
        };
        let program = self.rules.program();
        !program.type_holds_borrow(result)
            && (GenericParts::new(program.declarations.types()).that_make_up(result)).is_some_and(
                |parts| {
                    (parts.iter()).all(|(generic, part)| {
                        (parameters.iter().zip(call.arguments))
                            .filter(|(parameter, _)| parameter.mentions(*generic))
                            .all(|(parameter, argument)| {
                                *parameter.referent() == Type::Generic(*generic)
                                    && self.holds(&argument.value, &path.join(part))
                            })
                    })
                },
            )
    }
}
