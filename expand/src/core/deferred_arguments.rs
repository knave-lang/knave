use std::rc::Rc;

use super::RustTemplate;
use super::deferred_placeholders::DeferredPlaceholders;
use super::piece::Piece;
use super::template::ParsedTemplate;

#[derive(Clone, Default)]
pub struct DeferredArguments {
    positions: Rc<[usize]>,
}

impl DeferredArguments {
    pub fn of(template: &RustTemplate) -> Self {
        let parsed: Vec<ParsedTemplate> = template
            .texts()
            .filter(|text| DeferredPlaceholders::may_be_in(text))
            .filter_map(|text| ParsedTemplate::parse(text).ok())
            .collect();
        Self::of_pieces(parsed.iter().map(ParsedTemplate::pieces))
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
    fn an_argument_that_a_text_repeats_in_a_loop_is_deferred() {
        for text in [
            "while {0} {{ {1}; }}",
            "for item in {0} {{ {1}; }}",
            "loop {{ {0}; {1}; }}",
        ] {
            let template = DeferralFixture::template(text, &[]);
            assert!(DeferredArguments::of(&template).defers(1), "{text}");
        }
    }

    #[test]
    fn an_argument_that_every_text_runs_once_is_not_deferred() {
        let template = DeferralFixture::template("{0} + {1}", &["{0}.map(|x| {1})"]);
        assert!(!DeferredArguments::of(&template).defers(0));
    }
}
