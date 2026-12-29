use super::argument_binding::ArgumentBinding;
use super::template_arguments::TemplateArguments;
use crate::core::DeferredArguments;
use crate::ownership::block_calls::{ConflictingArguments, TraitMethodCallee};
use crate::types::{
    DefinitionTable, PassedCall, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct CallArguments<'r> {
    program: &'r TypedProgram,
    definitions: &'r DefinitionTable<'r>,
    templates: &'r TemplateArguments,
}

impl<'r> CallArguments<'r> {
    const CALL_END: char = ')';
    const METHOD_END: &'static str = "()";

    pub fn new(
        program: &'r TypedProgram,
        definitions: &'r DefinitionTable<'r>,
        templates: &'r TemplateArguments,
    ) -> Self {
        Self {
            program,
            definitions,
            templates,
        }
    }

    pub fn may_be_bound_by(&self, callee: &TypedExpr) -> bool {
        self.binding_of(callee) != ArgumentBinding::Never
    }

    pub fn are_bound_by(&self, call: PassedCall<'_>) -> bool {
        ArgumentBinding::is_possible_with(call.arguments)
            && self.binding_of(call.callee) == ArgumentBinding::Always
    }

    pub fn are_moved_before(&self, call: PassedCall<'_>) -> bool {
        let mutable = &self.program.ownership.lambdas.mutable_bindings;
        ConflictingArguments::of(call).last(mutable).is_some()
            && self.definitions.called_template(call.callee).is_none()
            && TraitMethodCallee::method(self.program, call.callee).is_none()
    }

    pub fn deferred_by(&self, callee: &TypedExpr) -> Option<DeferredArguments> {
        let template = self.definitions.called_template(callee)?;
        Some(self.templates.deferred_by(template))
    }

    pub fn may_fix_the_result_type_of(&self, callee: &TypedExpr) -> bool {
        match self.definitions.called_template(callee) {
            Some(template) => {
                let text = &template.template;
                let binds = self.templates.bound_by(template) != ArgumentBinding::Never;
                text.ends_with(Self::METHOD_END) || (text.ends_with(Self::CALL_END) && !binds)
            }
            None => matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(..))),
        }
    }

    fn binding_of(&self, callee: &TypedExpr) -> ArgumentBinding {
        (self.definitions.called_template(callee)).map_or(ArgumentBinding::Never, |template| {
            self.templates.bound_by(template)
        })
    }
}
