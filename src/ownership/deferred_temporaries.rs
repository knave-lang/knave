use super::kept_temporary_problems::{DeferredTemporary, KeptTemporaryProblems};
use crate::core::{DeferredPlaceholders, ParsedTemplate, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::types::owners::LendingExpression;
use crate::types::{
    DefinitionTable, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct DeferredTemporaries<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    problems: Vec<Diagnostic>,
}

struct TemplateCallee<'p> {
    template: &'p RustTemplate,
    name: Option<&'p str>,
}

impl<'p> DeferredTemporaries<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            problems: Vec::new(),
        }
    }

    pub fn check(mut self) -> Vec<Diagnostic> {
        let user_definitions = self
            .program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions);
        for definition in user_definitions {
            self.walk(&definition.value);
        }
        self.problems
    }

    fn walk(&mut self, expr: &'p TypedExpr) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr)
            && self.program.type_holds_borrow(&expr.ty)
            && let Some(callee) = self.template_callee(callee)
        {
            self.deferred_arguments(&callee, arguments);
        }
        for child in expr.children() {
            self.walk(child);
        }
    }

    fn template_callee(&self, callee: &'p TypedExpr) -> Option<TemplateCallee<'p>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(TemplateCallee {
                template,
                name: None,
            }),
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                let definition = self.definitions.definition(*binding)?;
                let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &definition.value.kind else {
                    return None;
                };
                Some(TemplateCallee {
                    template,
                    name: Some(self.program.bindings.get(*binding).name()),
                })
            }
            _ => None,
        }
    }

    fn deferred_arguments(&mut self, callee: &TemplateCallee<'p>, arguments: &'p [TypedArgument]) {
        for position in Self::deferred_positions(callee.template) {
            if let Some(argument) = arguments.get(position)
                && LendingExpression::argument_lends_a_temporary(argument)
            {
                self.report(callee, argument);
            }
        }
    }

    fn deferred_positions(template: &RustTemplate) -> Vec<usize> {
        std::iter::once(&template.template)
            .chain(template.clauses.iter().map(|clause| &clause.template))
            .filter_map(|text| ParsedTemplate::parse(text).ok())
            .flat_map(|parsed| DeferredPlaceholders::of(parsed.pieces()))
            .collect()
    }

    fn report(&mut self, callee: &TemplateCallee<'p>, argument: &TypedArgument) {
        self.problems
            .push(KeptTemporaryProblems::deferred_temporary(
                &DeferredTemporary {
                    argument: argument.value.span,
                    callee: callee.name,
                },
            ));
    }
}
