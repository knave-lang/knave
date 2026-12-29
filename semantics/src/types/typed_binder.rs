use super::rust_types::OpaqueTypes;
use super::ty::Type;
use super::typed::{TypedBinder, TypedExpr};
use crate::core::{BindingId, PrimitiveType, ReferenceKind, TypeExpr, TypeExprKind};
use crate::source::Span;

impl TypedBinder {
    pub const RUST_INTEGER_FALLBACK: PrimitiveType = PrimitiveType::I32;

    pub fn new(binding: BindingId, ty: Type, span: Span) -> Self {
        Self {
            binding,
            ty,
            span,
            annotated: false,
            has_annotation: false,
            written_view: false,
            bound_by: None,
        }
    }

    pub fn written_view(annotation: Option<&TypeExpr>, signature: Option<&Type>) -> bool {
        annotation.map_or_else(
            || signature.is_some_and(Self::signature_writes_a_view),
            Self::annotation_writes_a_view,
        )
    }

    pub fn annotation_writes_a_view(written: &TypeExpr) -> bool {
        match written.kind() {
            TypeExprKind::Reference(ReferenceKind::Shared, ..) => true,
            TypeExprKind::Reference(ReferenceKind::Mutable, _, inner) => {
                Self::annotation_writes_a_view(inner)
            }
            _ => false,
        }
    }

    pub fn signature_writes_a_view(written: &Type) -> bool {
        match written {
            Type::Ref(_, inner) => matches!(
                inner.as_ref(),
                Type::Primitive(PrimitiveType::Str | PrimitiveType::String)
            ),
            Type::Mut(_, inner) => Self::signature_writes_a_view(inner),
            _ => false,
        }
    }

    pub fn shows_its_type(&self, opaque_types: OpaqueTypes<'_>) -> bool {
        (self.annotated && !opaque_types.is_opaque(&self.ty))
            || Self::holds_a_shown_integer(&self.ty, opaque_types)
    }

    fn holds_a_shown_integer(bound: &Type, opaque_types: OpaqueTypes<'_>) -> bool {
        match bound {
            Type::Primitive(primitive) => {
                primitive.is_integer() && *primitive != Self::RUST_INTEGER_FALLBACK
            }
            Type::Named(_, arguments) => {
                !opaque_types.is_opaque(bound)
                    && (arguments.iter())
                        .any(|argument| Self::holds_a_shown_integer(argument, opaque_types))
            }
            _ => false,
        }
    }

    pub fn with_type(&self, ty: Type) -> Self {
        Self { ty, ..self.clone() }
    }

    pub fn with_written_type(&self, value: &TypedExpr) -> Self {
        let written = value.holds_written_type() && !self.ty.holds_function();
        Self {
            annotated: self.annotated || written,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::typed_fixtures::TypedSource;
    use crate::types::typed::{TypedBinder, TypedExpr, TypedExprKind, TypedProgram};

    struct WrittenViewFixture {
        program: TypedProgram,
    }

    impl WrittenViewFixture {
        fn typed(source: &str) -> Self {
            Self {
                program: TypedSource::expand(source).typed(),
            }
        }

        fn parameter_of(&self, name: &str) -> &TypedBinder {
            let lambda = self
                .definition(name)
                .lambda_value()
                .expect("the definition is a function");
            &lambda.params[0]
        }

        fn closure_parameter_in(&self, name: &str) -> &TypedBinder {
            let closure = Self::first_closure_below(self.definition(name))
                .expect("the function holds a closure");
            let TypedExprKind::Fn(lambda) = &closure.kind else {
                unreachable!("the search finds closures only")
            };
            &lambda.params[0]
        }

        fn first_closure_below(expr: &TypedExpr) -> Option<&TypedExpr> {
            expr.children()
                .into_iter()
                .find_map(|child| match child.kind {
                    TypedExprKind::Fn(_) => Some(child),
                    _ => Self::first_closure_below(child),
                })
        }

        fn definition(&self, name: &str) -> &TypedExpr {
            let bindings = &self.program.bindings;
            let definitions = self
                .program
                .modules
                .iter()
                .flat_map(|module| &module.definitions);
            let found = definitions
                .into_iter()
                .find(|definition| bindings.get(definition.binding).name() == name)
                .expect("the source defines the name");
            &found.value
        }
    }

    #[test]
    fn a_parameter_that_a_signature_writes_as_a_str_reference_is_a_written_view() {
        let fixture = WrittenViewFixture::typed(
            "(type echo (fn ((ref str)) (ref str)))\n(defn echo (text) text)\n(defn main () (echo \"x\"))",
        );
        assert!(fixture.parameter_of("echo").written_view);
    }

    #[test]
    fn a_closure_parameter_typed_only_by_an_annotated_local_is_no_written_view() {
        let fixture = WrittenViewFixture::typed(
            "(defn main ()\n  (local (echo (fn ((ref str)) (ref str))) (fn (text) text))\n  (echo \"x\"))",
        );
        assert!(!fixture.closure_parameter_in("main").written_view);
    }
}
