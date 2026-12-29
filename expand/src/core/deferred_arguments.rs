use std::rc::Rc;

use super::RustTemplate;
use super::deferred_placeholders::DeferredPlaceholders;
use super::piece::Piece;
use super::placeholder_order::PlaceholderOrder;
use super::template::ParsedTemplate;

#[derive(Clone, Default)]
pub struct DeferredArguments {
    positions: Rc<[usize]>,
}

impl DeferredArguments {
    pub fn of(template: &RustTemplate) -> Self {
        let parsed: Vec<ParsedTemplate> = template
            .texts()
            .filter_map(|text| ParsedTemplate::parse(text).ok())
            .filter(|parsed| !Self::binds_arguments(parsed))
            .collect();
        Self::of_pieces(parsed.iter().map(ParsedTemplate::pieces))
    }

    fn binds_arguments(template: &ParsedTemplate) -> bool {
        let writes_through_an_argument = template
            .placeholders()
            .any(|argument| template.dereferences(argument));
        PlaceholderOrder::of(template).repeats_or_reorders_arguments()
            && !writes_through_an_argument
    }

    pub fn of_pieces<'t>(texts: impl IntoIterator<Item = &'t [Piece]>) -> Self {
        let mut positions: Vec<usize> = texts
            .into_iter()
            .flat_map(DeferredPlaceholders::of)
            .collect();
        positions.sort_unstable();
        positions.dedup();
        Self {
            positions: positions.into(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn defers(&self, position: usize) -> bool {
        self.positions.binary_search(&position).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::DeferredArguments;
    use crate::core::{
        ClausePassing, RustClause, RustTemplate, TextOrigin, TypeExpr, TypeExprKind,
    };
    use crate::source::{SourceId, Span};

    struct DeferralFixture;

    impl DeferralFixture {
        fn template(text: &str, clause_texts: &[&str]) -> RustTemplate {
            RustTemplate {
                template: text.into(),
                type_expr: Self::hole(),
                clauses: clause_texts
                    .iter()
                    .map(|clause| RustClause {
                        target: Self::hole(),
                        template: (*clause).into(),
                        passing: ClausePassing::default(),
                    })
                    .collect(),
                lent: None,
                native: None,
                origin: TextOrigin::Written,
            }
        }

        fn hole() -> TypeExpr {
            TypeExpr::new(TypeExprKind::Hole, Span::new(SourceId::new(0), 0..0))
        }
    }

    #[test]
    fn an_argument_that_a_clause_runs_in_a_closure_is_deferred() {
        let template = DeferralFixture::template("{0} + {1}", &["{0}.map(|x| {1})"]);
        assert!(DeferredArguments::of(&template).defers(1));
    }

    #[test]
    fn an_argument_that_the_template_binds_first_is_not_deferred() {
        let template = DeferralFixture::template("{0}.map(|x| pick({1}, {1}))", &[]);
        assert!(!DeferredArguments::of(&template).defers(1));
    }

    #[test]
    fn a_template_that_writes_through_an_argument_binds_none() {
        let template = DeferralFixture::template("loop {{ *{0} = pick({1}, {1}); }}", &[]);
        assert!(DeferredArguments::of(&template).defers(1));
    }

    #[test]
    fn an_argument_that_every_text_runs_once_is_not_deferred() {
        let template = DeferralFixture::template("{0} + {1}", &["{0}.map(|x| {1})"]);
        assert!(!DeferredArguments::of(&template).defers(0));
    }
}
