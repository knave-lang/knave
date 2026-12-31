use rustc_hash::FxHashMap;

use super::passed_struct::PassedStruct;
use crate::types::fields::{FieldReader, FieldReaders};
use crate::types::function_uses::StructPassage;
use crate::types::pinning::{GivenType, GivenTypes, InstantiationReport};
use crate::types::schemes::MentionedGenerics;
use crate::types::ty::{GenericId, SchemeMatch, Type};
use crate::types::typed::TypedProgram;

pub(in crate::types::fields::settlement) struct PassageSources<'p> {
    typed: &'p TypedProgram,
    given: GivenTypes<'p>,
    readers: FxHashMap<GenericId, Vec<FieldReader>>,
    holders: FxHashMap<GenericId, Vec<GenericId>>,
}

impl<'p> PassageSources<'p> {
    pub(in crate::types::fields::settlement) fn new(
        typed: &'p TypedProgram,
        report: &'p InstantiationReport,
    ) -> Self {
        let mut sources = Self {
            typed,
            given: GivenTypes::new(report),
            readers: FxHashMap::default(),
            holders: FxHashMap::default(),
        };
        sources.index_readers();
        sources
    }

    fn index_readers(&mut self) {
        for reader in FieldReaders::of(self.typed) {
            for read in MentionedGenerics::of(&reader.read).into_ids() {
                self.holders.entry(read).or_default().push(reader.owner);
            }
            self.readers.entry(reader.owner).or_default().push(reader);
        }
    }

    pub(in crate::types::fields::settlement) fn passages_to(
        &self,
        parameter: GenericId,
    ) -> Vec<(GivenType, StructPassage)> {
        self.given.passages_to(parameter)
    }

    pub(in crate::types::fields::settlement) fn holders_of(
        &self,
        parameter: GenericId,
    ) -> impl Iterator<Item = GenericId> {
        (self.holders.get(&parameter).into_iter().flatten()).copied()
    }

    pub(in crate::types::fields::settlement) fn read_from(
        &self,
        parameter: GenericId,
        holder: &PassedStruct,
    ) -> Vec<(GenericId, GivenType)> {
        let readers = self.readers.get(&parameter).into_iter().flatten();
        readers
            .filter_map(|reader| self.read_by(reader, holder))
            .flatten()
            .map(|(read, given)| (read, holder.passing_on(&given)))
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
