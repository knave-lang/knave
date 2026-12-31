use rustc_hash::FxHashMap;

use super::fitting_row::FittingRow;
use super::implementor_listing::ImplementorListing;
use super::open_item_search::OpenItemSearch;
use crate::diagnostic::Diagnostic;
use crate::types::TextSpelling;
use crate::types::explanation_sources::ExplanationSources;
use crate::types::generalized_parameters::GeneralizedParameters;
use crate::types::obligations::Obligation;
use crate::types::open_item_site::OpenItemSite;
use crate::types::pasted_type::PastedType;
use crate::types::problems::OpenItemProblems;
use crate::types::traits::TraitRows;
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::type_paster::TypePaster;
use crate::types::typed::TypedBinder;
use crate::types::unifier::Unifier;

pub(in crate::types) struct OpenItemExplanation<'a> {
    unifier: &'a Unifier,
    sources: ExplanationSources<'a>,
}

struct OpenItem<'m> {
    variable: TypeVar,
    parameter: &'m TypedBinder,
    subject: Type,
    bound: Bound,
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
        let item = self.open_item(obligation, parameters)?;
        let trait_rows = self.trait_rows(&item.bound);
        let rows = trait_rows.fitting_rows(&item.bound, &item.subject);
        let shown_subject = self.show(&item.subject);
        let problems = OpenItemProblems::new(OpenItemSite {
            trait_name: self.sources.bindings.get(item.bound.binding).name(),
            subject: &shown_subject,
            subject_span: obligation.site.span,
            parameter: self.sources.bindings.get(item.parameter.binding).name(),
            parameter_span: item.parameter.span,
        });
        match rows.as_slice() {
            [] if !trait_rows.fits_subject(&item.subject) => Some(self.no_row(&problems, &item)),
            [] | [_] => None,
            several => Some(self.several_rows(&problems, &item, several)),
        }
    }

    fn open_item<'m>(
        &self,
        obligation: &Obligation,
        parameters: &GeneralizedParameters<'m>,
    ) -> Option<OpenItem<'m>> {
        let subject = self.unifier.substitution().resolve(&obligation.implementor);
        if subject.has_vars() {
            return None;
        }
        let variable = OpenItemSearch::new(self.unifier).variable(&obligation.bound)?;
        Some(OpenItem {
            variable,
            parameter: parameters.holding(variable, self.unifier)?,
            subject,
            bound: self.unifier.substitution().resolve_bound(&obligation.bound),
        })
    }

    fn no_row(&self, problems: &OpenItemProblems<'_>, item: &OpenItem<'_>) -> Diagnostic {
        let listing = ImplementorListing::new(&self.sources);
        problems.no_row(&listing.list(item.bound.binding))
    }

    fn several_rows(
        &self,
        problems: &OpenItemProblems<'_>,
        item: &OpenItem<'_>,
        rows: &[FittingRow<'_>],
    ) -> Diagnostic {
        let listing = ImplementorListing::new(&self.sources);
        let shown_rows: Vec<String> = (rows.iter())
            .map(|row| listing.show_implementor(row.implementor))
            .collect();
        let parameter_types: Vec<PastedType> = (rows.iter())
            .filter_map(|row| self.parameter_type(item, row))
            .collect();
        problems.several_rows(&shown_rows, &parameter_types)
    }

    fn parameter_type(&self, item: &OpenItem<'_>, row: &FittingRow<'_>) -> Option<PastedType> {
        let argument = item.bound.argument.as_ref()?;
        let row_argument = self.unifier.substitution().resolve(&row.argument);
        let part = Self::part_at(item.variable, argument, &row_argument)?;
        let replacement = FxHashMap::from_iter([(item.variable, part)]);
        let parameter = self.unifier.substitution().resolve(&item.parameter.ty);
        Some(TypePaster::paste_as_code(
            &self.sources.display,
            &parameter.substitute_vars(&replacement),
        ))
    }

    fn part_at(variable: TypeVar, open: &Type, known: &Type) -> Option<Type> {
        if *open == Type::Var(variable) {
            return Some(known.clone());
        }
        if !open.shares_head_with(known) {
            return None;
        }
        (open.parts().into_iter().zip(known.parts()))
            .find_map(|(open_part, known_part)| Self::part_at(variable, open_part, known_part))
    }

    fn trait_rows(&self, bound: &Bound) -> TraitRows<'a> {
        self.sources.declarations.traits().table.rows(bound.binding)
    }

    fn show(&self, value: &Type) -> String {
        (self.sources.display)
            .with_text(TextSpelling::Representation)
            .show(value)
    }
}
