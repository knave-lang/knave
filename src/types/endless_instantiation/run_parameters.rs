use crate::types::typed::TypedDefinition;

pub(super) trait RunParameters<'p> {
    fn surely_runs(&mut self, function: &'p TypedDefinition, position: usize) -> bool;
}
