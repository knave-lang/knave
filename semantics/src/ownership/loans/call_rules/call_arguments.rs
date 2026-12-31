use super::argument_binding::ArgumentBinding;
use super::coerced_arguments::{CoercedArgument, CoercedArguments};
use super::template_arguments::TemplateArguments;
use crate::core::RustTemplate;
use crate::ownership::MatchedOwners;
use crate::ownership::block_calls::{ConflictingArguments, TraitMethodCallee};
use crate::types::{
    DefinitionTable, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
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

    pub fn set_aside_before<'e>(&self, call: PassedCall<'e>) -> Vec<&'e TypedArgument> {
        if (call.arguments.iter())
            .all(|argument| matches!(argument.value.kind, TypedExprKind::Leaf(_)))
        {
            return Vec::new();
        }
        match self.definitions.called_template(call.callee) {
            Some(template) if self.are_bound_by(template, call.arguments) => {
                call.arguments.iter().collect()
            }
            Some(_) => Vec::new(),
            None => self.moved_before(call),
        }
    }

    fn are_bound_by(&self, template: &RustTemplate, arguments: &[TypedArgument]) -> bool {
        self.templates.bound_by(template) == ArgumentBinding::Always
            && !ArgumentBinding::is_avoided_by(template, arguments)
    }

    fn moved_before<'e>(&self, call: PassedCall<'e>) -> Vec<&'e TypedArgument> {
        let mutable = &self.program.ownership.lambdas.mutable_bindings;
        let conflicts = ConflictingArguments::of(call);
        let Some(last) = conflicts.last(|local| mutable.contains(&local)) else {
            return Vec::new();
        };
        if TraitMethodCallee::method(self.program, call.callee).is_some() {
            return Vec::new();
        }
        (call.arguments[..=last].iter().enumerate())
            .filter(|(position, _)| !conflicts.takes_mutably(*position))
            .map(|(_, argument)| argument)
            .collect()
    }

    pub fn coerced_in<'e>(&self, call: PassedCall<'e>) -> Vec<CoercedArgument<'e>> {
        CoercedArguments::new(self.program, self.definitions).taken_by(call)
    }

    pub fn called_template<'e>(&self, callee: &'e TypedExpr) -> Option<&'e RustTemplate>
    where
        'r: 'e,
    {
        self.definitions.called_template(callee)
    }

    pub fn matched_owners(&self) -> MatchedOwners<'r> {
        MatchedOwners::new(self.program, self.definitions)
    }

    pub fn defers(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.called_template(callee))
            .is_some_and(|template| self.templates.deferred_by(template).defers(position))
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
