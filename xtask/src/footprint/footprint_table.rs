use super::footprint_row::FootprintRow;
use crate::bench::MarkdownTable;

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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::footprint_measure::FootprintMeasure;

    struct TableFixture;

    impl TableFixture {
        fn with_start_up(milliseconds: f64) -> FootprintTable {
            FootprintTable::new(
                vec![
                    FootprintRow::new(FootprintMeasure::PRIVATE_HEAP, 2.4),
                    FootprintRow::new(FootprintMeasure::START_UP, milliseconds),
                ],
                vec!["vectors"],
            )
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
    fn a_footprint_at_its_target_meets_it() {
        let table = TableFixture::with_start_up(25.0).written();
        assert!(table.contains("| 25.0 ms | 25.0 ms | met |"), "{table}");
    }
}
