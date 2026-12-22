use rustc_hash::FxHashSet;

use super::bound_links::BoundLinks;
use super::fields::FieldOwnerProblems;
use super::missing_annotations::MissingAnnotations;
use super::open_read_facts::OpenedRead;
use super::open_reports::OpenReports;
use super::ty::{Type, TypeVar};
use super::type_variables::TypeVariables;
use super::unifier::Unifier;

pub(super) struct UnsettledReads<'u> {
    variables: TypeVariables<'u>,
    links: BoundLinks,
    opened: Vec<OpenedRead>,
}

impl<'u> UnsettledReads<'u> {
    pub(super) fn new(unifier: &'u Unifier, opened: Vec<OpenedRead>) -> Self {
        Self {
            variables: TypeVariables::new(unifier),
            links: BoundLinks::of(unifier),
            opened,
        }
    }

    pub(super) fn tied_to(&self, vars: Vec<TypeVar>) -> FxHashSet<TypeVar> {
        self.links.reached_from(vars)
    }

    pub(super) fn report(self, missing: MissingAnnotations) -> OpenReports {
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
        let roots = self.variables.free_in(&Type::Var(var));
        if roots.is_empty() { vec![var] } else { roots }
    }
}
