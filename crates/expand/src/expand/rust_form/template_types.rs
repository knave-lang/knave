use super::lent_clause::LentClause;
use super::lent_rendering::LentRendering;
use crate::core::TypeExpr;
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::type_expr::where_form::WhereForm;
use crate::reader::Form;

pub(super) struct TemplateTypes {
    pub(super) template: TypeExpr,
    pub(super) lent: Option<LentRendering>,
}

impl TemplateTypes {
    pub(super) fn lower(
        expander: &mut Expander<'_>,
        template: &Form,
        lent: Option<LentClause>,
    ) -> Result<Self, Diagnostic> {
        let Some(LentClause { view, text }) = lent else {
            return Ok(Self {
                template: expander.lower_type(template)?,
                lent: None,
            });
        };
        let (template, views) = Self::lower_with(expander, template, &[view])?;
        Ok(Self {
            template,
            lent: (views.into_iter().next()).map(|view| LentRendering::new(view, text)),
        })
    }

    fn lower_with(
        expander: &mut Expander<'_>,
        template: &Form,
        views: &[Form],
    ) -> Result<(TypeExpr, Vec<TypeExpr>), Diagnostic> {
        if let Some(items) = Self::where_items(expander, template) {
            let (kind, views) = WhereForm::new(expander, template, items).lower_with(views)?;
            return Ok((TypeExpr::new(kind, template.span()), views));
        }
        let template = expander.lower_type(template)?;
        let views = (views.iter())
            .map(|view| expander.lower_type(view))
            .collect::<Result<_, Diagnostic>>()?;
        Ok((template, views))
    }

    fn where_items<'f>(expander: &Expander<'_>, template: &'f Form) -> Option<&'f [Form]> {
        (template.as_list())
            .filter(|items| items.first().is_some_and(|head| expander.is_where(head)))
    }
}
