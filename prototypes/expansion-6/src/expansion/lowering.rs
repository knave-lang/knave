use super::Expansion;
use super::kernel_forms::{KernelForms, KernelOperation};
use crate::expression::CallForm;
use crate::requests::KernelFormKind;
use crate::requests::{
    BodyItemLowering, DefinitionDeclaring, ExpressionLowering, Handled, TopLevelItem,
};
use crate::syntax::{BodyItem, Diagnostic, Expr, Form, KernelForm};

struct InExpression<'f, 'e, 's> {
    form: &'f Form,
    expansion: &'e mut Expansion<'s>,
}

impl<'s> KernelOperation<'s> for InExpression<'_, '_, 's> {
    type Output = Result<Expr, Diagnostic>;

    fn run<K: KernelFormKind<Expansion<'s>>>(self) -> Self::Output {
        K::in_expression(self.form, self.expansion)
    }
}

struct InBody<'f, 'e, 's> {
    form: &'f Form,
    expansion: &'e mut Expansion<'s>,
}

impl<'s> KernelOperation<'s> for InBody<'_, '_, 's> {
    type Output = Result<BodyItem, Diagnostic>;

    fn run<K: KernelFormKind<Expansion<'s>>>(self) -> Self::Output {
        K::in_body(self.form, self.expansion)
    }
}

struct AtTopLevel<'f, 'e, 's> {
    form: &'f Form,
    expansion: &'e mut Expansion<'s>,
}

impl<'s> KernelOperation<'s> for AtTopLevel<'_, '_, 's> {
    type Output = Result<TopLevelItem<Expansion<'s>>, Diagnostic>;

    fn run<K: KernelFormKind<Expansion<'s>>>(self) -> Self::Output {
        K::at_top_level(self.form, self.expansion)
    }
}

impl<'s> Handled<Expansion<'s>> for ExpressionLowering<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) -> Result<Expr, Diagnostic> {
        let form = self.0;
        match form {
            Form::Number(number) => Ok(Expr::Number(*number)),
            Form::Symbol(name) => Ok(Expr::Global(name.clone())),
            Form::List(_) => match KernelForm::of(form) {
                Some(kernel) => KernelForms::run(kernel, InExpression { form, expansion }),
                None => CallForm::new(form).lower(expansion),
            },
        }
    }
}

impl<'s> Handled<Expansion<'s>> for BodyItemLowering<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) -> Result<BodyItem, Diagnostic> {
        let form = self.0;
        match KernelForm::of(form) {
            Some(kernel) => KernelForms::run(kernel, InBody { form, expansion }),
            None => ExpressionLowering(form)
                .handle(expansion)
                .map(BodyItem::Expr),
        }
    }
}

impl<'s> Handled<Expansion<'s>> for DefinitionDeclaring<'_, Expansion<'s>> {
    fn handle(
        self,
        expansion: &mut Expansion<'s>,
    ) -> Result<TopLevelItem<Expansion<'s>>, Diagnostic> {
        let form = self.form;
        match KernelForm::of(form) {
            Some(kernel) => KernelForms::run(kernel, AtTopLevel { form, expansion }),
            None => Ok(TopLevelItem::NotADefinition),
        }
    }
}
