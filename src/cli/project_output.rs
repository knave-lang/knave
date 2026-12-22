use std::rc::Rc;

use super::distinct_output::DistinctOutput;
use super::separated_batches::SeparatedBatches;
use super::task_catalog::TaskCatalog;
use super::terminal::Terminal;
use super::user_label_output::UserLabelOutput;

pub struct ProjectOutput;

impl ProjectOutput {
    pub fn reroute(terminal: &mut Terminal) {
        let separated = SeparatedBatches::new(terminal.diagnostic_output());
        let distinct = DistinctOutput::new(Rc::new(separated));
        let labeled =
            UserLabelOutput::new(Rc::new(distinct), TaskCatalog::GENERATED_SOURCES.to_vec());
        terminal.configure(|settings| settings.rerouted_to(Rc::new(labeled)));
    }
}
