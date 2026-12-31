use crate::types::program::Definition;

pub(in crate::types) trait ComponentProbes<C> {
    fn probe_unchecked(&mut self, context: &mut C, members: &[&Definition]);

    fn note_checked(&mut self, context: &C, members: &[&Definition]);
}

pub(in crate::types) struct NoProbes;

impl<C> ComponentProbes<C> for NoProbes {
    fn probe_unchecked(&mut self, _context: &mut C, _members: &[&Definition]) {}

    fn note_checked(&mut self, _context: &C, _members: &[&Definition]) {}
}
