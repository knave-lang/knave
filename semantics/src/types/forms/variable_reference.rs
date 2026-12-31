use super::{ExpressionForm, VariableTyping};
use crate::core::{BindingId, BindingKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::variant_arm_reference::VariantArmReference;

pub(in crate::types) struct VariableReference {
    binding: BindingId,
    span: Span,
}

impl VariableReference {
    pub(in crate::types) fn new(binding: BindingId, span: Span) -> Self {
        Self { binding, span }
    }

    fn type_variant_arm<C: VariableTyping>(
        &self,
        context: &mut C,
        reference: VariantArmReference,
    ) -> Result<TypedExpr, Diagnostic> {
        match reference.outer {
            Some(outer) => Self::new(outer, self.span).type_against(context, None),
            None => {
                let name = context.binding_name(self.binding);
                let variant = context.binding_name(reference.variant);
                Err(TypeProblems::variant_arm_value(&name, &variant, self.span))
            }
        }
    }

    fn type_global<C: VariableTyping>(
        &self,
        context: &mut C,
        name: &str,
    ) -> Result<TypedExpr, Diagnostic> {
        if context.is_unchecked(self.binding) {
            return Err(TypeProblems::compile_time_only(name, self.span));
        }
        if let Some(problem) = context.uncallable_method_problem(self.binding, name, self.span) {
            return Err(problem);
        }
        let referenced = context.referenced_global(self.binding, self.span);
        let ty = context.global_type(referenced);
        Ok(self.typed(TypedLeaf::Global(referenced, None), ty))
    }

    fn typed(&self, leaf: TypedLeaf, ty: Type) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Leaf(leaf),
            ty,
            span: self.span,
        }
    }
}

impl<C: VariableTyping> ExpressionForm<C> for VariableReference {
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        if let Some(reference) = context.variant_arm(self.binding) {
            return self.type_variant_arm(context, reference);
        }
        let name = context.binding_name(self.binding);
        match context.binding_kind(self.binding) {
            BindingKind::Local => {
                let ty = context.local_type(self.binding);
                Ok(self.typed(TypedLeaf::Local(self.binding), ty))
            }
            BindingKind::Global(_) => self.type_global(context, &name),
            _ => Err(TypeProblems::compile_time_only(&name, self.span)),
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::VariableReference;
    use crate::core::{BindingId, BindingKind, ModuleId, PrimitiveType};
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::source::Span;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        Bindings, ExpressionForm, GlobalReferences, LocalTypes, VariantArms,
    };
    use crate::types::problems::{OwnerName, TypeProblems};
    use crate::types::ty::Type;
    use crate::types::typed::TypedExpr;
    use crate::types::variant_arm_reference::VariantArmReference;

    struct VariableFixture {
        kinds: FxHashMap<BindingId, BindingKind>,
        arms: FxHashMap<BindingId, VariantArmReference>,
        unchecked: bool,
        selfless: bool,
    }

    impl VariableFixture {
        const VARIABLE: BindingId = BindingId::from_index(1);
        const OUTER: BindingId = BindingId::from_index(2);
        const VARIANT: BindingId = BindingId::from_index(3);

        fn of(kind: BindingKind) -> Self {
            Self {
                kinds: FxHashMap::from_iter([(Self::VARIABLE, kind)]),
                arms: FxHashMap::default(),
                unchecked: false,
                selfless: false,
            }
        }

        fn global() -> BindingKind {
            BindingKind::Global(ModuleId::new(0))
        }

        fn in_variant_arm(mut self, outer: Option<BindingId>) -> Self {
            let reference = VariantArmReference {
                outer,
                variant: Self::VARIANT,
            };
            self.arms.insert(Self::VARIABLE, reference);
            self.kinds.insert(Self::OUTER, BindingKind::Local);
            self
        }

        fn local_type() -> Type {
            Type::Primitive(PrimitiveType::U8)
        }

        fn global_type() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn reference(&mut self) -> Result<TypedExpr, Diagnostic> {
            VariableReference::new(Self::VARIABLE, FormFixtures::span()).type_against(self, None)
        }

        fn type_of(&mut self) -> Option<Type> {
            self.reference().ok().map(|typed| typed.ty)
        }

        fn refusal_code(&mut self) -> Option<DiagnosticCode> {
            self.reference().err()?.code().cloned()
        }

        fn code_of(problem: Diagnostic) -> Option<DiagnosticCode> {
            problem.code().cloned()
        }

        fn selfless_problem() -> Diagnostic {
            TypeProblems::wrong_argument_count(0, 1, FormFixtures::span())
        }
    }

    impl Bindings for VariableFixture {
        fn binding_name(&self, _binding: BindingId) -> String {
            "name".to_string()
        }

        fn shown_name(&self, binding: BindingId) -> String {
            self.binding_name(binding)
        }

        fn owner_name(&self, binding: BindingId) -> OwnerName {
            OwnerName::unqualified(&self.binding_name(binding))
        }

        fn binding_kind(&self, binding: BindingId) -> BindingKind {
            self.kinds[&binding]
        }
    }

    impl VariantArms for VariableFixture {
        fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
            self.arms.get(&binding).copied()
        }
    }

    impl LocalTypes for VariableFixture {
        fn local_type(&mut self, _binding: BindingId) -> Type {
            Self::local_type()
        }
    }

    impl GlobalReferences for VariableFixture {
        fn is_unchecked(&self, _binding: BindingId) -> bool {
            self.unchecked
        }

        fn uncallable_method_problem(
            &self,
            _binding: BindingId,
            _name: &str,
            _span: Span,
        ) -> Option<Diagnostic> {
            self.selfless.then(Self::selfless_problem)
        }

        fn referenced_global(&mut self, binding: BindingId, _span: Span) -> BindingId {
            binding
        }

        fn global_type(&mut self, _binding: BindingId) -> Type {
            Self::global_type()
        }
    }

    #[test]
    fn a_local_has_its_local_type() {
        let ty = VariableFixture::of(BindingKind::Local).type_of();
        assert_eq!(ty, Some(VariableFixture::local_type()));
    }

    #[test]
    fn a_global_has_its_global_type() {
        let ty = VariableFixture::of(VariableFixture::global()).type_of();
        assert_eq!(ty, Some(VariableFixture::global_type()));
    }

    #[test]
    fn an_unchecked_global_is_refused() {
        let mut fixture = VariableFixture::of(VariableFixture::global());
        fixture.unchecked = true;
        let expected = TypeProblems::compile_time_only("name", FormFixtures::span());
        assert_eq!(fixture.refusal_code(), VariableFixture::code_of(expected));
    }

    #[test]
    fn a_selfless_method_is_refused() {
        let mut fixture = VariableFixture::of(VariableFixture::global());
        fixture.selfless = true;
        let expected = VariableFixture::selfless_problem();
        assert_eq!(fixture.refusal_code(), VariableFixture::code_of(expected));
    }

    #[test]
    fn a_compile_time_binding_is_refused() {
        let mut fixture = VariableFixture::of(BindingKind::Macro(ModuleId::new(0)));
        let expected = TypeProblems::compile_time_only("name", FormFixtures::span());
        assert_eq!(fixture.refusal_code(), VariableFixture::code_of(expected));
    }

    #[test]
    fn a_variant_arm_binding_reads_its_outer_binding() {
        let mut fixture = VariableFixture::of(VariableFixture::global())
            .in_variant_arm(Some(VariableFixture::OUTER));
        assert_eq!(fixture.type_of(), Some(VariableFixture::local_type()));
    }

    #[test]
    fn a_variant_arm_binding_without_an_outer_binding_is_refused() {
        let mut fixture = VariableFixture::of(BindingKind::Local).in_variant_arm(None);
        let expected = TypeProblems::variant_arm_value("name", "name", FormFixtures::span());
        assert_eq!(fixture.refusal_code(), VariableFixture::code_of(expected));
    }
}
