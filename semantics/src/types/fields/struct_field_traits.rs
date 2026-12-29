use std::collections::BTreeMap;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::field_implementor::FieldImplementor;
use super::field_trait::FieldTrait;
use super::private_structs::PrivateStructs;
use crate::core::{BindingId, CoreModule};
use crate::types::copy::CopyRules;
use crate::types::declarations::Declarations;
use crate::types::open_read::OpenRead;
use crate::types::structs::{StructDefinition, StructTable};
use crate::types::ty::{GenericId, GenericParam};

type DeclaringStructs<'a> = BTreeMap<BindingId, &'a StructDefinition>;

pub(in crate::types) struct StructFieldTraits<'a> {
    structs: &'a StructTable,
    private_structs: &'a PrivateStructs,
    reads: OpenRead<'a>,
}

impl<'a> StructFieldTraits<'a> {
    pub(in crate::types) fn new(
        declarations: &'a Declarations,
        generics: &'a FxHashMap<GenericId, GenericParam>,
    ) -> Self {
        Self {
            structs: &declarations.types().structs,
            private_structs: &declarations.types().private_structs,
            reads: OpenRead::new(CopyRules::new(declarations, generics)),
        }
    }

    pub(in crate::types) fn of_shared_fields(&self, modules: &[CoreModule]) -> Vec<FieldTrait> {
        (self.declaring_structs().into_iter())
            .filter(|(_, declaring)| self.are_read_by_name(declaring, modules))
            .map(|(field, declaring)| {
                FieldTrait::new(Rc::clone(field), self.implementors(field, &declaring))
            })
            .collect()
    }

    fn are_read_by_name(&self, declaring: &DeclaringStructs, modules: &[CoreModule]) -> bool {
        declaring.len() > 1
            || (declaring.keys())
                .any(|sole| (self.private_structs).is_readable_outside_its_module(*sole, modules))
    }

    fn declaring_structs(&self) -> BTreeMap<&'a Rc<str>, DeclaringStructs<'a>> {
        let mut declaring: BTreeMap<&Rc<str>, DeclaringStructs> = BTreeMap::new();
        for (binding, definition) in self.structs.iter() {
            for (field, _) in &definition.fields {
                (declaring.entry(field).or_default()).insert(binding, definition);
            }
        }
        declaring
    }

    fn implementors(&self, field: &str, declaring: &DeclaringStructs) -> Box<[FieldImplementor]> {
        (declaring.iter())
            .filter_map(|(binding, definition)| {
                let read = self.reads.of(definition, field)?.read;
                Some(FieldImplementor::new(*binding, definition, read))
            })
            .collect()
    }
}
