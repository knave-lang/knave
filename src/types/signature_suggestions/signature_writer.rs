use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::suggested_scheme::SuggestedScheme;
use crate::core::{
    BindingArena, BindingId, BindingInfo, BindingKind, BoundField, ClosureKind, ReferenceKind,
    TypeBinder, TypeBound, TypeExpr, TypeExprKind,
};
use crate::source::Span;
use crate::types::ty::{Bound, GenericId, GenericParam, Type};

pub(in crate::types) struct SignatureWriter<'s> {
    suggested: &'s SuggestedScheme,
    variables: FxHashMap<GenericId, BindingId>,
    span: Span,
}

impl<'s> SignatureWriter<'s> {
    pub(in crate::types) fn new(
        suggested: &'s SuggestedScheme,
        bindings: &mut BindingArena,
        span: Span,
    ) -> Self {
        let params = suggested.scheme().params.iter();
        let variables = params
            .map(|param| {
                let name = Rc::clone(&param.name);
                let variable = BindingInfo::new(name, BindingKind::TypeVariable, Some(span));
                (param.id, bindings.add(variable))
            })
            .collect();
        Self {
            suggested,
            variables,
            span,
        }
    }

    pub(in crate::types) fn written(&self) -> TypeExpr {
        let scheme = self.suggested.scheme();
        let binders = (scheme.params.iter())
            .map(|param| self.binder(param))
            .collect();
        let body = Box::new(self.type_expr(&scheme.body));
        TypeExpr::new(TypeExprKind::Where(binders, body), self.span)
    }

    fn binder(&self, param: &GenericParam) -> TypeBinder {
        TypeBinder {
            variable: self.variables[&param.id],
            bounds: param.bounds.iter().map(|bound| self.bound(bound)).collect(),
            span: self.span,
            lifetime: false,
        }
    }

    fn bound(&self, bound: &Bound) -> TypeBound {
        TypeBound {
            binding: bound.binding,
            argument: (bound.argument.as_ref()).map(|argument| self.type_expr(argument)),
            field: (self.suggested.field_of(bound)).map(|name| BoundField {
                name: Rc::clone(name),
                span: self.span,
            }),
        }
    }

    fn type_expr(&self, ty: &Type) -> TypeExpr {
        TypeExpr::new(self.kind(ty), self.span)
    }

    fn kind(&self, ty: &Type) -> TypeExprKind {
        match ty {
            Type::Var(_) => TypeExprKind::Hole,
            Type::Generic(generic) => TypeExprKind::Named(self.variables[generic], Vec::new()),
            Type::Primitive(primitive) => TypeExprKind::Primitive(*primitive),
            Type::Named(binding, arguments) => {
                TypeExprKind::Named(*binding, self.type_exprs(arguments))
            }
            Type::Function(_, parameters, result) => TypeExprKind::Function(
                ClosureKind::Fn,
                self.type_exprs(parameters),
                Box::new(self.type_expr(result)),
            ),
            Type::Ref(_, inner) | Type::Mut(_, inner) => TypeExprKind::Reference(
                Self::reference_kind(ty),
                None,
                Box::new(self.type_expr(inner)),
            ),
            Type::TraitObject(binding) => TypeExprKind::Trait(*binding),
        }
    }

    fn reference_kind(reference: &Type) -> ReferenceKind {
        if matches!(reference, Type::Mut(..)) {
            ReferenceKind::Mutable
        } else {
            ReferenceKind::Shared
        }
    }

    fn type_exprs(&self, types: &[Type]) -> Vec<TypeExpr> {
        types.iter().map(|ty| self.type_expr(ty)).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::SignatureWriter;
    use crate::core::{
        BindingArena, BindingId, BindingKind, BoundField, ClosureKind, PrimitiveType,
        ReferenceKind, TypeBinder, TypeExpr, TypeExprKind,
    };
    use crate::source::{SourceId, Span};
    use crate::types::fields::FieldTraitBindings;
    use crate::types::pasted_type::PastedType;
    use crate::types::signature_suggestions::SuggestedScheme;
    use crate::types::ty::{Bound, GenericId, GenericParam, Scheme, Type, TypeVar};

    struct WriterFixture {
        bindings: BindingArena,
        fields: FieldTraitBindings,
    }

    impl WriterFixture {
        const NAMED: BindingId = BindingId::from_index(40);
        const HAS_TOTAL: BindingId = BindingId::from_index(41);
        const INTEGER: Type = Type::Primitive(PrimitiveType::I64);

        fn new() -> Self {
            let mut fields = FieldTraitBindings::default();
            fields.record("total".into(), Self::HAS_TOTAL);
            Self {
                bindings: BindingArena::default(),
                fields,
            }
        }

        fn generic() -> GenericId {
            GenericId::new(0)
        }

        fn written(&mut self, bounds: Vec<Bound>, body: Type) -> (TypeBinder, TypeExpr) {
            let scheme = Scheme {
                params: vec![GenericParam {
                    id: Self::generic(),
                    name: "a".into(),
                    bounds,
                }],
                ..Scheme::monomorphic(body)
            };
            let suggested =
                SuggestedScheme::new(scheme, PastedType::new(String::new()), &self.fields);
            let span = Span::new(SourceId::new(0), 0..1);
            let written = SignatureWriter::new(&suggested, &mut self.bindings, span).written();
            let TypeExprKind::Where(binders, body) = written.kind().clone() else {
                panic!("a suggested scheme is written as a `where` type");
            };
            (binders[0].clone(), *body)
        }

        fn kind_of(body: Type) -> TypeExprKind {
            Self::new().written(Vec::new(), body).1.kind().clone()
        }

        fn is_integer(type_expr: &TypeExpr) -> bool {
            matches!(
                type_expr.kind(),
                TypeExprKind::Primitive(PrimitiveType::I64)
            )
        }
    }

    #[test]
    fn a_type_parameter_is_written_as_its_own_variable() {
        let mut fixture = WriterFixture::new();
        let body = Type::Generic(WriterFixture::generic());
        let (binder, body) = fixture.written(Vec::new(), body);
        let variable = fixture.bindings.get(binder.variable);
        assert_eq!(variable.name(), "a");
        assert_eq!(variable.kind(), BindingKind::TypeVariable);
        assert!(matches!(body.kind(), TypeExprKind::Named(named, _) if *named == binder.variable));
    }

    #[test]
    fn an_undecided_type_is_written_as_a_hole() {
        let kind = WriterFixture::kind_of(Type::Var(TypeVar::new(0)));
        assert!(matches!(kind, TypeExprKind::Hole));
    }

    #[test]
    fn a_named_type_keeps_its_arguments() {
        let named = Type::Named(WriterFixture::NAMED, vec![WriterFixture::INTEGER]);
        let TypeExprKind::Named(WriterFixture::NAMED, arguments) = WriterFixture::kind_of(named)
        else {
            panic!("a named type is written as a named type");
        };
        assert!(WriterFixture::is_integer(&arguments[0]));
    }

    #[test]
    fn a_callback_is_written_with_the_kind_that_the_help_shows() {
        let result = Box::new(WriterFixture::INTEGER);
        let callback = Type::Function(ClosureKind::FnMut, vec![Type::bool()], result);
        let TypeExprKind::Function(ClosureKind::Fn, parameters, result) =
            WriterFixture::kind_of(callback)
        else {
            panic!("a callback is written as `fn`");
        };
        assert_eq!(parameters.len(), 1);
        assert!(WriterFixture::is_integer(&result));
    }

    #[test]
    fn a_reference_keeps_its_kind() {
        let shared = WriterFixture::kind_of(Type::shared(WriterFixture::INTEGER));
        let mutable = WriterFixture::kind_of(Type::mutable(WriterFixture::INTEGER));
        assert!(matches!(
            shared,
            TypeExprKind::Reference(ReferenceKind::Shared, None, _)
        ));
        assert!(matches!(
            mutable,
            TypeExprKind::Reference(ReferenceKind::Mutable, None, _)
        ));
    }

    #[test]
    fn a_trait_object_is_written_as_its_trait() {
        let kind = WriterFixture::kind_of(Type::TraitObject(WriterFixture::NAMED));
        assert!(matches!(kind, TypeExprKind::Trait(WriterFixture::NAMED)));
    }

    #[test]
    fn a_bound_keeps_its_trait_and_its_argument() {
        let bound = Bound::with_argument(WriterFixture::NAMED, WriterFixture::INTEGER);
        let (binder, _) = WriterFixture::new().written(vec![bound], Type::bool());
        let written = &binder.bounds[0];
        assert_eq!(written.binding, WriterFixture::NAMED);
        assert!((written.argument.as_ref()).is_some_and(WriterFixture::is_integer));
        assert!(written.field.is_none());
    }

    #[test]
    fn a_bound_on_a_field_names_the_field() {
        let bound = Bound::with_argument(WriterFixture::HAS_TOTAL, WriterFixture::INTEGER);
        let (binder, _) = WriterFixture::new().written(vec![bound], Type::bool());
        let name = |field: &BoundField| Rc::clone(&field.name);
        let named = binder.bounds[0].field.as_ref().map(name);
        assert_eq!(named.as_deref(), Some("total"));
    }
}
