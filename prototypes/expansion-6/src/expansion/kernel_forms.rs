use super::Expansion;
use crate::expression::{DoForm, IfForm, LocalForm};
use crate::module_body::{UseDefinition, ValueDefinition};
use crate::requests::KernelFormKind;
use crate::syntax::{DefinitionForm, ExpressionForm, KernelForm};

pub trait KernelOperation<'s> {
    type Output;
    fn run<K: KernelFormKind<Expansion<'s>>>(self) -> Self::Output;
}

pub struct KernelForms;

impl KernelForms {
    pub fn run<'s, O: KernelOperation<'s>>(kernel: KernelForm, operation: O) -> O::Output {
        match kernel {
            KernelForm::Expression(ExpressionForm::If) => operation.run::<IfForm>(),
            KernelForm::Expression(ExpressionForm::Do) => operation.run::<DoForm>(),
            KernelForm::Definition(DefinitionForm::Def) => operation.run::<ValueDefinition>(),
            KernelForm::Definition(DefinitionForm::Use) => operation.run::<UseDefinition>(),
            KernelForm::Local => operation.run::<LocalForm>(),
        }
    }
}
