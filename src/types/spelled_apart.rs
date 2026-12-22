use super::display::{TypeDisplay, TypeSpelling};
use super::ty::Type;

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
        let representation = self.display.with_spelling(TypeSpelling::Representation);
        let with_kinds = (self.display).with_spelling(TypeSpelling::RepresentationAndClosureKind);
        [self.display, representation]
            .into_iter()
            .find(|display| !Self::any_alike(*display, compared, &describe))
            .unwrap_or(with_kinds)
    }

    fn any_alike(
        display: TypeDisplay<'d>,
        compared: &[&Type],
        describe: &impl Fn(TypeDisplay<'d>, &Type) -> String,
    ) -> bool {
        let spelled: Vec<String> = (compared.iter())
            .map(|shown| describe(display, shown))
            .collect();
        (spelled.iter().enumerate())
            .any(|(position, shown)| spelled[position + 1..].contains(shown))
    }
}
