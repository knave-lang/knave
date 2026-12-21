use super::Expansion;
use crate::requests::{Handled, NameDefinition};
use crate::views::{NameDefiner, NameResolution, NameResolver};

impl<'s> Handled<Expansion<'s>> for NameResolution {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> NameResolver<'a> {
        NameResolver::new(&expansion.bindings.table)
    }
}

impl<'s> Handled<Expansion<'s>> for NameDefinition<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) {
        NameDefiner::new(
            &mut expansion.bindings.table,
            &mut expansion.reports.problems,
        )
        .define_global(self.0);
    }
}
