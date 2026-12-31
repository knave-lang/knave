use super::display::{TextSpelling, TypeDisplay};
use crate::types::ty::Type;

pub struct SpelledApart<'d> {
    display: TypeDisplay<'d>,
}

impl<'d> SpelledApart<'d> {
    pub fn new(display: TypeDisplay<'d>) -> Self {
        Self { display }
    }

    pub fn pair(&self, first: &Type, second: &Type) -> (String, String) {
        self.described_pair(first, second, |display, shown| display.show(shown))
    }

    pub fn described_pair(
        &self,
        first: &Type,
        second: &Type,
        describe: impl Fn(TypeDisplay<'d>, &Type) -> String,
    ) -> (String, String) {
        let display = self.spelling(&[first, second], &describe);
        (describe(display, first), describe(display, second))
    }

    pub fn spelling(
        &self,
        compared: &[&Type],
        describe: impl Fn(TypeDisplay<'d>, &Type) -> String,
    ) -> TypeDisplay<'d> {
        let one_type: Vec<String> = (compared.iter())
            .map(|shown| describe(self.display, shown))
            .collect();
        if Self::any_alike(&one_type) {
            self.display.with_text(TextSpelling::Representation)
        } else {
            self.display
        }
    }

    fn any_alike(spelled: &[String]) -> bool {
        (spelled.iter().enumerate())
            .any(|(position, shown)| spelled[position + 1..].contains(shown))
    }
}
