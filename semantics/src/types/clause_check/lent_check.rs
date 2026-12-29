use rustc_hash::FxHashMap;

use super::clause_operands::ClauseOperands;
use super::form_scheme::FormScheme;
use crate::core::{BindingArena, RustClause};
use crate::diagnostic::Diagnostic;
use crate::types::declarations::Declarations;
use crate::types::display::TypeDisplay;
use crate::types::problems::{ClauseProblems, LentViewProblems};
use crate::types::ty::{GenericId, GenericParam, Scheme, Type};
use crate::types::view_coercion::ViewCoercion;

pub(in crate::types) struct LentCheck<'c> {
    bindings: &'c BindingArena,
    declarations: &'c Declarations,
}

impl<'c> LentCheck<'c> {
    pub(in crate::types) fn new(
        bindings: &'c BindingArena,
        declarations: &'c Declarations,
    ) -> Self {
        Self {
            bindings,
            declarations,
        }
    }

    pub(in crate::types) fn problem(
        &self,
        scheme: &Scheme,
        lent: &RustClause,
        view: &Type,
    ) -> Option<Diagnostic> {
        let scheme = FormScheme::new(scheme);
        self.view_problem(scheme, lent, view)
            .or_else(|| self.passing_problem(scheme, lent))
    }

    fn view_problem(
        &self,
        scheme: FormScheme,
        lent: &RustClause,
        view: &Type,
    ) -> Option<Diagnostic> {
        let span = lent.target.span();
        let Type::Ref(_, viewed) = view else {
            return Some(LentViewProblems::no_shared_borrow(span));
        };
        if !matches!(**viewed, Type::Primitive(_) | Type::Named(..)) {
            return Some(LentViewProblems::names_no_type(span));
        }
        let result = scheme.result();
        (!self.meets(viewed, result)).then(|| {
            let borrow = Type::shared(result.clone());
            let shown = self.display(&scheme.generics()).show(&borrow);
            LentViewProblems::does_not_meet(span, &shown)
        })
    }

    fn meets(&self, viewed: &Type, result: &Type) -> bool {
        let coercion = ViewCoercion::new(viewed, result);
        let views_items = coercion
            .viewed_items(self.declarations.types().rust_types())
            .is_some_and(|items| {
                items
                    .iter()
                    .all(|(item, element)| Self::agree(item, element))
            });
        views_items || coercion.views_string() || Self::agree(viewed, result)
    }

    fn agree(viewed: &Type, lent: &Type) -> bool {
        matches!((viewed, lent), (Type::Var(_), _) | (_, Type::Var(_)))
            || viewed.shares_head_with(lent)
                && (viewed.parts().into_iter().zip(lent.parts()))
                    .all(|(viewed, lent)| Self::agree(viewed, lent))
    }

    fn passing_problem(&self, scheme: FormScheme, lent: &RustClause) -> Option<Diagnostic> {
        if lent.passing.is_exact() {
            return None;
        }
        let generics = scheme.generics();
        let display = self.display(&generics);
        self.dropped_borrow(scheme, lent, display).or_else(|| {
            let operands = ClauseOperands::new(self.declarations, &generics, display);
            let uncopied = operands.uncopied(lent, |argument| scheme.parameter(argument).cloned());
            uncopied.into_iter().map(|(_, problem)| problem).next()
        })
    }

    fn dropped_borrow(
        &self,
        scheme: FormScheme,
        lent: &RustClause,
        display: TypeDisplay<'_>,
    ) -> Option<Diagnostic> {
        let argument = lent.passing.dropped_borrows.arguments().next()?;
        let passed = display.show(scheme.parameter(argument)?);
        Some(ClauseProblems::clause_drops_a_borrow(
            argument,
            &passed,
            lent.target.span(),
        ))
    }

    fn display<'d>(&'d self, generics: &'d FxHashMap<GenericId, GenericParam>) -> TypeDisplay<'d> {
        TypeDisplay::of_declarations(self.bindings, generics, self.declarations)
    }
}
