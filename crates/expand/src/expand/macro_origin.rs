use std::rc::Rc;

use crate::source::Span;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct MacroOrigin {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub defined: Span,
    pub call_site: Span,
    pub through_prelude: bool,
    pub only_through_prelude: bool,
    pub in_project: bool,
}

impl MacroOrigin {
    pub fn join(&mut self, other: &Self) {
        self.through_prelude |= other.through_prelude;
        self.only_through_prelude &= other.only_through_prelude;
    }
}

#[cfg(test)]
mod tests {
    use super::MacroOrigin;
    use crate::expand::origins_fixture::OriginsFixture;

    struct JoinFixture;

    impl JoinFixture {
        fn of_the_prelude() -> MacroOrigin {
            MacroOrigin {
                through_prelude: true,
                only_through_prelude: true,
                ..Self::of_the_program()
            }
        }

        fn of_the_program() -> MacroOrigin {
            OriginsFixture::origin("outer", OriginsFixture::call_site())
        }

        fn joined(mut first: MacroOrigin, second: &MacroOrigin) -> MacroOrigin {
            first.join(second);
            first
        }
    }

    #[test]
    fn a_prelude_macro_joined_by_a_program_macro_is_not_only_through_the_prelude() {
        let joined = JoinFixture::joined(
            JoinFixture::of_the_prelude(),
            &JoinFixture::of_the_program(),
        );
        assert!(joined.through_prelude);
        assert!(!joined.only_through_prelude);
    }

    #[test]
    fn a_program_macro_joined_by_a_prelude_macro_is_not_only_through_the_prelude() {
        let joined = JoinFixture::joined(
            JoinFixture::of_the_program(),
            &JoinFixture::of_the_prelude(),
        );
        assert!(joined.through_prelude);
        assert!(!joined.only_through_prelude);
    }

    #[test]
    fn two_prelude_macros_joined_are_only_through_the_prelude() {
        let joined = JoinFixture::joined(
            JoinFixture::of_the_prelude(),
            &JoinFixture::of_the_prelude(),
        );
        assert!(joined.only_through_prelude);
    }
}
