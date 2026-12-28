use super::lent_clause::LentClause;
use super::lent_rendering::LentRendering;
use crate::core::{KernelType, KernelTypeForm, TypeExpr, TypeExprKind};
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::problems::ExpandProblems;
use crate::reader::Form;

pub(super) struct TemplateTypes {
    pub(super) template: TypeExpr,
    pub(super) lent: Option<LentRendering>,
}

impl TemplateTypes {
    const WHERE_PARTS: usize = 3;

    pub(super) fn lower(
        expander: &mut Expander<'_>,
        template: &Form,
        lent: Option<LentClause>,
    ) -> Result<Self, Diagnostic> {
        let Some(lent) = lent else {
            return Ok(Self {
                template: expander.lower_type(template)?,
                lent: None,
            });
        };
        let (template, view) = match Self::where_items(expander, template) {
            Some(items) => {
                Self::lower_under_where(expander, template, &[items, &[lent.view]].concat())?
            }
            None => (
                expander.lower_type(template)?,
                expander.lower_type(&lent.view)?,
            ),
        };
        Ok(Self {
            template,
            lent: Some(LentRendering::new(view, lent.text)),
        })
    }

    fn where_items<'f>(expander: &Expander<'_>, template: &'f Form) -> Option<&'f [Form]> {
        (template.as_list())
            .filter(|items| items.len() == Self::WHERE_PARTS && expander.is_where(&items[0]))
    }

    fn lower_under_where(
        expander: &mut Expander<'_>,
        template: &Form,
        items_and_view: &[Form],
    ) -> Result<(TypeExpr, TypeExpr), Diagnostic> {
        let parameterized = expander.lower_parameters(items_and_view, || {
            let form = KernelType::Form(KernelTypeForm::Where);
            ExpandProblems::malformed_type(form, template.span())
        })?;
        let [body, view] = parameterized.body.as_slice() else {
            unreachable!("a `where` of three items and a view hold one type and one view")
        };
        let body = Box::new(expander.lower_type(body)?);
        let kind = TypeExprKind::Where(parameterized.binders, body);
        Ok((
            TypeExpr::new(kind, template.span()),
            expander.lower_type(view)?,
        ))
    }
}
