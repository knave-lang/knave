use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{
    ClauseComparison, ClausePassing, MalformedPlaceholder, ParsedTemplate, PassingAllowance,
    PassingDifference,
};

#[derive(Clone)]
pub struct KnownTemplate {
    position: usize,
    parsed: Rc<ParsedTemplate>,
    text: Rc<str>,
}

impl KnownTemplate {
    pub fn parsed(&self) -> &ParsedTemplate {
        &self.parsed
    }

    pub fn text(&self) -> Rc<str> {
        Rc::clone(&self.text)
    }
}

#[derive(PartialEq, Eq, Hash)]
struct ComparedTemplates {
    template: usize,
    clause: usize,
    allowance: PassingAllowance,
}

#[derive(Default)]
pub struct KnownTemplates {
    templates: FxHashMap<Rc<str>, KnownTemplate>,
    passings: FxHashMap<ComparedTemplates, Result<ClausePassing, PassingDifference>>,
}

impl KnownTemplates {
    pub fn parse(&mut self, text: &str) -> Result<KnownTemplate, MalformedPlaceholder> {
        if let Some(known) = self.templates.get(text) {
            return Ok(known.clone());
        }
        let template = KnownTemplate {
            position: self.templates.len(),
            parsed: Rc::new(ParsedTemplate::parse(text)?),
            text: text.into(),
        };
        self.templates.insert(template.text(), template.clone());
        Ok(template)
    }

    pub fn passing(
        &mut self,
        template: &KnownTemplate,
        clause: &KnownTemplate,
        allowance: PassingAllowance,
    ) -> Result<ClausePassing, PassingDifference> {
        let compared = ComparedTemplates {
            template: template.position,
            clause: clause.position,
            allowance,
        };
        if let Some(known) = self.passings.get(&compared) {
            return known.clone();
        }
        let comparison =
            ClauseComparison::new(template.parsed(), clause.parsed(), &compared.allowance);
        let passing = comparison.passing();
        self.passings.insert(compared, passing.clone());
        passing
    }
}

#[cfg(test)]
mod tests {
    use super::KnownTemplates;
    use crate::core::{
        ArgumentPositions, ClausePassing, PassingAllowance, PassingAspect, PassingDifference,
    };

    #[derive(Default)]
    struct TemplatesFixture {
        known: KnownTemplates,
    }

    impl TemplatesFixture {
        fn passing(
            &mut self,
            [template, clause]: [&str; 2],
            shared_references: &[usize],
        ) -> Result<ClausePassing, PassingDifference> {
            let template = self.known.parse(template).expect("a valid template");
            let clause = self.known.parse(clause).expect("a valid template");
            let shared_references = ArgumentPositions::new(shared_references.to_vec());
            let allowance = PassingAllowance::new(shared_references, ArgumentPositions::default());
            self.known.passing(&template, &clause, allowance)
        }
    }

    #[test]
    fn two_forms_with_the_same_texts_and_different_types_get_their_own_verdicts() {
        let texts = ["{0}.len()", "length({0})"];
        let mut fixture = TemplatesFixture::default();
        for _ in 0..2 {
            assert!(fixture.passing(texts, &[0]).is_ok());
            assert_eq!(
                fixture.passing(texts, &[]).err(),
                Some(PassingDifference::Argument(0, PassingAspect::Receiver))
            );
        }
    }

    #[test]
    fn two_clauses_of_one_template_get_their_own_verdicts() {
        let mut fixture = TemplatesFixture::default();
        assert!(fixture.passing(["f({0})", "g({0})"], &[]).is_ok());
        assert_eq!(
            fixture.passing(["f({0})", "g()"], &[]).err(),
            Some(PassingDifference::Argument(0, PassingAspect::Use))
        );
    }

    #[test]
    fn a_text_is_parsed_once() {
        let mut known = KnownTemplates::default();
        let first = known.parse("[{0}]").expect("a valid template");
        let second = known.parse("[{0}]").expect("a valid template");
        assert!(std::ptr::eq(first.parsed(), second.parsed()));
    }

    #[test]
    fn a_malformed_text_is_malformed_each_time() {
        let mut known = KnownTemplates::default();
        assert!(known.parse("{0").is_err());
        assert!(known.parse("{0").is_err());
    }
}
