use crate::core::{BindingId, ParsedTemplate, Piece};
use crate::emit::function_slots::declared_callee::DeclaredCallee;
use crate::emit::function_slots::hidden_parts::HiddenParts;
use crate::emit::function_slots::slot_shapes::SlotShapes;
use crate::emit::function_slots::slot_signature::SlotSignature;
use crate::emit::function_slots::slot_type::SlotType;
use crate::emit::function_slots::written_result::WrittenResult;
use crate::emit::global_paths::GlobalPaths;
use crate::emit::plan::EmitPlan;
use crate::emit::stored_functions::StoredFunctions;
use crate::ownership::Subtree;
use crate::types::{
    GenericId, OpaqueTypes, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Clone, Copy)]
pub(super) struct CalleeSlots<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
}

impl<'a> CalleeSlots<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self { program, plan }
    }

    pub(super) fn program(&self) -> &'a TypedProgram {
        self.program
    }

    pub(super) fn held_by_name(&self, name: &TypedExpr, unnamed: usize) -> SlotType {
        match &name.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _))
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

    fn hidden_parts(&self, callee: &TypedExpr, function: BindingId) -> HiddenParts {
        HiddenParts {
            parameters: self.hidden_params(function),
            result: self.held_by_result(function),
            held_in_parameters: self.held_in_parameters(callee),
            written_generics: self.generics_written_by_template(callee, function),
        }
    }

    fn held_in_parameters(&self, callee: &TypedExpr) -> SlotType {
        if self.program.template_borrows.is_template(callee) {
            SlotType::ReadByTemplate
        } else {
            SlotType::Pointer
        }
    }

    fn generics_written_by_template(
        &self,
        callee: &TypedExpr,
        function: BindingId,
    ) -> Vec<GenericId> {
        let params = (self.plan.definition(function))
            .map(|definition| definition.scheme.params.as_slice())
            .unwrap_or_default();
        (params.iter())
            .filter(|param| self.writes_type(callee, &param.name))
            .map(|param| param.id)
            .collect()
    }

    fn writes_type(&self, callee: &TypedExpr, generic: &str) -> bool {
        (self.program.template_borrows).read_template(callee, false, |template, _| {
            (template.pieces().iter())
                .any(|piece| matches!(piece, Piece::TypePlaceholder { name } if name == generic))
        })
    }

    fn held_by_result(&self, function: BindingId) -> SlotType {
        let results = WrittenResult::new(self.program);
        let writes_functions = (self.plan.definition(function))
            .and_then(|definition| results.with_functions(definition))
            .is_some();
        if writes_functions {
            SlotType::Pointer
        } else {
            SlotType::Returned(function)
        }
    }

    fn hidden_params(&self, function: BindingId) -> Vec<usize> {
        let stored = StoredFunctions::new(self.program);
        let lambda =
            (self.plan.definition(function)).and_then(|definition| definition.value.lambda_value());
        (lambda.iter().flat_map(|lambda| &lambda.params).enumerate())
            .filter(|(_, param)| matches!(param.ty, Type::Function(..)))
            .filter(|(_, param)| !stored.stores(param.binding))
            .map(|(position, _)| position)
            .collect()
    }

    pub(super) fn held_by_closure(&self, closure: &TypedExpr, unnamed: usize) -> SlotType {
        if Subtree::first_capture(closure).is_some() {
            SlotType::Captured
        } else if self.lends_a_parameter(&closure.ty) {
            SlotType::LendingClosure(unnamed)
        } else {
            SlotType::Unnamed(unnamed)
        }
    }

    fn lends_a_parameter(&self, closure: &Type) -> bool {
        let parameters = closure.parameters().unwrap_or_default();
        (parameters.iter()).any(|parameter| self.program.type_holds_borrow(parameter))
            && self.program.is_function_returning_borrow(closure)
            && !self.names_an_opaque_type(closure)
    }

    fn names_an_opaque_type(&self, closure: &Type) -> bool {
        OpaqueTypes::new(self.program.declarations.types().rust_types()).occur_in(closure)
    }

    pub(super) fn signature(
        &self,
        callee: &TypedExpr,
        mut shapes: SlotShapes<'_>,
    ) -> Option<SlotSignature> {
        let hidden = match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _))
                if GlobalPaths::is_static(self.plan, function) =>
            {
                return Self::pointer_signature(&callee.ty, &mut shapes);
            }
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                self.hidden_parts(callee, function)
            }
            _ => HiddenParts {
                held_in_parameters: self.held_in_parameters(callee),
                ..HiddenParts::default()
            },
        };
        let declared = DeclaredCallee::of(self.program, self.plan, callee)?;
        shapes.signature(declared.signature(), &callee.ty, &hidden)
    }

    fn pointer_signature(pointer: &Type, shapes: &mut SlotShapes<'_>) -> Option<SlotSignature> {
        let (parameters, result) = SlotSignature::parts_of(pointer)?;
        let parameters = (parameters.iter())
            .map(|parameter| shapes.holding(parameter, SlotType::Pointer))
            .collect();
        let result = shapes.holding(result, SlotType::Pointer);
        Some(SlotSignature::new(parameters, result))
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
