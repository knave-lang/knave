use super::definition_table::DefinitionTable;
use super::program_definitions::ProgramDefinitions;
use super::typed::TypedDefinition;
use crate::core::BindingId;

pub trait DefinitionLookup<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition>;
}

impl<'p> DefinitionLookup<'p> for DefinitionTable<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        DefinitionTable::definition(self, binding)
    }
}

impl<'p> DefinitionLookup<'p> for ProgramDefinitions<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.find(binding)
    }
}

#[cfg(test)]
mod tests {
    use super::DefinitionLookup;
    use crate::core::BindingId;
    use crate::types::program_definitions::ProgramDefinitions;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct LookupFixture;

    impl LookupFixture {
        fn found_by<'p>(
            lookup: &impl DefinitionLookup<'p>,
            binding: BindingId,
        ) -> Option<BindingId> {
            lookup.definition(binding).map(|found| found.binding)
        }
    }

    #[test]
    fn a_program_looks_up_its_definitions() {
        let typed = TypedProgramFixture::new("(def limit 1) (defn main () (println limit))");
        let limit = typed.definition("limit").binding;
        let definitions = ProgramDefinitions::new(typed.program());
        assert_eq!(LookupFixture::found_by(&definitions, limit), Some(limit));
    }
}
