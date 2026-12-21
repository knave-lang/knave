use super::fitting_row::FittingRow;
use super::implementor_listing::ImplementorListing;
use super::open_item_search::OpenItemSearch;
use crate::diagnostic::Diagnostic;
use crate::types::TextSpelling;
use crate::types::explanation_sources::ExplanationSources;
use crate::types::generalized_parameters::GeneralizedParameters;
use crate::types::open_item_problems::OpenItemProblems;
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedBinder;
use crate::types::unifier::{Obligation, Unifier};

pub(in crate::types) struct OpenItemExplanation<'a> {
    unifier: &'a Unifier,
    sources: ExplanationSources<'a>,
}

impl<'a> OpenItemExplanation<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier, sources: ExplanationSources<'a>) -> Self {
        Self { unifier, sources }
    }

    pub(in crate::types) fn explain(
        &self,
        obligation: &Obligation,
        parameters: &GeneralizedParameters<'_>,
    ) -> Option<Diagnostic> {
        let subject = self.unifier.resolve(&obligation.implementor);
        if subject.has_vars() {
            return None;
        }
        let open = OpenItemSearch::new(self.unifier).variable(&obligation.bound)?;
        let parameter = parameters.holding(open, self.unifier)?;
        let bound = self.resolved(&obligation.bound);
        let table = &self.sources.declarations.traits().table;
        let rows = table.rows(bound.binding).fitting_rows(&bound, &subject);
        let shown_subject = self.show(&subject);
        let problems = OpenItemProblems {
            trait_name: self.sources.bindings.get(bound.binding).name(),
            subject: &shown_subject,
            subject_span: obligation.site.span,
            parameter: self.name(parameter),
            parameter_span: parameter.span,
        };
        match rows.as_slice() {
            [] => {
                Some(problems.no_row(&ImplementorListing::new(&self.sources).list(bound.binding)))
            }
            [_] => None,
            several => Some(self.several_rows(&problems, several)),
        }
    }

    fn several_rows(&self, problems: &OpenItemProblems<'_>, rows: &[FittingRow]) -> Diagnostic {
        let listing = ImplementorListing::new(&self.sources);
        let shown_rows: Vec<String> = (rows.iter())
            .map(|row| listing.show_implementor(&row.implementor))
            .collect();
        let items: Vec<String> = (rows.iter())
            .map(|row| self.show(&self.unifier.resolve(&row.argument)))
            .collect();
        problems.several_rows(&shown_rows, &items)
    }

    fn resolved(&self, bound: &Bound) -> Bound {
        Bound {
            argument: (bound.argument.as_ref()).map(|argument| self.unifier.resolve(argument)),
            ..bound.clone()
        }
    }

    fn show(&self, value: &Type) -> String {
        (self.sources.display)
            .with_text(TextSpelling::Representation)
            .show(value)
    }

    fn name(&self, parameter: &TypedBinder) -> &'a str {
        self.sources.bindings.get(parameter.binding).name()
    }
}
