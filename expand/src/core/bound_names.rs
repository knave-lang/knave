use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct BoundNames<'t> {
    names: Vec<(&'t str, BTreeSet<usize>)>,
}

impl<'t> BoundNames<'t> {
    pub fn bind(&mut self, name: &'t str, reads: BTreeSet<usize>) {
        self.names.push((name, reads));
    }

    pub fn assign(&mut self, name: &str, reads: BTreeSet<usize>) {
        let bound = self
            .names
            .iter_mut()
            .rev()
            .find(|(bound, _)| *bound == name);
        if let Some((_, known)) = bound {
            known.extend(reads);
        }
    }

    pub fn reads_of(&self, name: &str) -> BTreeSet<usize> {
        let bound = self.names.iter().rev().find(|(bound, _)| *bound == name);
        bound.map(|(_, reads)| reads.clone()).unwrap_or_default()
    }

    pub fn count(&self) -> usize {
        self.names.len()
    }

    pub fn forget_after(&mut self, count: usize) {
        self.names.truncate(count);
    }
}
