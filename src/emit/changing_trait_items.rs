use super::changed_field::ChangedField;
use super::emitted_field_trait::FieldTrait;
use super::fragment::Fragment;
use super::implementing_type::ImplementingType;
use super::types::{LifetimeScope, RustTypes, TypePosition};
use crate::types::ChangingFieldTrait;

pub(super) struct ChangingTraitItems<'t> {
    field_trait: &'t FieldTrait<'t>,
    signature: String,
}

impl<'t> ChangingTraitItems<'t> {
    pub(super) fn new(types: &RustTypes, field_trait: &'t FieldTrait<'t>) -> Self {
        let field = types.show_in(
            ChangedField::new(field_trait.plan).ty(),
            TypePosition::Signature,
            &LifetimeScope::default(),
        );
        let getter = &field_trait.changing_getter;
        Self {
            field_trait,
            signature: format!("fn {getter}(&mut self) -> &mut {field}"),
        }
    }

    pub(super) fn declarations(&self) -> Vec<Vec<Fragment>> {
        if self.field_trait.plan.changes.implementors().is_empty() {
            return Vec::new();
        }
        vec![self.declaration(), self.reference_impl()]
    }

    fn declaration(&self) -> Vec<Fragment> {
        let supertrait = &self.field_trait.name;
        let name = ChangingFieldTrait::path_beside(supertrait);
        Self::braced(
            format!("pub trait {name}: {supertrait}"),
            vec![Fragment::Text(format!("{};", self.signature))],
        )
    }

    fn reference_impl(&self) -> Vec<Fragment> {
        let name = ChangingFieldTrait::path_beside(&self.field_trait.name);
        let getter = &self.field_trait.changing_getter;
        Self::braced(
            format!("impl<T: {name} + ?Sized> {name} for &mut T"),
            self.getter_returning(format!("T::{getter}(self)")),
        )
    }

    pub(super) fn implementation(&self, implementor: &ImplementingType) -> Vec<Fragment> {
        let ImplementingType { name, generics } = implementor;
        let path = ChangingFieldTrait::path_beside(&self.field_trait.path);
        Self::braced(
            format!("impl{generics} {path} for {name}"),
            self.getter_returning(format!("&mut self.{}", self.field_trait.getter)),
        )
    }

    fn getter_returning(&self, field: String) -> Vec<Fragment> {
        Self::braced(self.signature.clone(), vec![Fragment::Text(field)])
    }

    fn braced(head: String, body: Vec<Fragment>) -> Vec<Fragment> {
        vec![
            Fragment::Text(format!("{head} {{")),
            Fragment::Indented(body),
            Fragment::Newline,
            Fragment::Text("}".to_string()),
        ]
    }
}
