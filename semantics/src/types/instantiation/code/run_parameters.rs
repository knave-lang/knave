use crate::types::typed::TypedDefinition;

pub(in crate::types::instantiation) trait RunParameters<'p> {
    fn surely_runs(&mut self, function: &'p TypedDefinition, position: usize) -> bool;
}
