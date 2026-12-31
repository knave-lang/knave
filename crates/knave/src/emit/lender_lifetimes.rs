use std::cell::OnceCell;
use std::rc::Rc;

use super::fresh_lifetimes::FreshLifetimes;

pub(super) struct LenderLifetimes {
    fresh: Rc<FreshLifetimes>,
    function_lifetime: Option<String>,
    shared: OnceCell<String>,
}

impl LenderLifetimes {
    pub(super) fn new(fresh: Rc<FreshLifetimes>, function_lifetime: Option<String>) -> Self {
        Self {
            fresh,
            function_lifetime,
            shared: OnceCell::new(),
        }
    }

    pub(super) fn shared(&self) -> String {
        let shared = self
            .shared
            .get_or_init(|| (self.function_lifetime.clone()).unwrap_or_else(|| self.fresh.issue()));
        shared.clone()
    }

    pub(super) fn own(&self) -> String {
        self.fresh.issue()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{FreshLifetimes, LenderLifetimes};

    struct LifetimesFixture;

    impl LifetimesFixture {
        const FUNCTION_LIFETIME: &str = "'a";

        fn of(function_lifetime: Option<&str>) -> LenderLifetimes {
            let reserved = function_lifetime.into_iter().map(str::to_string).collect();
            LenderLifetimes::new(
                Rc::new(FreshLifetimes::new(reserved)),
                function_lifetime.map(str::to_string),
            )
        }
    }

    #[test]
    fn lenders_of_one_lifetime_take_the_function_lifetime_when_it_has_one() {
        let lifetimes = LifetimesFixture::of(Some(LifetimesFixture::FUNCTION_LIFETIME));
        assert_eq!(lifetimes.shared(), LifetimesFixture::FUNCTION_LIFETIME);
        assert_eq!(lifetimes.shared(), LifetimesFixture::FUNCTION_LIFETIME);
    }

    #[test]
    fn lenders_of_one_lifetime_share_a_fresh_lifetime_without_a_function_lifetime() {
        let lifetimes = LifetimesFixture::of(None);
        let shared = lifetimes.shared();
        assert_eq!(lifetimes.shared(), shared);
        assert_ne!(lifetimes.own(), shared);
    }
}
