use std::rc::Rc;

use super::reach_record::{Defined, GivenFields, GivenNames, WrittenNames};
use crate::core::{DefinitionForm, Keyword};
use crate::expand::state::DeclaredName;
use crate::reader::Form;

#[derive(Default)]
pub(in crate::expand) struct FailedForms {
    are_kept: bool,
}

impl FailedForms {
    pub(in crate::expand) fn keeping() -> Self {
        Self { are_kept: true }
    }

    pub(in crate::expand) fn keep(&self, form: &Form) -> Option<FailedForm> {
        (self.are_kept).then(|| FailedForm { form: form.clone() })
    }
}

pub(in crate::expand) struct FailedForm {
    form: Form,
}

impl FailedForm {
    pub(in crate::expand) fn defined_by_kernel(
        &self,
        definition: DefinitionForm,
    ) -> Defined<'static> {
        if Self::takes_a_name(definition) && !self.writes_a_name() {
            return Defined::UnknownNames;
        }
        Defined::NamesOf(GivenNames {
            claimed: self.claimed_by_kernel(definition),
            fields: GivenFields::None,
            cases: self.cases_of_kernel(definition),
        })
    }

    pub(in crate::expand) fn defined_by_definer(
        &self,
        declared: &[DeclaredName],
    ) -> Defined<'static> {
        let is_named = (declared.first()).map_or_else(
            || self.writes_a_name(),
            |declared| declared.name().is_some(),
        );
        if !is_named {
            return Defined::UnknownNames;
        }
        Defined::NamesOf(GivenNames {
            claimed: self.undeclared_name(declared),
            fields: self.fields(declared),
            cases: declared.iter().filter_map(DeclaredName::case).collect(),
        })
    }

    fn takes_a_name(definition: DefinitionForm) -> bool {
        matches!(
            definition,
            DefinitionForm::Def
                | DefinitionForm::Struct
                | DefinitionForm::Enum
                | DefinitionForm::RustTrait
                | DefinitionForm::RustType
                | DefinitionForm::Trait
        )
    }

    fn writes_a_name(&self) -> bool {
        self.name_place()
            .is_some_and(|place| match place.as_list() {
                Some([name, _, ..]) => Self::is_plain_name(name),
                _ => Self::is_plain_name(place),
            })
    }

    fn name_place(&self) -> Option<&Form> {
        self.form.as_list()?.get(1)
    }

    fn is_plain_name(form: &Form) -> bool {
        form.as_symbol()
            .is_some_and(|symbol| Keyword::field_name(symbol.name()).is_none())
    }

    fn claimed_by_kernel(&self, definition: DefinitionForm) -> WrittenNames {
        match definition {
            DefinitionForm::Def => WrittenNames::first_of(&self.form),
            _ => WrittenNames::of(&self.form),
        }
    }

    fn cases_of_kernel(&self, definition: DefinitionForm) -> Vec<Rc<str>> {
        match definition {
            DefinitionForm::Enum => WrittenNames::after_the_name_in(&self.form).into_plain(),
            _ => Vec::new(),
        }
    }

    fn undeclared_name(&self, declared: &[DeclaredName]) -> WrittenNames {
        if declared.is_empty() {
            WrittenNames::first_of(&self.form)
        } else {
            WrittenNames::default()
        }
    }

    fn fields(&self, declared: &[DeclaredName]) -> GivenFields {
        if declared.iter().any(DeclaredName::is_type) {
            GivenFields::AtLeast(WrittenNames::of(&self.form).into_keywords())
        } else {
            GivenFields::None
        }
    }
}
