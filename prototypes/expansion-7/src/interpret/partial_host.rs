use super::{ExpansionCallbacks, GlobalValues, Host, Lent, Warnings};
use crate::syntax::{Diagnostic, Form};

pub struct PartialHost {
    offers_globals: bool,
}

impl PartialHost {
    pub fn offering_nothing() -> Self {
        Self {
            offers_globals: false,
        }
    }

    pub fn offering_its_groups() -> Self {
        Self {
            offers_globals: true,
        }
    }
}

impl GlobalValues for PartialHost {
    fn global_value(&mut self, _name: &str) -> Result<Form, Diagnostic> {
        Ok(Form::Number(1))
    }
}

impl Host for PartialHost {}

impl Lent<PartialHost> for dyn GlobalValues {
    fn lend<T>(
        host: &mut PartialHost,
        use_group: impl FnOnce(&mut Self::Facet<'_>) -> T,
    ) -> Option<T> {
        host.offers_globals.then(|| use_group(host))
    }
}

impl Lent<PartialHost> for dyn ExpansionCallbacks {}

impl Lent<PartialHost> for dyn Warnings {}

#[cfg(test)]
mod tests {
    use super::PartialHost;
    use crate::interpret::{Interpreter, MacroCode};
    use crate::syntax::{Diagnostic, Form};

    struct PartialHostFixture;

    impl PartialHostFixture {
        fn read(mut host: PartialHost) -> Result<Form, Diagnostic> {
            Interpreter::new(&mut host).run(&MacroCode::GlobalValue("limit".to_string()))
        }
    }

    #[test]
    fn a_host_lends_a_group_it_offers_at_run_time() {
        assert_eq!(
            PartialHostFixture::read(PartialHost::offering_its_groups()),
            Ok(Form::Number(1))
        );
    }

    #[test]
    fn a_host_refuses_a_group_it_does_not_offer_at_run_time() {
        assert!(PartialHostFixture::read(PartialHost::offering_nothing()).is_err());
    }
}
