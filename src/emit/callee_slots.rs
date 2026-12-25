use super::declared_callee::DeclaredCallee;
use super::global_paths::GlobalPaths;
use super::hidden_parts::HiddenParts;
use super::pinned_constructor::PinnedConstructor;
use super::plan::EmitPlan;
use super::slot_shapes::SlotShapes;
use super::slot_signature::SlotSignature;
use super::slot_type::SlotType;
use super::stored_functions::StoredFunctions;
use crate::core::{BindingId, ParsedTemplate, Piece};
use crate::ownership::Subtree;
use crate::types::{DeclaredHolders, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct CalleeSlots<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
}

impl<'a> CalleeSlots<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self { program, plan }
    }

    pub(super) fn holders(&self) -> DeclaredHolders<'a> {
        DeclaredHolders::new(self.program.declarations.types(), &self.program.bindings)
    }

    pub(super) fn held_by_name(&self, name: &TypedExpr, unnamed: usize) -> SlotType {
        match &name.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function))
                if !self.program.template_borrows.is_template(name) =>
            {
                self.held_by_definition(*function)
            }
            _ => SlotType::Unnamed(unnamed),
        }
    }

    fn held_by_definition(&self, function: BindingId) -> SlotType {
        if GlobalPaths::is_static(self.plan, function) {
            SlotType::Pointer
        } else if self.returns_a_function(function) {
            SlotType::Captured
        } else if !self.hidden_params(function).is_empty() {
            SlotType::TakesFunction(function)
        } else {
            SlotType::Named(function)
        }
    }

    fn returns_a_function(&self, function: BindingId) -> bool {
        (self.plan.definition(function)).is_some_and(|definition| {
            matches!(&definition.scheme.body, Type::Function(_, _, result) if result.holds_function())
        })
    }

    fn hidden_parts(&self, function: BindingId) -> HiddenParts {
        HiddenParts {
            parameters: self.hidden_params(function),
            result: if self.is_pinned_constructor(function) {
                SlotType::Constructed(function)
            } else {
                SlotType::Captured
            },
        }
    }

    fn is_pinned_constructor(&self, function: BindingId) -> bool {
        (self.plan.definition(function)).is_some_and(|definition| {
            PinnedConstructor::of(definition, self.program.declarations.types()).is_some()
        })
    }

    fn hidden_params(&self, function: BindingId) -> Vec<usize> {
        let stored = StoredFunctions::new(self.program);
        let lambda =
            (self.plan.definition(function)).and_then(|definition| definition.value.lambda_value());
        (lambda.iter().flat_map(|lambda| &lambda.params).enumerate())
            .filter(|(_, param)| !stored.stores(param.binding))
            .map(|(position, _)| position)
            .collect()
    }

    pub(super) fn held_by_closure(closure: &TypedExpr, unnamed: usize) -> SlotType {
        if Subtree::first_capture(closure).is_some() {
            SlotType::Captured
        } else {
            SlotType::Unnamed(unnamed)
        }
    }

    pub(super) fn signature(
        &self,
        callee: &TypedExpr,
        mut shapes: SlotShapes<'_>,
    ) -> Option<SlotSignature> {
        let hidden = match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function))
                if GlobalPaths::is_static(self.plan, function) =>
            {
                return Self::pointer_signature(&callee.ty, &mut shapes);
            }
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => self.hidden_parts(function),
            _ => HiddenParts::default(),
        };
        let declared = DeclaredCallee::of(self.program, self.plan, callee)?;
        shapes.signature(declared.signature(), &callee.ty, &hidden)
    }

    fn pointer_signature(pointer: &Type, shapes: &mut SlotShapes<'_>) -> Option<SlotSignature> {
        let Type::Function(_, parameters, result) = pointer else {
            return None;
        };
        Some(SlotSignature {
            parameters: (parameters.iter())
                .map(|parameter| shapes.holding(parameter, SlotType::Pointer))
                .collect(),
            result: shapes.holding(result, SlotType::Pointer),
        })
    }

    pub(super) fn lists_its_arguments(&self, callee: &TypedExpr) -> bool {
        (self.program.template_borrows)
            .read_template(callee, false, |template, _| Self::is_array(template))
    }

    fn is_array(template: &ParsedTemplate) -> bool {
        matches!(
            template.pieces(),
            [Piece::Literal(opening), ..] if opening.ends_with('[')
        )
    }

    pub(super) fn hides_type(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.program.template_borrows).read_template(callee, false, |template, _| {
            template.receives(position) || Self::is_block(template)
        })
    }

    fn is_block(template: &ParsedTemplate) -> bool {
        matches!(template.pieces(), [Piece::Literal(opening), ..] if opening.starts_with('{'))
    }
}
