use crate::diagnostic::{Diagnostic, DiagnosticCode, Help, Label};
use crate::ownership::text::refusals::text_holder::TextHolder;
use crate::source::Span;

pub struct MismatchedElement {
    pub span: Span,
    pub parameter: String,
    pub views: Option<Span>,
    pub holder: TextHolder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextLayers {
    View,
    ReferenceToAView,
}

pub struct LayeredElement {
    pub span: Span,
    pub parameter: Option<String>,
    pub held: TextLayers,
    pub wanted: TextLayers,
}

pub struct ElementTextProblems;

impl ElementTextProblems {
    pub fn owned_beside_views(element: &MismatchedElement) -> Diagnostic {
        Self::beside_views(
            element,
            (DiagnosticCode::OWNED_ELEMENTS_BESIDE_VIEWS, "owned text"),
        )
    }

    pub fn lent_beside_views(element: &MismatchedElement) -> Diagnostic {
        Self::beside_views(
            element,
            (
                DiagnosticCode::LENT_TEXT_INSIDE_VALUE,
                "references to owned text",
            ),
        )
    }

    pub fn at_another_layer(element: &LayeredElement) -> Diagnostic {
        let held = Self::layers(element.held);
        let wanted = Self::layers(element.wanted);
        let parameter = (element.parameter.as_ref())
            .map_or_else(|| "this call".to_string(), |name| format!("`{name}`"));
        Diagnostic::error(
            DiagnosticCode::LENT_TEXT_INSIDE_VALUE,
            format!("this value holds {held}, but {parameter} holds {wanted}"),
            Label::new(element.span, format!("this holds {held}")),
        )
        .with_help(Help::new(format!("build it from {wanted}")))
    }

    fn layers(layers: TextLayers) -> &'static str {
        match layers {
            TextLayers::View => "views of text",
            TextLayers::ReferenceToAView => "references to views of text",
        }
    }

    fn beside_views(
        element: &MismatchedElement,
        (code, held): (DiagnosticCode, &str),
    ) -> Diagnostic {
        let parameter = &element.parameter;
        let diagnostic = Diagnostic::error(
            code,
            format!("this value holds {held}, but `{parameter}` holds views of text"),
            Label::new(element.span, format!("this holds {held}")),
        );
        (element.views.into_iter())
            .map(|views| Label::new(views, format!("`{parameter}` holds views because of this")))
            .fold(diagnostic, Diagnostic::with_label)
            .with_help(Self::views_help(element))
    }

    fn views_help(element: &MismatchedElement) -> Help {
        if element.holder != TextHolder::Vector {
            return Help::new("build it from views of the text".to_string());
        }
        let vector = format!(
            "build it from views of the text, as `(collect (map (iter {}) (fn (n) n)))` does for a vector",
            Help::QUOTED_FORM
        );
        Help::quoting(vector, element.span)
    }
}
