use crate::finding_signature::FindingSignature;
use crate::known_classes::KnownClasses;
use crate::verdict::Rejection;

#[derive(Clone, Debug)]
pub struct Citation {
    judgement: &'static str,
    rejections: Vec<Rejection>,
}

impl Citation {
    pub fn new(judgement: &'static str, rejections: Vec<Rejection>) -> Self {
        Self {
            judgement,
            rejections,
        }
    }

    pub fn summary(&self) -> String {
        if self.rejections.is_empty() {
            return self.judgement.to_string();
        }
        let cited: Vec<String> = self.rejections.iter().map(Rejection::to_string).collect();
        format!("{}: {}", self.judgement, cited.join(", "))
    }

    pub fn signature(&self, oracle: &'static str) -> FindingSignature {
        FindingSignature::new(
            oracle,
            self.rejections.iter().map(Rejection::place).collect(),
        )
    }

    pub fn is_explained_by(&self, classes: &KnownClasses) -> bool {
        !self.rejections.is_empty()
            && (self.rejections.iter()).all(|rejection| classes.know(rejection.code.as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use super::Citation;
    use crate::known_classes::KnownClasses;

    #[test]
    fn a_citation_of_no_rejection_states_its_judgement_and_no_class_explains_it() {
        let citation = Citation::new("the two runs end differently", Vec::new());
        assert_eq!(citation.summary(), "the two runs end differently");
        assert!(!citation.is_explained_by(&KnownClasses::BEFORE_THE_LOAN_RULE));
    }
}
