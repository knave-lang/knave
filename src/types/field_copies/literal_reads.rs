use rustc_hash::{FxHashMap, FxHashSet};

use super::surveyed_reader::SurveyedReader;
use crate::core::PrimitiveType;
use crate::types::scheme_match::SchemeMatch;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

pub(super) struct LiteralReads<'p> {
    program: &'p TypedProgram,
}

impl<'p> LiteralReads<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn differ(&self, found: &SurveyedReader) -> bool {
        let mut numbers: FxHashMap<GenericId, FxHashSet<PrimitiveType>> = FxHashMap::default();
        for read in found.known_reads() {
            for (literal, number) in self.numbers_of(&found.reader.read, &read.read) {
                numbers.entry(literal).or_default().insert(number);
            }
        }
        numbers.values().any(|numbers| numbers.len() > 1)
    }

    fn numbers_of(&self, open: &Type, read: &Type) -> Vec<(GenericId, PrimitiveType)> {
        let mut bound = FxHashMap::default();
        SchemeMatch::bind(open, read, &mut bound);
        (bound.into_iter())
            .filter_map(|(generic, passed)| Some((generic, self.number(generic, &passed)?)))
            .collect()
    }

    fn number(&self, generic: GenericId, passed: &Type) -> Option<PrimitiveType> {
        let literal = self.program.literal_generics.get(&generic)?;
        match passed {
            Type::Primitive(primitive) if literal.accepts(*primitive) => Some(*primitive),
            _ => None,
        }
    }
}
