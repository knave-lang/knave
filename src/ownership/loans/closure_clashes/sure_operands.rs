use rustc_hash::FxHashSet;

use crate::core::{BindingId, ParsedTemplate, TemplateExpression};
use crate::types::{
    ClauseChoice, DefinitionTable, ImplSelection, PassedCall, TypedArgument, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct SureOperands<'p> {
    stored_functions: &'p FxHashSet<BindingId>,
    definitions: DefinitionTable<'p>,
    clauses: ClauseChoice<'p>,
}

impl<'p> SureOperands<'p> {
    const ENDING_MACROS: [&'static str; 4] = ["panic", "todo", "unimplemented", "unreachable"];
    const READING_MACROS: [&'static str; 6] =
        ["eprint", "eprintln", "format", "print", "println", "vec"];
    const ENDING_FUNCTIONS: [&'static str; 2] = ["abort", "exit"];

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            stored_functions: &program.ownership.stored_function_parameters,
            definitions: DefinitionTable::of(program),
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn stored_functions(&self) -> &'p FxHashSet<BindingId> {
        self.stored_functions
    }

    pub fn called_function(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        (self.definitions.called_definition(callee))
            .filter(|definition| definition.with_lambda().is_some())
    }

    pub fn evaluated<'e>(&self, call: &PassedCall<'e>) -> Vec<(usize, &'e TypedArgument)> {
        let runs_a_function = self.runs_a_function(call.callee);
        (call.arguments.iter().enumerate())
            .filter(|(position, _)| runs_a_function || self.template_uses(call.callee, *position))
            .collect()
    }

    fn template_uses(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.clauses).read_selected_template(callee, false, |template| {
            Self::evaluates(template, position)
        })
    }

    pub fn holds_each_operand(&self, call: &PassedCall<'_>) -> bool {
        self.called_function(call.callee).is_some()
            || (self.clauses).read_selected_template(call.callee, false, |template| {
                Self::is_tuple_of(template, call.arguments.len())
            })
    }

    pub fn may_end_a_path_in(&self, value: &TypedExpr) -> bool {
        self.may_end_the_path(value)
            || (value.children().into_iter()).any(|part| self.may_end_a_path_in(part))
    }

    fn may_end_the_path(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            (self.clauses).read_selected_template(call.callee, false, Self::may_never_return)
        })
    }

    fn may_never_return(template: &ParsedTemplate) -> bool {
        (template.operation().expression()).map_or(true, |text| text.any(&Self::is_an_ending_part))
    }

    fn is_an_ending_part(part: &TemplateExpression) -> bool {
        match part {
            TemplateExpression::Macro(path, operands) => {
                Self::ends_with(path, &Self::ENDING_MACROS)
                    || (operands.iter().flatten())
                        .any(|operand| operand.any(&Self::is_an_ending_part))
            }
            TemplateExpression::Path(path) => Self::ends_with(path, &Self::ENDING_FUNCTIONS),
            _ => false,
        }
    }

    fn ends_with(path: &[&str], names: &[&str]) -> bool {
        path.last().is_some_and(|name| names.contains(name))
    }

    fn runs_a_function(&self, callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
            || self.called_function(callee).is_some()
            || self.is_written_method(callee)
    }

    pub fn is_written_method(&self, callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(_, Some(ImplSelection::Written(_))))
        )
    }

    fn evaluates(template: &ParsedTemplate, position: usize) -> bool {
        (template.operation().expression()).is_ok_and(|text| Self::uses(text, position))
    }

    fn uses(text: &TemplateExpression, position: usize) -> bool {
        text.placeholder() == Some(position)
            || (Self::read_parts(text.unwrapped()).into_iter())
                .any(|part| Self::uses(part, position))
    }

    fn read_parts<'e, 't>(text: &'e TemplateExpression<'t>) -> Vec<&'e TemplateExpression<'t>> {
        match text {
            TemplateExpression::Macro(path, Ok(operands))
                if Self::ends_with(path, &Self::READING_MACROS) =>
            {
                operands.iter().collect()
            }
            _ if Self::reads_each_part(text) => text.children(),
            _ => Vec::new(),
        }
    }

    fn reads_each_part(text: &TemplateExpression) -> bool {
        matches!(
            text,
            TemplateExpression::Reference { .. }
                | TemplateExpression::Unary(..)
                | TemplateExpression::Cast(..)
                | TemplateExpression::Binary(..)
                | TemplateExpression::Call(..)
                | TemplateExpression::MethodCall(..)
                | TemplateExpression::Tuple(_)
                | TemplateExpression::Array(_)
        )
    }

    fn is_tuple_of(template: &ParsedTemplate, length: usize) -> bool {
        let operands: Vec<_> = (0..length).map(TemplateExpression::Placeholder).collect();
        (template.operation().expression())
            .is_ok_and(|text| *text.unwrapped() == TemplateExpression::Tuple(operands))
    }
}
