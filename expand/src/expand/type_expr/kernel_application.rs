use super::super::Expander;
use super::super::problems::ExpandProblems;
use crate::core::{KernelType, PrimitiveType, TypeExprKind};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;

pub(super) struct KernelApplication<'e, 's> {
    expander: &'e mut Expander<'s>,
}

impl<'e, 's> KernelApplication<'e, 's> {
    pub(super) fn new(expander: &'e mut Expander<'s>) -> Self {
        Self { expander }
    }

    pub(super) fn lower(
        self,
        kernel: KernelType,
        form: &Form,
        items: &[Form],
    ) -> Option<Result<TypeExprKind, Diagnostic>> {
        let lowered = match kernel {
            KernelType::Function(kind) => self.expander.lower_function_type(kind, form, items),
            KernelType::Reference(kind) => self.expander.lower_reference_type(kind, form, items),
            KernelType::Where => self.expander.lower_where(form, items),
            KernelType::With => self.expander.lower_with_type(form, items),
            KernelType::Owned => self.lower_owned(form, items),
            KernelType::Has | KernelType::Hole | KernelType::Primitive(_) => return None,
        };
        Some(lowered)
    }

    fn lower_owned(self, form: &Form, items: &[Form]) -> Result<TypeExprKind, Diagnostic> {
        let malformed = || ExpandProblems::malformed_type(KernelType::Owned, form.span());
        let [_, text] = items else {
            return Err(malformed());
        };
        match self.expander.lower_type(text)?.kind() {
            TypeExprKind::Primitive(PrimitiveType::Str) => {
                Ok(TypeExprKind::Primitive(PrimitiveType::String))
            }
            _ => Err(malformed()),
        }
    }
}
