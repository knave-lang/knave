use rustc_hash::FxHashSet;

use super::TypingSession;
use crate::core::BindingId;
use crate::types::access::ReportAccess;
use crate::types::reports::RecursiveTryWarning;
use crate::types::reports::Reports;

impl ReportAccess for TypingSession<'_> {
    fn reports(&self) -> &Reports {
        self.reports
    }

    fn reports_mut(&mut self) -> &mut Reports {
        self.reports
    }

    fn recursive_try_warning(&mut self) -> (RecursiveTryWarning<'_>, &mut FxHashSet<BindingId>) {
        let prelude = &self.collected.checking_facts.prelude_definitions;
        let group = self.schemes.order.recursive_group();
        let warning = RecursiveTryWarning::new(group, self.bindings, prelude);
        (warning, &mut self.reports.reported_unknown_try_groups)
    }
}
