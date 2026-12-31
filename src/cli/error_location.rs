use crate::diagnostic::{Diagnostic, Label, LabelMark};
use crate::source::{SourceId, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleLoader {
    pub file: String,
    pub input: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Entered,
    Buffered(Span),
}

#[derive(Clone)]
pub enum EnteredPlace {
    File(String),
    Forms(Vec<Span>),
}

#[derive(Clone)]
pub struct InputLocator {
    buffered: Vec<Span>,
    entered: EnteredPlace,
    loaders: Vec<ModuleLoader>,
}

impl InputLocator {
    pub fn new(buffered: Vec<Span>, entered: EnteredPlace, loaders: Vec<ModuleLoader>) -> Self {
        Self {
            buffered,
            entered,
            loaders,
        }
    }

    pub fn locate(
        &self,
        diagnostic: &Diagnostic,
        file_of: impl Fn(SourceId) -> String,
    ) -> Location {
        let is_entered = |place: Span| match &self.entered {
            EnteredPlace::File(name) => file_of(place.source()) == *name,
            EnteredPlace::Forms(forms) => forms.iter().any(|form| form.contains(place)),
        };
        if Self::involves(diagnostic, is_entered) {
            return Location::Entered;
        }
        let primary = diagnostic.primary().span();
        Self::outermost_call(diagnostic)
            .and_then(|call| self.buffered_holding(call.span()))
            .or_else(|| self.buffered_holding(primary))
            .or_else(|| {
                self.loader_of(&file_of(primary.source()))
                    .filter(|input| !is_entered(*input))
            })
            .map_or(Location::Entered, Location::Buffered)
    }

    pub fn place_of(diagnostic: &Diagnostic) -> Span {
        Self::outermost_call(diagnostic)
            .unwrap_or(diagnostic.primary())
            .span()
    }

    fn involves(diagnostic: &Diagnostic, is_entered: impl Fn(Span) -> bool) -> bool {
        is_entered(diagnostic.primary().span())
            || Self::calls(diagnostic).any(|call| is_entered(call.span()))
    }

    fn outermost_call(diagnostic: &Diagnostic) -> Option<&Label> {
        Self::calls(diagnostic).last()
    }

    fn calls(diagnostic: &Diagnostic) -> impl Iterator<Item = &Label> {
        diagnostic
            .labels()
            .filter(|label| label.marks(LabelMark::MacroCall))
    }

    fn buffered_holding(&self, place: Span) -> Option<Span> {
        self.buffered
            .iter()
            .copied()
            .find(|input| input.contains(place))
    }

    fn loader_of(&self, file: &str) -> Option<Span> {
        self.loaders
            .iter()
            .find(|loader| loader.file == file)
            .map(|loader| loader.input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::DiagnosticCode;
    use crate::expand::ExpandProblems;
    struct LocationFixture;

    impl LocationFixture {
        const EARLIER: usize = 1;
        const LATER: usize = 2;
        const ENTERED: usize = 3;
        const MODULE: usize = 4;
        const PRELUDE: usize = 5;
        const ENTERED_AGAIN: usize = 6;
        const MODULE_FILE: &str = "shapes.knv";

        fn source(index: usize) -> SourceId {
            SourceId::new(index)
        }

        fn span(index: usize) -> Span {
            Span::new(Self::source(index), 0..1)
        }

        fn file_of(source: SourceId) -> String {
            match source.index() {
                Self::MODULE => Self::MODULE_FILE.to_string(),
                Self::ENTERED_AGAIN => Self::file_of(Self::source(Self::ENTERED)),
                index => format!("<source {index}>"),
            }
        }

        fn locator(loader: usize) -> InputLocator {
            InputLocator::new(
                vec![Self::span(Self::EARLIER), Self::span(Self::LATER)],
                EnteredPlace::File(Self::file_of(Self::source(Self::ENTERED))),
                vec![ModuleLoader {
                    file: Self::MODULE_FILE.to_string(),
                    input: Self::span(loader),
                }],
            )
        }

        fn error_at(index: usize) -> Diagnostic {
            Diagnostic::error(
                DiagnosticCode::UNBOUND_NAME,
                "an error",
                Label::new(Self::span(index), "here"),
            )
        }

        fn called_from(error: Diagnostic, index: usize) -> Diagnostic {
            error.with_label(ExpandProblems::macro_call(Self::span(index)))
        }

        fn locate(diagnostic: &Diagnostic) -> Location {
            Self::locator(Self::LATER).locate(diagnostic, Self::file_of)
        }

        fn buffered(index: usize) -> Location {
            Location::Buffered(Self::span(index))
        }
    }

    #[test]
    fn an_error_whose_primary_label_lies_in_the_entered_input_is_its_own() {
        let error = LocationFixture::called_from(
            LocationFixture::error_at(LocationFixture::ENTERED),
            LocationFixture::EARLIER,
        );
        assert_eq!(LocationFixture::locate(&error), Location::Entered);
    }

    #[test]
    fn an_error_called_from_the_entered_input_is_its_own() {
        let error = LocationFixture::called_from(
            LocationFixture::error_at(LocationFixture::EARLIER),
            LocationFixture::ENTERED,
        );
        assert_eq!(LocationFixture::locate(&error), Location::Entered);
    }

    #[test]
    fn the_entered_input_is_known_by_its_name_in_another_source() {
        let error = LocationFixture::called_from(
            LocationFixture::error_at(LocationFixture::EARLIER),
            LocationFixture::ENTERED_AGAIN,
        );
        assert_eq!(LocationFixture::locate(&error), Location::Entered);
    }

    #[test]
    fn an_error_lies_at_the_input_of_its_outermost_macro_call() {
        let inner = LocationFixture::called_from(
            LocationFixture::error_at(LocationFixture::EARLIER),
            LocationFixture::EARLIER,
        );
        let error = LocationFixture::called_from(inner, LocationFixture::LATER);
        assert_eq!(
            LocationFixture::locate(&error),
            LocationFixture::buffered(LocationFixture::LATER)
        );
    }

    #[test]
    fn a_macro_call_outside_every_input_leaves_the_primary_label_to_decide() {
        let error = LocationFixture::called_from(
            LocationFixture::error_at(LocationFixture::EARLIER),
            LocationFixture::PRELUDE,
        );
        assert_eq!(
            LocationFixture::locate(&error),
            LocationFixture::buffered(LocationFixture::EARLIER)
        );
    }

    #[test]
    fn an_error_lies_at_the_input_of_its_primary_label() {
        let error = LocationFixture::error_at(LocationFixture::EARLIER).with_label(Label::new(
            LocationFixture::span(LocationFixture::ENTERED),
            "first",
        ));
        assert_eq!(
            LocationFixture::locate(&error),
            LocationFixture::buffered(LocationFixture::EARLIER)
        );
    }

    #[test]
    fn an_error_in_a_module_file_lies_at_the_input_that_loaded_it() {
        let error = LocationFixture::error_at(LocationFixture::MODULE);
        assert_eq!(
            LocationFixture::locate(&error),
            LocationFixture::buffered(LocationFixture::LATER)
        );
    }

    #[test]
    fn an_error_in_a_module_the_entered_input_loaded_is_its_own() {
        let error = LocationFixture::error_at(LocationFixture::MODULE);
        let location = LocationFixture::locator(LocationFixture::ENTERED)
            .locate(&error, LocationFixture::file_of);
        assert_eq!(location, Location::Entered);
    }

    #[test]
    fn an_error_located_at_no_input_is_the_entered_inputs() {
        let error = LocationFixture::error_at(LocationFixture::PRELUDE);
        assert_eq!(LocationFixture::locate(&error), Location::Entered);
    }

    #[test]
    fn an_error_inside_the_entered_forms_of_a_buffered_input_is_their_own() {
        let form = Span::new(LocationFixture::source(LocationFixture::EARLIER), 4..8);
        let locator = InputLocator::new(
            vec![Span::new(form.source(), 0..20)],
            EnteredPlace::Forms(vec![form]),
            Vec::new(),
        );
        let error_at = |place| {
            let error = Diagnostic::error(
                DiagnosticCode::UNBOUND_NAME,
                "an error",
                Label::new(Span::new(form.source(), place), "here"),
            );
            locator.locate(&error, LocationFixture::file_of)
        };
        assert_eq!(error_at(5..6), Location::Entered);
        assert_eq!(
            error_at(10..11),
            Location::Buffered(Span::new(form.source(), 0..20))
        );
    }
}
