use crate::core::BindingId;
use crate::emit::entry_point::EntryPoint;
use crate::types::TypedProgram;

pub struct ItemOrder<'p> {
    program: &'p TypedProgram,
    entry: &'p EntryPoint,
}

impl<'p> ItemOrder<'p> {
    pub fn new(program: &'p TypedProgram, entry: &'p EntryPoint) -> Self {
        Self { program, entry }
    }

    pub fn of(&self, reached: &[BindingId]) -> Vec<BindingId> {
        let (introduced, written): (Vec<BindingId>, Vec<BindingId>) = (reached.iter().copied())
            .filter(|binding| !self.entry.is(*binding))
            .filter(|binding| !self.program.synthetic_bindings.contains(binding))
            .partition(|binding| self.program.bindings.origins().of(*binding).is_introduced());
        let copies = self.program.ownership.field_copies.placed();
        let (copied, constructors): (Vec<BindingId>, Vec<BindingId>) =
            (introduced.into_iter()).partition(|binding| copies.rust_name(*binding).is_some());
        (self.entry.function().into_iter())
            .chain(written)
            .chain(constructors)
            .chain(copied)
            .collect()
    }
}
