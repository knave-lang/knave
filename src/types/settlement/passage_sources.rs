use rustc_hash::FxHashMap;

use super::passed_struct::PassedStruct;
use crate::core::BindingId;
use crate::types::fields::{FieldReader, FieldReaders};
use crate::types::function_uses::StructPassage;
use crate::types::generalization::MentionedGenerics;
use crate::types::pinning::InstantiationReport;
use crate::types::scheme_match::SchemeMatch;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;
use crate::types::unborrowed::Unborrowed;

pub(super) struct PassageSources<'p> {
    typed: &'p TypedProgram,
    report: &'p InstantiationReport,
    definitions: FxHashMap<GenericId, Vec<BindingId>>,
    readers: FxHashMap<GenericId, Vec<FieldReader>>,
    holders: FxHashMap<GenericId, Vec<GenericId>>,
}

impl<'p> PassageSources<'p> {
    pub(super) fn new(typed: &'p TypedProgram, report: &'p InstantiationReport) -> Self {
        let mut sources = Self {
            typed,
            report,
            definitions: FxHashMap::default(),
            readers: FxHashMap::default(),
            holders: FxHashMap::default(),
        };
        sources.index_definitions();
        sources.index_readers();
        sources
    }

    fn index_definitions(&mut self) {
        for (binding, uses) in self.report.uses().iter() {
            for parameter in uses.target().params() {
                let definitions = self.definitions.entry(*parameter).or_default();
                definitions.push(binding);
            }
        }
    }

    fn index_readers(&mut self) {
        for reader in FieldReaders::of(self.typed) {
            for read in MentionedGenerics::of(&reader.read).into_ids() {
                self.holders.entry(read).or_default().push(reader.owner);
            }
            self.readers.entry(reader.owner).or_default().push(reader);
        }
    }

    pub(super) fn given_to(&self, parameter: GenericId) -> Vec<(Type, StructPassage)> {
        let to_impl = self.report.impl_arguments().passed_to(parameter);
        let mut given = to_impl.to_vec();
        for binding in self.definitions.get(&parameter).into_iter().flatten() {
            for used in self.report.uses().passed(*binding, parameter) {
                let passed_by = used.passage();
                given.extend(used.passed.map(|passed| (passed, passed_by)));
            }
        }
        given
    }

    pub(super) fn callers_giving_to_impl(
        &self,
        parameter: GenericId,
    ) -> impl Iterator<Item = GenericId> {
        let given = self.report.impl_arguments().given_to(parameter).iter();
        given.filter_map(|given| match Unborrowed::of(given) {
            Type::Generic(caller) => Some(*caller),
            _ => None,
        })
    }

    pub(super) fn holders_of(&self, parameter: GenericId) -> impl Iterator<Item = GenericId> {
        (self.holders.get(&parameter).into_iter().flatten()).copied()
    }

    pub(super) fn read_from(
        &self,
        parameter: GenericId,
        holder: &PassedStruct,
    ) -> Vec<(GenericId, Type)> {
        let readers = self.readers.get(&parameter).into_iter().flatten();
        readers
            .filter_map(|reader| self.read_by(reader, holder))
            .flatten()
            .collect()
    }

    fn read_by(
        &self,
        reader: &FieldReader,
        holder: &PassedStruct,
    ) -> Option<FxHashMap<GenericId, Type>> {
        let declaration = self.typed.declarations.types().structs.get(holder.owner)?;
        let declared = declaration.instantiated_field(&reader.field, &holder.arguments)?;
        let mut bound = FxHashMap::default();
        SchemeMatch::bind(&reader.read, &declared, &mut bound);
        Some(bound)
    }
}
