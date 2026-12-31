use rustc_hash::FxHashSet;

use super::missing_annotations::MissingAnnotations;
use super::open_reports::OpenReports;
use crate::types::bounds::BoundLinks;
use crate::types::fields::{FieldOwnerProblems, OpenedRead};
use crate::types::ty::TypeVar;
use crate::types::unification::TypeVariables;

pub(in crate::types) struct UnsettledReads<'u> {
    variables: TypeVariables<'u>,
    links: &'u BoundLinks,
    opened: Vec<OpenedRead>,
}

impl<'u> UnsettledReads<'u> {
    pub(in crate::types) fn new(
        variables: TypeVariables<'u>,
        links: &'u BoundLinks,
        opened: Vec<OpenedRead>,
    ) -> Self {
        Self {
            variables,
            links,
            opened,
        }
    }

    pub(in crate::types) fn report(self, missing: MissingAnnotations) -> OpenReports {
        let missing_roots = missing.roots(|var| self.roots(var));
        let mut reported = FxHashSet::default();
        let mut ambiguous = OpenReports::default();
        for opened in &self.opened {
            let roots = self.read_roots(opened);
            if roots.iter().any(|root| missing_roots.contains(root))
                && reported.insert(opened.owner)
            {
                let label = &opened.label;
                let problem = FieldOwnerProblems::ambiguous(&label.name, label.span);
                ambiguous.push(self.links.reads_of(&roots), problem);
                reported.extend(roots);
            }
        }
        let unfixed = missing.one_per_variable(
            reported,
            |var| self.roots(var),
            |vars| self.links.reads_of(vars),
        );
        ambiguous.followed_by(unfixed)
    }

    fn read_roots(&self, opened: &OpenedRead) -> Vec<TypeVar> {
        let mut roots = self.roots(opened.owner);
        roots.extend(self.variables.free_in(&opened.read));
        roots
    }

    fn roots(&self, var: TypeVar) -> Vec<TypeVar> {
        let roots = self.variables.open_roots(var);
        if roots.is_empty() { vec![var] } else { roots }
    }
}
