use knave_expand::mangle::NameMangler;

use super::changing_field_trait::ChangingFieldTrait;
use super::field_getter_name::FieldGetterName;
use super::field_reader::FieldReader;
use super::field_readers::FieldReaders;
use super::field_traits::FieldTraits;
use crate::core::{BindingId, CopyTrait, ModulePath};
use crate::types::typed::TypedProgram;

pub(in crate::types) struct FieldTraitNames<'p> {
    program: &'p TypedProgram,
}

impl<'p> FieldTraitNames<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::types) fn are_free(&self, reader: &FieldReader) -> bool {
        self.trait_path_is_unique(reader)
            && self.module_name_is_free()
            && !self.is_trait_method(&FieldGetterName::of(&reader.field))
    }

    pub(in crate::types) fn are_free_for_a_change(&self, reader: &FieldReader) -> bool {
        let changing_path =
            (self.path_of(reader.trait_binding)).map(ChangingFieldTrait::path_beside);
        let mut others = self.others_read(reader);
        !others.any(|other| self.path_of(other).map(str::to_string) == changing_path)
            && !self.is_trait_method(&ChangingFieldTrait::getter_of(&reader.field))
    }

    pub(in crate::types) fn copy_takes_getter(&self, reader: &FieldReader) -> bool {
        CopyTrait::BROUGHT_METHODS.contains(&&*FieldGetterName::of(&reader.field))
    }

    fn trait_path_is_unique(&self, reader: &FieldReader) -> bool {
        let own = self.path_of(reader.trait_binding);
        own.is_some() && !(self.others_read(reader)).any(|other| self.path_of(other) == own)
    }

    fn path_of(&self, field_trait: BindingId) -> Option<&'p str> {
        let table = self.program.declarations.traits().table();
        table.get(field_trait).map(|found| found.path.as_ref())
    }

    fn others_read<'s>(&'s self, reader: &FieldReader) -> impl Iterator<Item = BindingId> + 's {
        let own = reader.trait_binding;
        let field_traits = self
            .program
            .declarations
            .traits()
            .rust_paths()
            .field_traits();
        (field_traits.bindings().iter())
            .map(|(_, binding)| binding)
            .filter(move |binding| *binding != own && self.is_read(*binding))
    }

    fn is_read(&self, field_trait: BindingId) -> bool {
        (FieldReaders::of(self.program).iter()).any(|reader| reader.trait_binding == field_trait)
    }

    fn module_name_is_free(&self) -> bool {
        let mut roots = (self.program.modules.iter())
            .filter_map(|module| module.path.as_str().split(ModulePath::SEPARATOR).next());
        !roots.any(|root| NameMangler::value(root) == FieldTraits::MODULE)
    }

    fn is_trait_method(&self, getter: &str) -> bool {
        let mut methods = self.program.declarations.traits().methods.method_bindings();
        methods.any(|method| NameMangler::value(self.program.bindings.get(method).name()) == getter)
    }
}
