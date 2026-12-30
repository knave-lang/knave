mod conversion_candidate;

use super::deferred_decisions::DeferredDecisions;
use super::passing::PassingTables;
use super::problems::TypeProblems;
use super::try_source::TrySource;
use super::ty::Type;
use super::typed_conversion::TypedConversion;
use super::unification::Unification;
use super::unifier::Unifier;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use conversion_candidate::ConversionCandidate;

pub(super) struct TryConversion<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
    deferred: &'a mut DeferredDecisions,
}

impl<'a> TryConversion<'a> {
    pub(super) fn new(
        tables: PassingTables<'a>,
        unifier: &'a mut Unifier,
        deferred: &'a mut DeferredDecisions,
    ) -> Self {
        Self {
            tables,
            unifier,
            deferred,
        }
    }

    pub(super) fn convert(
        &mut self,
        source: &TrySource,
        returns: &Type,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let returns = self.unifier.resolve(returns);
        let Some(target) = TrySource::of(&returns, self.tables.declarations.types()) else {
            return Err(self.target_problem(source, &returns, span));
        };
        let (Some(source_error), Some(target_error)) =
            (source.result_error(), target.result_error())
        else {
            return Err(self.target_problem(source, &returns, span));
        };
        let conversion = self.conversion_variant(target_error, source_error, span)?;
        self.record(conversion);
        Ok(())
    }

    fn target_problem(&mut self, source: &TrySource, returns: &Type, span: Span) -> Diagnostic {
        TypeProblems::try_cannot_return(
            &source.needed(self.tables.bindings),
            &self.unification().describe(returns),
            span,
        )
    }

    fn conversion_variant(
        &mut self,
        error: &Type,
        source: &Type,
        span: Span,
    ) -> Result<TypedConversion, Diagnostic> {
        let Type::Named(binding, _) = error else {
            return Err(self.no_conversion(error, source, span));
        };
        let types = self.tables.declarations.types();
        let Some(definition) = types.enums.get(*binding) else {
            return Err(self.no_conversion(error, source, span));
        };
        if definition.rust.is_some() || !definition.params.is_empty() {
            return Err(self.no_conversion(error, source, span));
        }
        let candidates = ConversionCandidate::of(definition, source)
            .into_iter()
            .filter(|candidate| !types.is_box(&candidate.payload))
            .collect::<Vec<_>>();
        if candidates.len() > 1 {
            let payloads = candidates.iter().map(|candidate| &candidate.payload);
            let compared: Vec<&Type> = [source, error].into_iter().chain(payloads).collect();
            let described = self.unification().describe_all_apart(&compared);
            let variants: Vec<(String, String)> = (candidates.iter().zip(&described[2..]))
                .map(|(candidate, payload)| (candidate.name.to_string(), payload.clone()))
                .collect();
            return Err(TypeProblems::try_ambiguous_conversion(
                &described[0],
                &described[1],
                &variants,
                span,
            ));
        }
        let Some(candidate) = candidates.into_iter().next() else {
            return Err(self.no_conversion(error, source, span));
        };
        self.unifier
            .unify_erasing_text(&candidate.unified, source, span)
            .map_err(|_| self.no_conversion(error, source, span))?;
        Ok(TypedConversion {
            enum_binding: *binding,
            variant: candidate.variant,
            error: candidate.payload,
        })
    }

    fn no_conversion(&mut self, error: &Type, source: &Type, span: Span) -> Diagnostic {
        let described = self.unification().describe_all_apart(&[source, error]);
        TypeProblems::try_no_conversion(&described[0], &described[1], span)
    }

    fn record(&mut self, conversion: TypedConversion) {
        let known = self.deferred.conversions.iter().any(|known| {
            known.enum_binding == conversion.enum_binding && known.error == conversion.error
        });
        if !known {
            self.deferred.conversions.push(conversion);
        }
    }

    fn unification(&mut self) -> Unification<'_> {
        self.tables.unification(self.unifier)
    }
}

#[cfg(test)]
mod tests {
    use crate::diagnostic::DiagnosticCode;
    use crate::types::Type;
    use crate::types::passing::PassingFixture;

    #[test]
    fn an_error_enum_with_a_type_parameter_takes_no_conversion() {
        let mut fixture = PassingFixture::of_source(
            "(defenum (failure a) (described string) (caused a)) (defn main ())",
        );
        let failure = Type::Named(fixture.binding("failure"), vec![Type::bool()]);
        let converted = fixture.try_conversion().conversion_variant(
            &failure,
            &PassingFixture::string(),
            PassingFixture::span(),
        );
        let refusal = converted.err().expect("the enum takes a type parameter");
        assert_eq!(refusal.code(), Some(&DiagnosticCode::TRY_NO_CONVERSION));
    }
}
