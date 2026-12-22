use super::display::TypeDisplay;
use super::main_result_problems::MainResultProblems;
use super::named_function_problems::NamedFunctionProblems;
use super::pasted_type::PastedType;
use super::problems::TypeProblems;
use rustc_hash::FxHashMap;

use super::ty::{GenericId, Type, TypeVar};
use super::type_paster::TypePaster;
use super::typed::{
    TypedBodyItem, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda,
    TypedProgram,
};
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;

pub struct MainResult<'a> {
    program: &'a TypedProgram,
}

impl<'a> MainResult<'a> {
    pub fn check(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let problem = MainResult { program: &program }.problem();
        match problem {
            Some(problem) => Err(Self::with_warnings(problem, program.warnings)),
            None => Ok(program),
        }
    }

    fn with_warnings(problem: Diagnostic, warnings: Diagnostics) -> Diagnostics {
        let mut diagnostics = Diagnostics::from(problem);
        diagnostics.extend(warnings);
        diagnostics
    }

    fn problem(&self) -> Option<Diagnostic> {
        self.program
            .entry_module()
            .definitions
            .iter()
            .filter(|definition| self.is_main(definition))
            .find_map(|definition| self.definition_problem(definition))
    }

    fn is_main(&self, definition: &TypedDefinition) -> bool {
        self.program.entry_function == Some(definition.binding)
    }

    fn definition_problem(&self, definition: &TypedDefinition) -> Option<Diagnostic> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        match (self.is_admissible(definition, result), result.is_concrete()) {
            (true, true) => None,
            (true, false) => Some(self.open_result(definition, lambda, result)),
            (false, _) => Some(self.returned_value(definition, lambda, result)),
        }
    }

    fn open_result(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
        result: &Type,
    ) -> Diagnostic {
        match definition.named_function() {
            Some(_) => NamedFunctionProblems::cannot_infer(
                self.name(definition.binding),
                &self.shown_open(&definition.value.ty),
                definition.value.span,
            ),
            None => TypeProblems::cannot_infer_value(
                &self.shown_open(result),
                Self::returned_span(definition, lambda),
            ),
        }
    }

    fn returned_value(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
        result: &Type,
    ) -> Diagnostic {
        let shown = self.display().show(result);
        match definition.named_function() {
            Some(function) => MainResultProblems::names_function_of_value(
                &shown,
                self.name(function.binding),
                definition.value.span,
            ),
            None => {
                MainResultProblems::returns_value(&shown, Self::returned_span(definition, lambda))
            }
        }
    }

    fn name(&self, binding: BindingId) -> &str {
        let bindings = &self.program.bindings;
        let written = bindings.answering_macro(binding).unwrap_or(binding);
        bindings.get(written).name()
    }

    fn is_admissible(&self, definition: &TypedDefinition, result: &Type) -> bool {
        *result == Type::unit()
            || (self.program.declarations.types().enums())
                .result_error(&definition.value.ty)
                .is_some()
    }

    fn shown_open(&self, result: &Type) -> PastedType {
        let unknown = Type::Var(TypeVar::new(0));
        let unknowns: FxHashMap<GenericId, Type> = self
            .program
            .generics
            .keys()
            .map(|generic| (*generic, unknown.clone()))
            .collect();
        TypePaster::paste(&self.display(), &result.substitute(&unknowns))
    }

    fn display(&self) -> TypeDisplay<'a> {
        TypeDisplay::new(&self.program.bindings, &self.program.generics)
            .with_projections(self.program.declarations.traits().table().projections())
    }

    fn returned_span(definition: &TypedDefinition, lambda: &TypedLambda) -> Span {
        match lambda.body.items.last() {
            Some(TypedBodyItem::Expr(expr)) => Self::returned_expression(expr).span,
            _ => definition.span,
        }
    }

    fn returned_expression(expr: &TypedExpr) -> &TypedExpr {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => match block.items.last() {
                Some(TypedBodyItem::Expr(last)) => Self::returned_expression(last),
                _ => expr,
            },
            _ => expr,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MainResult;
    use crate::diagnostic::DiagnosticCode;
    use crate::types::TypedSource;

    struct EntryFixture;

    impl EntryFixture {
        const TWO_VALUED_FUNCTIONS: &str = "
            (defn main () 1)
            (defn start () 2)";

        fn reports_a_returned_value(entry: &str) -> bool {
            let mut source = TypedSource::expand(Self::TWO_VALUED_FUNCTIONS);
            source.enter_at(entry);
            MainResult::check(source.typed()).is_err_and(|diagnostics| {
                diagnostics.in_source_order().iter().any(|diagnostic| {
                    diagnostic.code() == Some(&DiagnosticCode::MAIN_RETURNS_VALUE)
                })
            })
        }
    }

    #[test]
    fn the_entry_binding_must_return_unit_whatever_its_name() {
        assert!(EntryFixture::reports_a_returned_value("start"));
    }

    #[test]
    fn a_main_that_is_not_the_entry_may_return_a_value() {
        assert!(!EntryFixture::reports_a_returned_value("absent"));
    }
}
