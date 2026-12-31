pub struct EmittedRust<'text> {
    text: &'text str,
}

impl<'text> EmittedRust<'text> {
    const RUNTIME_START: &'static str = "\nmod rt {";

    pub fn new(text: &'text str) -> Self {
        Self { text }
    }

    pub fn program(&self) -> &'text str {
        let (program, _runtime) = self
            .text
            .split_once(Self::RUNTIME_START)
            .expect("the runtime follows the program");
        program
    }
}
