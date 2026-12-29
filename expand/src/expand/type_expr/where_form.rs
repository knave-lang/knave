use super::super::Expander;
use super::super::problems::ExpandProblems;
use crate::core::{KernelType, KernelTypeForm, TypeExpr, TypeExprKind};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;

pub(in crate::expand) struct WhereForm<'e, 'x, 'f> {
    expander: &'e mut Expander<'x>,
    form: &'f Form,
    items: &'f [Form],
}

impl<'e, 'x, 'f> WhereForm<'e, 'x, 'f> {
    pub(in crate::expand) const PARTS: usize = 3;

    pub(in crate::expand) fn new(
        expander: &'e mut Expander<'x>,
        form: &'f Form,
        items: &'f [Form],
    ) -> Self {
        Self {
            expander,
            form,
            items,
        }
    }

    pub(in crate::expand) fn lower(self) -> Result<TypeExprKind, Diagnostic> {
        let (kind, _) = self.lower_with(&[])?;
        Ok(kind)
    }

    pub(in crate::expand) fn lower_with(
        self,
        further_types: &[Form],
    ) -> Result<(TypeExprKind, Vec<TypeExpr>), Diagnostic> {
        let malformed = || {
            let form = KernelType::Form(KernelTypeForm::Where);
            ExpandProblems::malformed_type(form, self.form.span())
        };
        if self.items.len() != Self::PARTS {
            return Err(malformed());
        }
        let scoped = [&self.items[2..], further_types].concat();
        let parameterized = (self.expander).lower_parameters(&self.items[1], scoped, malformed)?;
        let (body, further_types) = (parameterized.body)
            .split_first()
            .expect("a `where` of three parts has a body");
        let body = Box::new(self.expander.lower_type(body)?);
        let further_types = (further_types.iter())
            .map(|further| self.expander.lower_type(further))
            .collect::<Result<_, Diagnostic>>()?;
        Ok((
            TypeExprKind::Where(parameterized.binders, body),
            further_types,
        ))
    }
}
