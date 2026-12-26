use crate::backend_verdicts::BackendVerdicts;
use crate::citation::Citation;
use crate::finding::Finding;
use crate::needless_type_probe::NeedlessTypeProbe;
use crate::oracle::Oracle;

pub struct WithheldNeedlessType;

impl WithheldNeedlessType {
    pub const NAME: &str = "WithheldNeedlessType";
}

impl Oracle for WithheldNeedlessType {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn judge(&self, verdicts: &BackendVerdicts) -> Option<Finding> {
        let withheld = verdicts.of(NeedlessTypeProbe::NAME)?.rejections();
        if withheld.is_empty() {
            return None;
        }
        Some(Finding::of(
            Self::NAME,
            verdicts,
            Citation::new(
                "the probe refuses a declaration that a whole trial removes",
                withheld.to_vec(),
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::WithheldNeedlessType;
    use crate::checker::Checker;
    use crate::needless_type_probe::NeedlessTypeProbe;
    use crate::oracle::Oracle;
    use crate::oracle_fixture::OracleFixture;
    use crate::verdict::Verdict;

    #[test]
    fn finds_a_declaration_that_only_a_whole_trial_removes() {
        let verdicts = OracleFixture::verdicts([
            (Checker::NAME, Verdict::Accepted),
            (
                NeedlessTypeProbe::NAME,
                OracleFixture::rejected_by_knave("L0809"),
            ),
        ]);
        let finding = WithheldNeedlessType.judge(&verdicts).expect("a finding");
        assert_eq!(
            finding.summary(),
            "the probe refuses a declaration that a whole trial removes: L0809 in `main`"
        );
    }

    #[test]
    fn finds_nothing_when_the_lint_cannot_run() {
        let verdicts = OracleFixture::verdicts([
            (Checker::NAME, OracleFixture::rejected_by_knave("L0518")),
            (
                NeedlessTypeProbe::NAME,
                Verdict::Unsupported("unchecked".to_string()),
            ),
        ]);
        assert!(WithheldNeedlessType.judge(&verdicts).is_none());
    }
}
