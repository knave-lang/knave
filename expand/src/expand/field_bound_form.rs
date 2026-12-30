use super::Expander;
use super::form_records::reach_record::Used;
use super::problems::ExpandProblems;
use crate::core::{BindingKind, KernelType, KernelTypeForm, Namespace, TypeBound};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;

pub(super) struct FieldBoundForm<'e, 's> {
    expander: &'e mut Expander<'s>,
}

impl<'e, 's> FieldBoundForm<'e, 's> {
    pub(super) fn new(expander: &'e mut Expander<'s>) -> Self {
        Self { expander }
    }

    pub(super) fn lower(self, bound: &Form) -> Option<Result<TypeBound, Diagnostic>> {
        let (name, parts) = bound.as_list()?.split_first()?;
        let symbol = name.as_symbol()?;
        let binding = self
            .expander
            .resolve_use(symbol, Namespace::Type, name.span())
            .ok()?;
        if !matches!(
            self.expander.kind(binding),
            BindingKind::KernelType(KernelType::Form(KernelTypeForm::Has))
        ) {
            return None;
        }
        let malformed =
            || ExpandProblems::malformed_type(KernelType::Form(KernelTypeForm::Has), bound.span());
        let [field, read] = parts else {
            return Some(Err(malformed()));
        };
        let Some(field) = self.expander.field_labels().keyword(field) else {
            return Some(Err(malformed()));
        };
        self.expander.records.reach.note(Used::Field(&field.name));
        Some(self.expander.lower_type(read).map(|read| TypeBound {
            binding,
            argument: Some(read),
            field: Some(field),
        }))
    }
}
