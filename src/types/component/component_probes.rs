use crate::types::graph::Definition;

pub(in crate::types) trait ComponentProbes<C> {
    fn before(&mut self, context: &mut C, members: &[&Definition]);

    fn after(&mut self, context: &C, members: &[&Definition]);
}

pub(in crate::types) struct NoProbes;

impl<C> ComponentProbes<C> for NoProbes {
    fn before(&mut self, _context: &mut C, _members: &[&Definition]) {}

    fn after(&mut self, _context: &C, _members: &[&Definition]) {}
}
