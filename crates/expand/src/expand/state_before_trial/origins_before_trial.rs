use crate::expand::macro_origins::MacroOrigins;
use crate::expand::own_call_origins::OwnCallOrigins;
use crate::expand::own_introductions::OwnIntroductions;

pub(super) struct OriginsBeforeTrial {
    calls: OwnCallOrigins,
    introduced: OwnIntroductions,
}

impl OriginsBeforeTrial {
    pub(super) fn of(origins: &MacroOrigins) -> Self {
        Self {
            calls: origins.calls.own().clone(),
            introduced: origins.introduced.own().clone(),
        }
    }

    pub(super) fn restore(self, origins: &mut MacroOrigins) {
        origins.calls.replace_own(self.calls);
        origins.introduced.replace_own(self.introduced);
    }
}

#[cfg(test)]
mod tests {
    use super::OriginsBeforeTrial;
    use crate::expand::macro_call_lookup::MacroCallLookup;
    use crate::expand::macro_origins::MacroOrigins;
    use crate::expand::origins_fixture::OriginsFixture;

    struct TrialFixture;

    impl TrialFixture {
        const NAME: &str = "helper";

        fn origins_after_a_trial() -> MacroOrigins {
            let mut origins = MacroOrigins::default();
            let before = OriginsBeforeTrial::of(&origins);
            let call_site = OriginsFixture::call_site();
            let origin = OriginsFixture::origin("tried", call_site);
            origins.calls.record(call_site, origin);
            origins.introduced.record(call_site, Self::NAME, call_site);
            before.restore(&mut origins);
            origins
        }
    }

    #[test]
    fn a_call_of_the_trial_leaves_no_origin() {
        let origins = TrialFixture::origins_after_a_trial();
        let found = origins.calls.introducing_macro(OriginsFixture::call_site());
        assert!(found.is_none());
    }

    #[test]
    fn a_name_that_the_trial_introduced_is_forgotten() {
        let origins = TrialFixture::origins_after_a_trial();
        let call_site = OriginsFixture::call_site();
        assert_eq!(origins.introduced.at(call_site, TrialFixture::NAME), None);
    }
}
