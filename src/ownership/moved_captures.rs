use super::bound_closure_kinds::BoundClosureKinds;
use super::captured_reads::{CapturedRead, CapturedReads};
use crate::core::{FieldLabel, FieldSpelling};
use crate::types::{
    CopyRules, StructTable, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

#[derive(Clone, Copy)]
pub(super) struct MovedCaptures<'a> {
    copy: &'a CopyRules<'a>,
    structs: &'a StructTable,
}

impl<'a> MovedCaptures<'a> {
    pub(super) fn new(copy: &'a CopyRules<'a>, structs: &'a StructTable) -> Self {
        Self { copy, structs }
    }

    pub(super) fn when_made<'l>(
        &self,
        closure: &'l TypedLambda,
        bound: &BoundClosureKinds,
    ) -> Vec<CapturedRead<'l>> {
        if closure.facts.is_move {
            self.when_moved_into(closure, bound)
        } else {
            Vec::new()
        }
    }

    pub(super) fn when_moved_into<'l>(
        &self,
        closure: &'l TypedLambda,
        bound: &BoundClosureKinds,
    ) -> Vec<CapturedRead<'l>> {
        CapturedReads::of(closure)
            .into_iter()
            .filter_map(|captured| self.captured_part(captured))
            .filter(|(captured, part)| self.moves(captured, part, bound))
            .map(|(captured, _)| captured)
            .collect()
    }

    pub(super) fn is_owned(&self, value: &TypedExpr, bound: &BoundClosureKinds) -> bool {
        match &value.kind {
            TypedExprKind::Fn(closure) => !self.when_made(closure, bound).is_empty(),
            TypedExprKind::Leaf(TypedLeaf::Local(other)) => bound.is_owned(*other),
            TypedExprKind::Call(..) => matches!(value.ty, Type::Function(..)),
            _ => false,
        }
    }

    fn moves(&self, captured: &CapturedRead, part: &Type, bound: &BoundClosureKinds) -> bool {
        match part {
            Type::Function(..) => {
                captured.place.path.is_empty() && bound.is_owned(captured.place.root)
            }
            _ => !Self::is_refused_in_a_returned_closure(part) && !self.copy.is_copy(part),
        }
    }

    fn is_refused_in_a_returned_closure(part: &Type) -> bool {
        matches!(part, Type::Mut(..))
    }

    fn captured_part<'l>(
        &self,
        mut captured: CapturedRead<'l>,
    ) -> Option<(CapturedRead<'l>, Type)> {
        let mut part = captured.place.root_type.clone();
        let mut depth = 0;
        for label in &captured.place.path {
            if part.is_reference() {
                break;
            }
            part = self.field_type(&part, label)?;
            depth += 1;
        }
        captured.place.path.truncate(depth);
        Some((captured, part))
    }

    fn field_type(&self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        let Type::Named(binding, arguments) = owner else {
            return None;
        };
        if let FieldSpelling::Pair(position) = label.spelling {
            return position.part_of(arguments).cloned();
        }
        let owner = self.structs.get(*binding)?;
        let field_type = owner.instantiated_field(&label.name, arguments)?;
        let is_held_as_view =
            !field_type.is_reference() && owner.holds_reference_in(&label.name, arguments);
        Some(if is_held_as_view {
            Type::shared(field_type)
        } else {
            field_type
        })
    }
}
