use super::{ExpressionForm, FieldAccessTyping};
use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::fields::{FieldOwner, FieldReadExpr};
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct FieldAccess<'e> {
    value: &'e Expr,
    label: &'e FieldLabel,
    span: Span,
}

impl<'e> FieldAccess<'e> {
    pub(in crate::types) fn new(value: &'e Expr, label: &'e FieldLabel, span: Span) -> Self {
        Self { value, label, span }
    }

    fn read_through_bounds<C: FieldAccessTyping>(
        &self,
        context: &mut C,
        owner: &Type,
    ) -> Option<Type> {
        let bound = context.field_bounds().read(owner, &self.label.name);
        let read = bound.or_else(|| context.open_field_reads().infer(owner, self.label))?;
        context
            .open_field_reads()
            .record_if_possibly_private(owner, self.label);
        Some(read)
    }

    fn declared_read<C: FieldAccessTyping>(
        &self,
        context: &mut C,
        value: &TypedExpr,
    ) -> Result<Type, Diagnostic> {
        let (owner, arguments) = FieldOwner::new(value, self.label).resolve(context)?;
        if let Some(private) = self.private_read(context, owner) {
            return Err(private);
        }
        let Some(read) = context.declared_read(owner, &self.label.name, &arguments) else {
            let similar = (context.field_visibility()).closest_field_of(owner, self.label);
            let owner_name = context.binding_name(owner);
            return Err(TypeProblems::unknown_field(
                &owner_name,
                self.label,
                similar,
            ));
        };
        context.record_macro_field_read(self.label, self.span);
        Ok(read.read)
    }

    fn private_read<C: FieldAccessTyping>(
        &self,
        context: &mut C,
        owner: BindingId,
    ) -> Option<Diagnostic> {
        if context.open_field_reads().is_judged(self.label) {
            return None;
        }
        context.field_visibility().refusal(owner, &[self.label])
    }
}

impl<C: FieldAccessTyping> ExpressionForm<C> for FieldAccess<'_> {
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = context.type_child(self.value)?;
        let read = match self.read_through_bounds(context, &value.ty) {
            Some(read) => read,
            None => self.declared_read(context, &value)?,
        };
        Ok(FieldReadExpr::new(value, self.label).typed(read, self.span))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use crate::types::fields::FieldOwnerProblems;
    use crate::types::forms::field_fixture::FieldFixture;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::problems::TypeProblems;
    use crate::types::ty::Type;
    use crate::types::unifier::LiteralKind;

    #[test]
    fn a_struct_field_read_has_the_declared_type() {
        let mut fixture = FieldFixture::of(FieldFixture::point());
        assert_eq!(fixture.read_type(), Some(FieldFixture::declared()));
    }

    #[test]
    fn a_struct_field_read_is_recorded_for_its_macro() {
        let mut fixture = FieldFixture::of(FieldFixture::point());
        let _ = fixture.read();
        assert_eq!(fixture.macro_reads, 1);
    }

    #[test]
    fn a_borrowed_struct_is_read_through() {
        let mut fixture = FieldFixture::of(Type::shared(FieldFixture::point()));
        assert_eq!(fixture.read_type(), Some(FieldFixture::declared()));
    }

    #[test]
    fn an_undeclared_field_of_a_struct_names_its_closest_field() {
        let mut fixture = FieldFixture::of_struct_without_the_field();
        let similar = Some(Rc::from(FieldFixture::SIMILAR));
        let expected =
            TypeProblems::unknown_field(FieldFixture::NAME, &FieldFixture::label(), similar);
        assert_eq!(fixture.refusal(), Some(format!("{expected:?}")));
        assert_eq!(fixture.macro_reads, 0);
    }

    #[test]
    fn a_literal_owner_is_refused() {
        let mut fixture = FieldFixture::open();
        fixture.literal = Some(LiteralKind::Integer);
        let expected =
            FieldOwnerProblems::literal_owner(LiteralKind::Integer, FormFixtures::span());
        assert_eq!(fixture.refusal(), Some(format!("{expected:?}")));
    }

    #[test]
    fn an_open_owner_of_a_field_no_struct_declares_is_refused() {
        let mut fixture = FieldFixture::open_beside(FieldFixture::WITHOUT_THE_FIELD);
        let similar = Some(Rc::from(FieldFixture::SIMILAR));
        let expected = FieldOwnerProblems::undeclared(&FieldFixture::label(), similar);
        assert_eq!(fixture.refusal(), Some(format!("{expected:?}")));
    }

    #[test]
    fn an_owner_that_is_no_struct_is_refused_by_its_field_bounds() {
        let mut fixture = FieldFixture::of(Type::bool());
        let expected = TypeProblems::no_fields(FieldFixture::SHOWN, FormFixtures::span());
        assert_eq!(fixture.refusal(), Some(format!("{expected:?}")));
    }

    #[test]
    fn a_read_of_an_unknown_value_takes_the_only_struct_with_the_field() {
        let mut fixture =
            FieldFixture::open_beside("(export mark) (defstruct mark :age i64) (defn main ())");
        assert_eq!(fixture.read_type(), Some(FieldFixture::declared()));
    }

    #[test]
    fn a_read_of_an_unknown_value_skips_a_struct_its_module_cannot_see() {
        let mut fixture = FieldFixture::open_beside("(defstruct mark :age i64) (defn main ())");
        let expected = FieldOwnerProblems::undeclared(&FieldFixture::label(), None);
        assert_eq!(fixture.refusal(), Some(format!("{expected:?}")));
    }
}
