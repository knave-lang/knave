use std::borrow::Cow;

use super::callee_hold::CalleeHold;
use super::declared_holders::DeclaredHolders;
use super::global_paths::GlobalPaths;
use super::planned_program::PlannedProgram;
use super::slot_shapes::SlotShapes;
use super::slot_signature::SlotSignature;
use super::slot_type::SlotType;
use super::stored_functions::StoredFunctions;
use crate::core::{BindingId, ParsedTemplate, Piece};
use crate::ownership::InlineSignature;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub(super) struct CalleeSlots<'a> {
    planned: PlannedProgram<'a>,
}

impl<'a> CalleeSlots<'a> {
    pub(super) fn new(planned: PlannedProgram<'a>) -> Self {
        Self { planned }
    }

    pub(super) fn holders(&self) -> DeclaredHolders<'a> {
        DeclaredHolders::new(self.planned.program)
    }

    pub(super) fn held_by_name(&self, name: &TypedExpr, unnamed: usize) -> SlotType {
        match &name.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function))
                if !self.planned.program.template_borrows.is_template(name) =>
            {
                self.held_by_definition(*function)
            }
            _ => SlotType::Unnamed(unnamed),
        }
    }

    fn held_by_definition(&self, function: BindingId) -> SlotType {
        if GlobalPaths::is_static(self.planned.plan, function) {
            SlotType::Pointer
        } else if !self.hidden_params(function).is_empty() {
            SlotType::TakesFunction(function)
        } else {
            SlotType::Named(function)
        }
    }

    fn hidden_params(&self, function: BindingId) -> Vec<usize> {
        self.params_where(function, |param| !self.takes_pointer(function, param))
    }

    pub(super) fn takes_pointer(&self, function: BindingId, param: BindingId) -> bool {
        StoredFunctions::new(self.planned.program).stores(param)
            || self.planned.pointers.taken_by(function, param)
    }

    fn params_where(&self, function: BindingId, test: impl Fn(BindingId) -> bool) -> Vec<usize> {
        let lambda = (self.planned.plan.definition(function))
            .and_then(|definition| definition.value.lambda_value());
        (lambda.iter().flat_map(|lambda| &lambda.params).enumerate())
            .filter(|(_, param)| test(param.binding))
            .map(|(position, _)| position)
            .collect()
    }

    pub(super) fn signature(
        &self,
        callee: &TypedExpr,
        mut shapes: SlotShapes<'_>,
    ) -> Option<SlotSignature> {
        let hold = match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => self.hold_of(function),
            _ => CalleeHold::hiding(Vec::new()),
        };
        shapes.signature(self.declared(callee)?.as_ref(), &callee.ty, &hold)
    }

    fn hold_of(&self, function: BindingId) -> CalleeHold {
        let pointers = self.planned.pointers;
        let hidden = CalleeHold::hiding(self.hidden_params(function));
        if !pointers.contains(function) {
            return hidden;
        }
        let written = CalleeHold {
            pointer_params: self.params_where(function, |param| pointers.taken_by(function, param)),
            pointer_of: Some(function),
            ..hidden
        };
        if pointers.returned_by(function) {
            CalleeHold {
                hidden_params: Vec::new(),
                result: SlotType::Pointer,
                ..written
            }
        } else {
            written
        }
    }

    fn declared(&self, callee: &TypedExpr) -> Option<Cow<'a, Type>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                (self.planned.plan.definition(*function))
                    .map(|definition| Cow::Borrowed(&definition.scheme.body))
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                InlineSignature::of(template, &callee.ty).map(Cow::Owned)
            }
            _ => None,
        }
    }

    pub(super) fn lists_its_arguments(&self, callee: &TypedExpr) -> bool {
        (self.planned.program.template_borrows)
            .read_template(callee, false, |template, _| Self::is_array(template))
    }

    fn is_array(template: &ParsedTemplate) -> bool {
        matches!(
            template.pieces(),
            [Piece::Literal(opening), ..] if opening.ends_with('[')
        )
    }

    pub(super) fn hides_type(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.planned.program.template_borrows).read_template(callee, false, |template, _| {
            template.receives(position) || Self::is_block(template)
        })
    }

    fn is_block(template: &ParsedTemplate) -> bool {
        matches!(template.pieces(), [Piece::Literal(opening), ..] if opening.starts_with('{'))
    }
}
