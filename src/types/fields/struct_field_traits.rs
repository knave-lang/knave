use std::collections::BTreeMap;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::field_trait::FieldTrait;
use crate::core::BindingId;
use crate::types::copy::CopyRules;
use crate::types::declarations::Declarations;
use crate::types::obligations::Implementor;
use crate::types::open_read::OpenRead;
use crate::types::structs::{StructDefinition, StructTable};
use crate::types::ty::{GenericId, GenericParam, Scheme, Type};

type DeclaringStructs<'a> = BTreeMap<BindingId, &'a StructDefinition>;

pub(in crate::types) struct StructFieldTraits<'a> {
    structs: &'a StructTable,
    reads: OpenRead<'a>,
}

impl<'a> StructFieldTraits<'a> {
    pub(in crate::types) fn new(
        declarations: &'a Declarations,
        generics: &'a FxHashMap<GenericId, GenericParam>,
    ) -> Self {
        Self {
            structs: &declarations.types().structs,
            reads: OpenRead::new(CopyRules::new(declarations, generics)),
        }
    }

    pub(in crate::types) fn of_shared_fields(&self) -> Vec<FieldTrait> {
        (self.declaring_structs().into_iter())
            .filter(|(_, declaring)| declaring.len() > 1)
            .map(|(field, declaring)| {
                FieldTrait::new(Rc::clone(field), self.implementors(field, &declaring))
            })
            .collect()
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

    fn implementors(
        &self,
        field: &str,
        declaring: &DeclaringStructs,
    ) -> Vec<(BindingId, Implementor)> {
        (declaring.iter())
            .filter_map(|(binding, definition)| {
                let read = self.reads.of(definition, field)?.read;
                Some((*binding, Self::implementor(*binding, definition, read)))
            })
            .collect()
    }

    fn implementor(binding: BindingId, definition: &StructDefinition, read: Type) -> Implementor {
        let arguments = definition
            .params
            .iter()
            .map(|param| Type::Generic(param.id))
            .collect();
        Implementor {
            scheme: Scheme {
                lifetimes: Vec::new(),
                params: definition.params.clone(),
                body: Type::Named(binding, arguments),
            },
            argument: Some(read),
        }
    }
}
