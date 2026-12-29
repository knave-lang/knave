use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;
use crate::types::{ProgramDefinitions, Type, TypedExpr, TypedExprKind, TypedProgram};

pub(super) struct LentValue<'r> {
    span: Span,
    program: &'r TypedProgram,
}

impl<'r> LentValue<'r> {
    pub(super) fn of(conflict: &Diagnostic, program: &'r TypedProgram) -> Self {
        let changed = conflict.primary().span();
        Self {
            span: conflict.labels().nth(1).map_or(changed, Label::span),
            program,
        }
    }

    pub(super) fn is_copied(&self) -> bool {
        self.types(Self::behind_a_change).are_copied(self.program)
    }

    fn behind_a_change(ty: &Type) -> &Type {
        match ty {
            Type::Mut(_, referent) => referent,
            _ => ty,
        }
    }

    pub(super) fn may_be_copied_later(&self) -> bool {
        let types = self.types(Type::referent);
        types.are_learned_after(self.program) || types.are_copied(self.program)
    }

    fn types(&self, behind: impl Fn(&Type) -> &Type) -> ValueTypes {
        let values = (self.expressions_around().into_iter()).filter(|expr| expr.span == self.span);
        ValueTypes::of(values.map(|value| behind(&value.ty).clone()).collect())
    }

    pub(super) fn has_a_written_borrow(&self) -> bool {
        (self.expressions_around().into_iter()).any(|expr| self.is_the_borrow(expr))
    }

    fn is_the_borrow(&self, expr: &TypedExpr) -> bool {
        matches!(&expr.kind, TypedExprKind::Borrow(_, lent) if lent.span == self.span)
            && expr.span != self.span
    }

    fn expressions_around(&self) -> Vec<&'r TypedExpr> {
        let mut found = Vec::new();
        let definitions = ProgramDefinitions::new(self.program).iter();
        for definition in definitions.filter(|definition| definition.span.contains(self.span)) {
            Self::collect(&definition.value, &mut found);
        }
        found
    }

    fn collect(expr: &'r TypedExpr, found: &mut Vec<&'r TypedExpr>) {
        found.push(expr);
        for child in expr.children() {
            Self::collect(child, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LentValue;
    use crate::source::{SourceId, Span};
    use crate::types::TypedSource;

    struct LentFixture;

    impl LentFixture {
        const WRITTEN: &str = "(defn keep ((x int)) (ref x) true)";
        const INFERRED: &str = "
            (type look (where (a) (fn ((ref a) (option a)) bool)))
            (defn look (value kept) (match kept ((some _) true) (none false)))
            (defn keep ((x (ref str))) (look x none))";

        fn has_a_written_borrow_after(form: &str, source: &str) -> bool {
            let start = source.find(form).expect("the source holds the form") + form.len();
            let program = TypedSource::expand(source).typed();
            let lent = LentValue {
                span: Span::new(SourceId::new(0), start..start + "x".len()),
                program: &program,
            };
            lent.has_a_written_borrow()
        }
    }

    #[test]
    fn only_a_borrow_that_the_source_writes_is_a_written_borrow() {
        assert!(LentFixture::has_a_written_borrow_after(
            "(ref ",
            LentFixture::WRITTEN
        ));
        assert!(!LentFixture::has_a_written_borrow_after(
            "(look ",
            LentFixture::INFERRED
        ));
    }
}
