use super::macro_call::MacroCall;

#[derive(Clone)]
pub(in crate::emit::template::text) struct OpenDelimiter<'a> {
    called_after: Option<&'a str>,
    arguments: usize,
    texts: Vec<TextArgument<'a>>,
}

#[derive(Clone, Copy)]
struct TextArgument<'a> {
    position: usize,
    text: &'a str,
}

impl<'a> OpenDelimiter<'a> {
    pub(super) fn new(called_after: Option<&'a str>) -> Self {
        Self {
            called_after,
            arguments: 0,
            texts: Vec::new(),
        }
    }

    pub(super) fn count_argument(&mut self) {
        self.arguments += 1;
    }

    pub(super) fn hold_text(&mut self, text: &'a str) {
        self.texts.push(TextArgument {
            position: self.arguments,
            text,
        });
    }

    pub fn callee(&self) -> Option<&'a str> {
        MacroCall::ending(self.called_after?).map(|call| call.name())
    }

    pub fn passed_arguments(&self) -> usize {
        self.arguments
    }

    pub fn text_at(&self, argument: usize) -> Option<&'a str> {
        self.texts
            .iter()
            .find(|held| held.position == argument)
            .map(|held| held.text)
    }
}
