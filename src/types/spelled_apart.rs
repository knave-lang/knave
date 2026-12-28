use super::display::{TextSpelling, TypeDisplay};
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
        describe: impl Fn(TypeDisplay<'_>, &Type) -> String,
    ) -> (String, String) {
        let compared = [first, second];
        let display = self.spelling(&compared, &describe);
        (describe(display, first), describe(display, second))
    }

    pub fn spelling<'c>(
        &self,
        compared: &'c [&'c Type],
        describe: impl Fn(TypeDisplay<'c>, &Type) -> String,
    ) -> TypeDisplay<'c>
    where
        'd: 'c,
    {
        let display = self.display.comparing(compared);
        let one_type: Vec<String> = (compared.iter())
            .map(|shown| describe(display, shown))
            .collect();
        if Self::any_alike(&one_type) {
            display.with_text(TextSpelling::Representation)
        } else {
            display
        }
    }

    fn any_alike(spelled: &[String]) -> bool {
        (spelled.iter().enumerate())
            .any(|(position, shown)| spelled[position + 1..].contains(shown))
    }
}
