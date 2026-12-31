use super::lifetime_problems::LifetimeProblems;
use crate::core::{BindingId, TypeExpr, TypeExprKind};
use crate::diagnostic::Diagnostic;
use crate::types::declarations::TraitDeclarations;

pub struct ResultBorrowSource<'t> {
    parameters: &'t [TypeExpr],
    result: &'t TypeExpr,
}

struct WrittenReferences {
    named: usize,
    elided: usize,
}

impl<'t> ResultBorrowSource<'t> {
    pub fn of(written: &'t TypeExpr) -> Option<Self> {
        match written.kind() {
            TypeExprKind::Where(_, inner) => Self::of(inner),
            TypeExprKind::Function(_, parameters, result) => Some(Self { parameters, result }),
            _ => None,
        }
    }

    pub fn declared(
        written: &'t TypeExpr,
        binding: BindingId,
        traits: &TraitDeclarations,
    ) -> Result<(), Diagnostic> {
        if traits.methods().get(&binding).is_some() {
            return Ok(());
        }
        Self::of(written).map_or(Ok(()), |source| source.check())
    }

    pub fn check(&self) -> Result<(), Diagnostic> {
        if self.names_its_source() {
            return Ok(());
        }
        Err(LifetimeProblems::unnamed_result_borrow(self.result.span()))
    }

    fn names_its_source(&self) -> bool {
        let inputs: usize = self
            .parameters
            .iter()
            .map(|parameter| WrittenReferences::of(parameter).count())
            .sum();
        WrittenReferences::of(self.result).elided == 0 || inputs <= 1
    }
}

impl WrittenReferences {
    fn of(written: &TypeExpr) -> Self {
        let mut references = Self {
            named: 0,
            elided: 0,
        };
        references.add(written);
        references
    }

    fn count(&self) -> usize {
        self.named + self.elided
    }

    fn add(&mut self, written: &TypeExpr) {
        match written.kind() {
            TypeExprKind::Reference(_, Some(_), inner) => {
                self.named += 1;
                self.add(inner);
            }
            TypeExprKind::Reference(_, None, inner) => {
                self.elided += 1;
                self.add(inner);
            }
            TypeExprKind::Named(_, arguments) => arguments.iter().for_each(|part| self.add(part)),
            TypeExprKind::Where(_, inner) => self.add(inner),
            TypeExprKind::With(inner, _) => self.add(inner),
            TypeExprKind::Primitive(_)
            | TypeExprKind::Function(..)
            | TypeExprKind::Hole
            | TypeExprKind::Trait(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ResultBorrowSource;
    use crate::core::{BindingId, ReferenceKind, TypeExpr, TypeExprKind};
    use crate::types::signatures::WrittenTypeFixture;

    struct SignatureFixture;

    impl SignatureFixture {
        const TEXT: BindingId = BindingId::from_index(0);

        fn elided() -> TypeExpr {
            WrittenTypeFixture::reference(ReferenceKind::Shared, WrittenTypeFixture::integer())
        }

        fn named() -> TypeExpr {
            let referent = Box::new(WrittenTypeFixture::integer());
            WrittenTypeFixture::expression(TypeExprKind::Reference(
                ReferenceKind::Shared,
                Some(Self::TEXT),
                referent,
            ))
        }

        fn is_refused(written: &TypeExpr) -> bool {
            ResultBorrowSource::of(written)
                .expect("the signature is a function type")
                .check()
                .is_err()
        }
    }

    #[test]
    fn a_result_borrow_beside_two_elided_borrows_names_no_source() {
        let parameters = vec![SignatureFixture::elided(), SignatureFixture::elided()];
        let written = WrittenTypeFixture::function(parameters, SignatureFixture::elided());
        assert!(SignatureFixture::is_refused(&written));
    }

    #[test]
    fn a_result_borrow_beside_two_named_borrows_names_no_source() {
        let parameters = vec![SignatureFixture::named(), SignatureFixture::named()];
        let written = WrittenTypeFixture::function(parameters, SignatureFixture::elided());
        assert!(SignatureFixture::is_refused(&written));
    }

    #[test]
    fn a_signature_under_a_where_is_checked_too() {
        let parameters = vec![SignatureFixture::elided(), SignatureFixture::elided()];
        let function = WrittenTypeFixture::function(parameters, SignatureFixture::elided());
        let bounded = TypeExprKind::Where(Vec::new(), Box::new(function));
        assert!(SignatureFixture::is_refused(
            &WrittenTypeFixture::expression(bounded)
        ));
    }
}
