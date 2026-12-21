use crate::interpret::{ExpansionCallbacks, GlobalValues, Host, Lent, Warnings};
use crate::syntax::Diagnostic;

#[derive(Default)]
pub struct RuleHost {
    warnings: Vec<Diagnostic>,
}

impl RuleHost {
    pub fn into_warnings(self) -> Vec<Diagnostic> {
        self.warnings
    }
}

impl Warnings for RuleHost {
    fn report_warning(&mut self, warning: Diagnostic) {
        self.warnings.push(warning);
    }
}

impl Host for RuleHost {}

impl Lent<RuleHost> for dyn Warnings {
    fn lend<T>(
        host: &mut RuleHost,
        use_group: impl FnOnce(&mut Self::Facet<'_>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl Lent<RuleHost> for dyn GlobalValues {}

impl Lent<RuleHost> for dyn ExpansionCallbacks {}

#[cfg(test)]
mod tests {
    use super::RuleHost;
    use crate::interpret::{HostDispatch, Interpreter, MacroCode};
    use crate::syntax::{Diagnostic, Form};

    struct RuleHostFixture;

    impl RuleHostFixture {
        fn run(host: &mut RuleHost, code: MacroCode) -> Result<Form, Diagnostic> {
            Interpreter::new(host).run(&code)
        }

        fn run_lent(host: &mut dyn HostDispatch, code: MacroCode) -> Result<Form, Diagnostic> {
            Interpreter::new(host).run(&code)
        }
    }

    #[test]
    fn a_rule_reports_a_warning_through_the_group_it_is_granted() {
        let mut host = RuleHost::default();
        let warn = MacroCode::Warn("careful".to_string(), Form::Number(1));
        assert_eq!(RuleHostFixture::run(&mut host, warn), Ok(Form::Number(1)));
        assert_eq!(
            host.into_warnings(),
            vec![Diagnostic("careful".to_string())]
        );
    }

    #[test]
    fn a_refused_group_names_the_built_in() {
        let mut host = RuleHost::default();
        let expand = MacroCode::ExpandCall(Form::symbol("anything"));
        let refusal = RuleHostFixture::run(&mut host, expand).unwrap_err();
        assert_eq!(
            refusal,
            Diagnostic("the host offers no group for `expand-call`".to_string())
        );
    }

    #[test]
    fn a_dynamic_host_runs_the_same_dispatch() {
        let mut host = RuleHost::default();
        let read = MacroCode::GlobalValue("limit".to_string());
        let refusal = RuleHostFixture::run_lent(&mut host, read).unwrap_err();
        assert_eq!(
            refusal,
            Diagnostic("the host offers no global values".to_string())
        );
    }
}
