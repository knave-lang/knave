use std::borrow::Cow;

use super::call_target::CallTarget;
use super::callee_scheme::CalleeScheme;
use super::closure_slots::ClosureUse;
use super::elements::text_content::TextContent;
use super::function_value::FunctionValue;
use super::inline_rust::InlineRust;
use super::map_queries::MapQueries;
use super::meetings::view_call::ViewCall;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::template_call::TemplateCall;
use super::text_position::TextPositions;
use super::text_program::TextProgram;
use super::user_function::UserFunction;
use crate::core::{BindingId, RustTemplate};
use crate::types::{Scheme, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

pub struct Callee<'c, 't> {
    program: &'c TextProgram<'t>,
}

impl<'c, 't> Callee<'c, 't> {
    pub fn new(program: &'c TextProgram<'t>) -> Self {
        Self { program }
    }

    pub fn of(&self, callee: &'t TypedExpr) -> Option<Box<dyn CallTarget<'t> + 't>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self.global(*binding, callee),
            TypedExprKind::Leaf(TypedLeaf::Rust(template))
                if self.program.types().text_views().view_owned_text(template) =>
            {
                Some(Box::new(ViewCall::new(CalleeScheme::new(&callee.ty, &[]))))
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let scheme = Self::nests_text(&callee.ty)
                    .then(|| self.program.types().template_scheme(template, &callee.ty))
                    .flatten();
                Some(self.inline((scheme, template), callee))
            }
            _ => None,
        }
    }

    pub fn closure_use(&self, callee: &TypedExpr) -> ClosureUse {
        let template = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(..)) => true,
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self
                .program
                .definitions()
                .get(*binding)
                .is_some_and(|definition| !matches!(definition.value.kind, TypedExprKind::Fn(_))),
            _ => false,
        };
        if template {
            ClosureUse::Fixed
        } else {
            ClosureUse::Free
        }
    }

    fn global(
        &self,
        binding: BindingId,
        callee: &'t TypedExpr,
    ) -> Option<Box<dyn CallTarget<'t> + 't>> {
        match (
            self.program.definitions().get(binding),
            self.program.written().trait_method(binding),
        ) {
            (_, Some(declared)) => Some(Box::new(self.trait_method(declared, callee))),
            (Some(definition), None) if self.program.types().writes_a_view(definition) => {
                Some(Box::new(ViewCall::new(Self::scheme_of(definition))))
            }
            (Some(definition), None) => Some(Self::defined(definition)),
            (None, None) => None,
        }
    }

    fn trait_method(&self, declared: BindingId, callee: &'t TypedExpr) -> FunctionValue<'t> {
        let scheme = CalleeScheme::new(&callee.ty, &[]);
        let method = FunctionValue::new(scheme, Slot::from(SlotOwner::TraitMethod(declared)));
        if self.program.written().has_receiver(declared) {
            method.beside_a_receiver()
        } else {
            method
        }
    }

    fn inline(
        &self,
        (scheme, template): (Option<Cow<'t, Scheme>>, &'t RustTemplate),
        callee: &'t TypedExpr,
    ) -> Box<dyn CallTarget<'t> + 't> {
        match scheme {
            Some(Cow::Borrowed(scheme)) => Box::new(TemplateCall::new(CalleeScheme::new(
                &scheme.body,
                &scheme.params,
            ))),
            Some(Cow::Owned(scheme)) => Box::new(TemplateCall::new(CalleeScheme::owned(scheme))),
            None => Box::new(InlineRust::new(
                (CalleeScheme::new(&callee.ty, &[]), template),
                self.map_queries(callee),
            )),
        }
    }

    fn nests_text(callee: &Type) -> bool {
        match callee {
            Type::Function(_, parameters, result) => {
                TextPositions::holds_text(result)
                    && (TextContent(result).is_nested()
                        || parameters.iter().any(|part| TextContent(part).is_nested()))
            }
            _ => false,
        }
    }

    fn map_queries(&self, callee: &TypedExpr) -> Vec<usize> {
        match &callee.ty {
            Type::Function(_, parameters, _) => {
                MapQueries::new(self.program.types()).of(parameters)
            }
            _ => Vec::new(),
        }
    }

    fn scheme_of(definition: &'t TypedDefinition) -> CalleeScheme<'t> {
        CalleeScheme::new(&definition.scheme.body, &definition.scheme.params)
    }

    fn defined(definition: &'t TypedDefinition) -> Box<dyn CallTarget<'t> + 't> {
        let scheme = Self::scheme_of(definition);
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => {
                Box::new(UserFunction::new(scheme, definition.binding, lambda))
            }
            _ => Box::new(TemplateCall::new(scheme)),
        }
    }
}
