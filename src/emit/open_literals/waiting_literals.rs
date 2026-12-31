use crate::emit::untyped::LiteralContext;

#[derive(Clone, Copy, Default)]
pub(super) struct WaitingLiterals {
    on_an_enclosing_call: usize,
    on_the_function: usize,
}

impl WaitingLiterals {
    pub(super) fn add(&mut self, context: LiteralContext) {
        match context {
            LiteralContext::Awaited => self.on_an_enclosing_call += 1,
            LiteralContext::Presumed => self.on_the_function += 1,
            LiteralContext::Known | LiteralContext::Unknown => {}
        }
    }

    pub(super) fn leave_to_the_function(&mut self, literals: usize) {
        self.on_an_enclosing_call -= literals;
        self.on_the_function += literals;
    }

    pub(super) fn settle(&mut self, literals: usize) {
        self.on_an_enclosing_call -= literals;
    }

    pub(super) fn on_an_enclosing_call_since(&self, earlier: Self) -> usize {
        self.on_an_enclosing_call - earlier.on_an_enclosing_call
    }

    pub(super) fn need_the_function(&self) -> bool {
        self.on_the_function > 0
    }
}
