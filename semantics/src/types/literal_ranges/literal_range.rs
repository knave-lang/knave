use super::super::admissible::Admissible;
use super::super::finalizer_sources::FinalizerSources;
use super::super::finalizer_state::FinalizerState;
use super::super::problems::{LiteralRangeProblems, TypeProblems};
use super::super::ty::{GenericId, Type};
use super::literal_fit::LiteralFit;
use super::written_number::WrittenNumber;
use crate::core::PrimitiveType;
use crate::diagnostic::Diagnostic;
use crate::reader::Number;
use crate::source::Span;

pub(in crate::types) struct LiteralRange<'a, 'c> {
    state: &'a FinalizerState<'c>,
    sources: FinalizerSources<'c>,
}

impl<'a, 'c> LiteralRange<'a, 'c> {
    pub(in crate::types) fn new(
        state: &'a FinalizerState<'c>,
        sources: FinalizerSources<'c>,
    ) -> Self {
        Self { state, sources }
    }

    pub(in crate::types) fn problem(&self, written: &WrittenNumber) -> Option<Diagnostic> {
        let WrittenNumber { number, ty, span } = *written;
        match ty {
            _ if !LiteralFit::is_representable(number.value()) => {
                Some(LiteralRangeProblems::new(number, span).out_of_range(PrimitiveType::F64))
            }
            Type::Generic(generic) if self.state.generics.origins().literal(*generic).is_none() => {
                self.generic_problem(number, *generic, span)
            }
            Type::Primitive(primitive) if !LiteralFit::fits(number.value(), ty) => {
                Some(LiteralRangeProblems::new(number, span).out_of_range(*primitive))
            }
            _ => None,
        }
    }

    fn generic_problem(
        &self,
        number: &Number,
        generic: GenericId,
        span: Span,
    ) -> Option<Diagnostic> {
        let admissible = self.sources.admissible_types(self.state.generics);
        match admissible.of(generic) {
            Admissible::Unbounded => {
                let parameter = self.shown(&Type::Generic(generic));
                let text = number.text();
                Some(TypeProblems::literal_of_any_type(text, &parameter, span))
            }
            Admissible::Open(types) | Admissible::Closed(types) => {
                let misfit = types
                    .iter()
                    .find(|candidate| !LiteralFit::fits(number.value(), candidate))?;
                let names: Vec<String> = types.iter().map(|each| self.shown(each)).collect();
                Some(TypeProblems::literal_misfit(
                    number.text(),
                    &self.shown(&Type::Generic(generic)),
                    &self.shown(misfit),
                    &names,
                    span,
                ))
            }
        }
    }

    fn shown(&self, ty: &Type) -> String {
        self.sources.display(self.state.generics).show(ty)
    }
}
