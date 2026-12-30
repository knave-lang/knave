use std::rc::Rc;

use crate::core::PrimitiveType;
use crate::types::enums::{EnumDefinition, VariantDefinition, VariantPayload};
use crate::types::texts::HeldText;
use crate::types::ty::Type;

pub(super) struct ConversionCandidate {
    pub(super) variant: usize,
    pub(super) name: Rc<str>,
    pub(super) payload: Type,
    pub(super) unified: Type,
}

impl ConversionCandidate {
    pub(super) fn of(definition: &EnumDefinition, source: &Type) -> Vec<Self> {
        let written = Self::all(definition, source, Type::clone);
        if written.is_empty() {
            let source = match source {
                Type::Primitive(PrimitiveType::Str) => Type::str_ref(),
                other => other.clone(),
            };
            Self::all(definition, &source, |payload| {
                HeldText::new(payload).alike()
            })
        } else {
            written
        }
    }

    fn all(definition: &EnumDefinition, source: &Type, read: fn(&Type) -> Type) -> Vec<Self> {
        (definition.variants.iter().enumerate())
            .filter_map(|(variant, case)| {
                let payload = Self::only_payload(case)?;
                let candidate = Self {
                    variant,
                    name: Rc::clone(&case.name),
                    payload: payload.clone(),
                    unified: read(payload),
                };
                Self::could_unify(&candidate.unified, source).then_some(candidate)
            })
            .collect()
    }

    fn only_payload(case: &VariantDefinition) -> Option<&Type> {
        match &case.payload {
            VariantPayload::Positional(payloads) if payloads.len() == 1 => payloads.first(),
            _ => None,
        }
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
}

#[cfg(test)]
mod tests {
    use super::ConversionCandidate;
    use crate::core::PrimitiveType;
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::{ClosureKind, Type, TypeVar};

    struct Failure;

    impl Failure {
        fn owned_text() -> Type {
            Type::Primitive(PrimitiveType::String)
        }

        fn names(payloads: &str, error: &Type) -> Vec<String> {
            let source = format!("(defenum failure {payloads}) (defn main ())");
            let fixture = DeclarationsFixture::new(&source);
            let failure = (fixture.types().enums).get(fixture.binding("failure"));
            (ConversionCandidate::of(failure.expect("the source defines `failure`"), error).iter())
                .map(|candidate| candidate.name.to_string())
                .collect()
        }
    }

    #[test]
    fn a_case_of_the_written_payload_takes_the_error() {
        let cases = "(viewed (ref str)) (owned string)";
        assert_eq!(Failure::names(cases, &Type::str_ref()), ["viewed"]);
        assert_eq!(Failure::names(cases, &Failure::owned_text()), ["owned"]);
    }

    #[test]
    fn a_view_reaches_a_case_of_text_that_no_other_case_writes() {
        let cases = "(owned string) (counted int)";
        assert_eq!(Failure::names(cases, &Type::str_ref()), ["owned"]);
    }

    #[test]
    fn a_bare_text_error_reaches_a_case_of_bare_text() {
        let bare = Type::Primitive(PrimitiveType::Str);
        assert_eq!(Failure::names("(told str) (counted int)", &bare), ["told"]);
    }

    #[test]
    fn owned_text_reaches_no_case_of_views() {
        assert!(Failure::names("(viewed (ref str))", &Failure::owned_text()).is_empty());
    }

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
        assert!(!ConversionCandidate::could_unify(&payload, &error));
    }
}
