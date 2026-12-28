use super::Diagnostic;
use super::message_texts::MessageTexts;
use super::placed_name::PlacedName;

pub struct FinishedMessage(Diagnostic);

impl FinishedMessage {
    pub fn of(diagnostic: &Diagnostic) -> Self {
        let mut finished = diagnostic.clone();
        let mut texts = finished.report.texts_mut();
        let written: Vec<String> = texts.iter().map(|text| (**text).clone()).collect();
        let printed: Vec<PlacedName> = (written.iter())
            .flat_map(|text| Self::placed_names(text))
            .collect();
        for (text, written) in texts.iter_mut().zip(&written) {
            **text = Self::spelled(written, &printed);
        }
        Self(finished)
    }

    pub fn into_diagnostic(self) -> Diagnostic {
        self.0
    }

    fn placed_names(text: &str) -> impl Iterator<Item = PlacedName<'_>> {
        (text.split(PlacedName::OPENING_NONCHARACTER).skip(1))
            .filter_map(|opened| PlacedName::leading(opened).map(|(placed, _)| placed))
    }

    fn spelled(written: &str, printed: &[PlacedName]) -> String {
        let mut pieces = written.split(PlacedName::OPENING_NONCHARACTER);
        let unplaced = pieces.next().unwrap_or_default().to_string();
        pieces.fold(unplaced, |spelled, opened| {
            match PlacedName::leading(opened) {
                Some((placed, rest)) => spelled + &Self::name(placed, printed) + rest,
                None => spelled + opened,
            }
        })
    }

    fn name(placed: PlacedName, printed: &[PlacedName]) -> String {
        if (printed.iter()).any(|other| placed.is_namesake_of(other)) {
            placed.with_module()
        } else {
            placed.bare().to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FinishedMessage;
    use crate::core::ModulePath;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Help, Label, PlacedName, Suggestion};
    use crate::source::{SourceId, Span};

    struct MessageFixture;

    impl MessageFixture {
        fn placed(module: &str, name: &str) -> String {
            PlacedName::new(&ModulePath::new(module), name).to_string()
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..4)
        }

        fn error(title: String) -> Diagnostic {
            Diagnostic::error(
                DiagnosticCode::MISMATCHED_TYPES,
                title,
                Label::new(Self::span(), "here"),
            )
        }

        fn finished_title(title: String) -> String {
            let finished = FinishedMessage::of(&Self::error(title)).into_diagnostic();
            finished.title().to_string()
        }
    }

    #[test]
    fn a_name_that_no_other_type_shares_stays_bare() {
        let (town, point) = (
            MessageFixture::placed("map", "town"),
            MessageFixture::placed("screen", "point"),
        );
        let title = format!("expected `(ref {town})`, found `{point}` or `{point}`");
        assert_eq!(
            MessageFixture::finished_title(title),
            "expected `(ref town)`, found `point` or `point`"
        );
    }

    #[test]
    fn a_name_shared_between_any_two_texts_carries_its_module_in_each() {
        let map = MessageFixture::placed("map", "point");
        let screen = MessageFixture::placed("screen", "point");
        let label = |name: &str| Label::new(MessageFixture::span(), name);
        let suggestion = Suggestion::new(MessageFixture::span(), map.clone());
        let error = MessageFixture::error(map.clone())
            .with_label(label(&screen))
            .with_note(map.clone())
            .with_help(Help::new(screen).with_suggestion(suggestion));

        let diagnostic = FinishedMessage::of(&error).into_diagnostic();

        let labels: Vec<&str> = diagnostic.labels().map(Label::message).collect();
        let help = &diagnostic.helps()[0];
        let edits = help
            .suggestion()
            .expect("the help suggests an edit")
            .edits();
        assert_eq!(diagnostic.title(), "map/point");
        assert_eq!(labels, ["here", "screen/point"]);
        assert_eq!(diagnostic.notes(), ["map/point"]);
        assert_eq!(help.message(), "screen/point");
        assert_eq!(edits[0].replacement(), "map/point");
    }

    #[test]
    fn a_text_that_ends_inside_a_name_keeps_what_follows() {
        let title = format!("a{}b", PlacedName::OPENING_NONCHARACTER);
        assert_eq!(MessageFixture::finished_title(title), "ab");
    }
}
