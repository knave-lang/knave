use super::footprint_row::FootprintRow;
use super::known_miss::KnownMiss;
use crate::bench::MarkdownTable;
use crate::failure::TaskFailure;
use crate::listed_problem::ListedProblem;

pub struct FootprintTable {
    rows: Vec<FootprintRow>,
    refused_programs: Vec<&'static str>,
}

impl FootprintTable {
    const HEADER: [&'static str; 5] = ["Measure", "Measured", "Footprint", "Target", "Result"];

    pub fn new(rows: Vec<FootprintRow>, refused_programs: Vec<&'static str>) -> Self {
        Self {
            rows,
            refused_programs,
        }
    }

    pub fn written(&self) -> String {
        let mut table = MarkdownTable::new(&Self::HEADER);
        self.rows.iter().for_each(|row| table.push(row.cells()));
        format!("{table}{}", self.refusals())
    }

    fn refusals(&self) -> String {
        self.refused_programs
            .iter()
            .map(|program| {
                format!(
                    "\nThe work ratio leaves out `{program}`, which the interpreter does not run yet.\n"
                )
            })
            .collect()
    }

    pub fn check(&self, known: &[KnownMiss]) -> Result<String, TaskFailure> {
        let problems: Vec<String> = [self.new_misses(known), self.met_entries(known)]
            .into_iter()
            .flatten()
            .collect();
        match problems.is_empty() {
            true => Ok(format!(
                "Every target is met except the {} known misses.\n",
                known.len()
            )),
            false => Err(TaskFailure::new(problems.join("\n\n"))),
        }
    }

    fn new_misses(&self, known: &[KnownMiss]) -> Option<String> {
        let unknown = self
            .misses()
            .filter(|row| !known.iter().any(|known| known.covers(row)));
        ListedProblem::of(
            "These footprints exceed their targets, and `KnownMiss::ALL` does not list them. \
             Only the project owner approves a new entry:",
            unknown,
        )
    }

    fn met_entries(&self, known: &[KnownMiss]) -> Option<String> {
        let met = known
            .iter()
            .filter(|known| !self.misses().any(|row| known.covers(row)));
        ListedProblem::of(
            "These footprints meet their targets. Remove their entries from `KnownMiss::ALL`:",
            met,
        )
    }

    fn misses(&self) -> impl Iterator<Item = &FootprintRow> {
        self.rows.iter().filter(|row| !row.meets_target())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::footprint_measure::FootprintMeasure;

    struct TableFixture;

    impl TableFixture {
        const KNOWN: [KnownMiss; 1] = [KnownMiss::new(FootprintMeasure::START_UP, "rm-0000")];

        fn with_start_up(milliseconds: f64) -> FootprintTable {
            FootprintTable::new(
                vec![
                    FootprintRow::new(FootprintMeasure::PRIVATE_HEAP, 2.4),
                    FootprintRow::new(FootprintMeasure::START_UP, milliseconds),
                ],
                vec!["vectors"],
            )
        }

        fn failure(milliseconds: f64, known: &[KnownMiss]) -> String {
            Self::with_start_up(milliseconds)
                .check(known)
                .unwrap_err()
                .to_string()
        }
    }

    #[test]
    fn writes_each_row_with_its_target_and_result() {
        assert_eq!(
            TableFixture::with_start_up(270.0).written(),
            "| Measure | Measured | Footprint | Target | Result |\n\
             | --- | --- | ---: | ---: | ---: |\n\
             | private heap of `check` on `warehouse` | alone | 2.4 MB | 4.0 MB | met |\n\
             | CPU of `interpret` on `hello` | alone | 270.0 ms | 25.0 ms | missed |\n\
             \n\
             The work ratio leaves out `vectors`, which the interpreter does not run yet.\n"
        );
    }

    #[test]
    fn footprints_up_to_their_targets_pass() {
        assert_eq!(
            TableFixture::with_start_up(25.0).check(&[]).unwrap(),
            "Every target is met except the 0 known misses.\n"
        );
    }

    #[test]
    fn an_unlisted_miss_fails_by_name() {
        assert_eq!(
            TableFixture::failure(25.1, &[]),
            "These footprints exceed their targets, and `KnownMiss::ALL` does not list them. \
             Only the project owner approves a new entry:\n\
             - CPU of `interpret` on `hello`: 25.1 ms, over the target of 25.0 ms"
        );
    }

    #[test]
    fn a_listed_miss_passes() {
        let checked = TableFixture::with_start_up(270.0).check(&TableFixture::KNOWN);
        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn a_listed_footprint_that_meets_its_target_fails_until_its_entry_goes() {
        assert_eq!(
            TableFixture::failure(4.1, &TableFixture::KNOWN),
            "These footprints meet their targets. Remove their entries from `KnownMiss::ALL`:\n\
             - CPU of `interpret` on `hello`, listed for rm-0000"
        );
    }

    #[test]
    fn an_entry_covers_no_other_measure() {
        let known = [KnownMiss::new(FootprintMeasure::PRIVATE_HEAP, "rm-0000")];
        let failure = TableFixture::failure(270.0, &known);
        assert!(failure.contains("- CPU of `interpret`"), "{failure}");
        assert!(failure.contains("- private heap"), "{failure}");
    }
}
