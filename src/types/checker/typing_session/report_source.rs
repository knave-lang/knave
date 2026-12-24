use rustc_hash::FxHashSet;

use super::TypingSession;
use crate::core::BindingId;
use crate::types::recursive_try_warning::RecursiveTryWarning;
use crate::types::reports::Reports;
use crate::types::sources::ReportSource;

impl ReportSource for TypingSession<'_> {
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
