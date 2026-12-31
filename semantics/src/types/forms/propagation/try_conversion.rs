use std::rc::Rc;

use super::try_source::TrySource;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::body::DeferredDecisions;
use crate::types::declarations::VariantPayload;
use crate::types::passing::PassingTables;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::TypedConversion;
use crate::types::unification::{Unification, Unifier};

pub(in crate::types) struct TryConversion<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
    deferred: &'a mut DeferredDecisions,
}

impl<'a> TryConversion<'a> {
    pub(in crate::types) fn new(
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

    pub(in crate::types) fn convert(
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
        let candidates: Vec<(usize, Rc<str>, Type)> = definition
            .variants
            .iter()
            .enumerate()
            .filter_map(|(variant, candidate)| {
                let VariantPayload::Positional(payloads) = &candidate.payload else {
                    return None;
                };
                let [payload] = payloads.as_slice() else {
                    return None;
                };
                (!types.is_box(payload) && Self::could_unify(payload, source))
                    .then(|| (variant, Rc::clone(&candidate.name), payload.clone()))
            })
            .collect();
        if candidates.len() > 1 {
            let payloads = candidates.iter().map(|(_, _, payload)| payload);
            let compared: Vec<&Type> = [source, error].into_iter().chain(payloads).collect();
            let described = self.unification().describe_all_apart(&compared);
            let variants: Vec<(String, String)> = (candidates.iter().zip(&described[2..]))
                .map(|((_, name, _), payload)| (name.to_string(), payload.clone()))
                .collect();
            return Err(TypeProblems::try_ambiguous_conversion(
                &described[0],
                &described[1],
                &variants,
                span,
            ));
        }
        let Some((variant, _, payload)) = candidates.first() else {
            return Err(self.no_conversion(error, source, span));
        };
        self.unifier
            .unify(payload, source, span)
            .map_err(|_| self.no_conversion(error, source, span))?;
        Ok(TypedConversion {
            enum_binding: *binding,
            variant: *variant,
            error: payload.clone(),
        })
    }

    fn no_conversion(&mut self, error: &Type, source: &Type, span: Span) -> Diagnostic {
        let described = self.unification().describe_all_apart(&[source, error]);
        TypeProblems::try_no_conversion(&described[0], &described[1], span)
    }

    fn could_unify(left: &Type, right: &Type) -> bool {
        if !right.has_vars() {
            return left == right;
        }
        match (left, right) {
            (_, Type::Var(_)) => true,
            (Type::Named(left, left_parts), Type::Named(right, right_parts)) => {
                left == right
                    && left_parts.len() == right_parts.len()
                    && left_parts
                        .iter()
                        .zip(right_parts)
                        .all(|(left, right)| Self::could_unify(left, right))
            }
            _ => false,
        }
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
    use super::TryConversion;
    use crate::core::PrimitiveType;
    use crate::diagnostic::DiagnosticCode;
    use crate::types::passing::PassingFixture;
    use crate::types::{ClosureKind, Type, TypeVar};

    #[test]
    fn a_function_error_with_an_open_part_does_not_convert() {
        let payload = Type::Function(
            ClosureKind::Fn,
            vec![Type::Primitive(PrimitiveType::I64)],
            Box::new(Type::Primitive(PrimitiveType::I64)),
        );
        let error = Type::Function(
            ClosureKind::Fn,
            vec![Type::Primitive(PrimitiveType::I64)],
            Box::new(Type::Var(TypeVar::new(0))),
        );
        assert!(!TryConversion::could_unify(&payload, &error));
    }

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
