use super::binding_symbols::BindingSymbols;
use super::bound_names::BoundNames;
use super::core_forms::CoreForms;
use super::placed_binders::PlacedBinders;
use super::read_back_definition::ReadBackDefinition;
use crate::core::CoreModule;
use crate::scope::ScopeSupply;

pub struct ReadBack<'p> {
    binders: PlacedBinders<'p>,
    symbols: BindingSymbols<'p>,
}

impl<'p> ReadBack<'p> {
    pub fn new(binders: PlacedBinders<'p>, supply: &'p mut ScopeSupply) -> Self {
        Self {
            binders,
            symbols: BindingSymbols::new(supply),
        }
    }

    pub fn definitions<'m>(
        &mut self,
        modules: impl Iterator<Item = &'m CoreModule>,
    ) -> Vec<ReadBackDefinition> {
        let mut forms = CoreForms::new(self.binders, &mut self.symbols);
        modules
            .flat_map(|module| module.definitions())
            .map(|(binding, value)| forms.definition(binding, value))
            .collect()
    }

    pub fn into_names(self) -> BoundNames {
        self.symbols.into_names()
    }
}
