use std::rc::Rc;

use super::Expander;
use super::rust_form::TemplateSource;
use super::shape::Shape;
use crate::core::{
    ClosureKind, CoreModule, DefinitionForm, Item, ItemKind, KernelForm, RustTemplate, TextView,
    TypeExpr, TypeExprKind,
};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;

pub(super) struct TextViewForm<'e, 'x, 'f> {
    expander: &'e mut Expander<'x>,
    form: &'f Form,
}

impl<'e, 'x, 'f> TextViewForm<'e, 'x, 'f> {
    const PARTS: usize = 4;

    pub(super) fn new(expander: &'e mut Expander<'x>, form: &'f Form) -> Self {
        Self { expander, form }
    }

    pub(super) fn lower(self, core: &mut CoreModule) -> Result<(), Diagnostic> {
        let shape = Shape::new(KernelForm::Definition(DefinitionForm::TextView), self.form);
        let [_, lent, view, template] = shape.exactly(Self::PARTS)? else {
            unreachable!("the shape holds exactly its parts")
        };
        let lent = self.expander.lower_type(lent)?;
        let view = self.expander.lower_type(view)?;
        let scheme = TypeExpr::new(
            TypeExprKind::Function(ClosureKind::Fn, vec![lent], Box::new(view)),
            self.form.span(),
        );
        let template = Rc::new(RustTemplate {
            template: shape.string(template)?.into(),
            type_expr: scheme,
            clauses: Vec::new(),
            lent: None,
            native: None,
            source: TemplateSource::new(self.expander).in_module(),
        });
        core.items.push(Item {
            kind: ItemKind::TextView(TextView { template }),
            span: self.form.span(),
            hidden: false,
        });
        Ok(())
    }
}
