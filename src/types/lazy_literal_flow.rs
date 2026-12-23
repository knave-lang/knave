use std::cell::OnceCell;

use super::literal_flow::LiteralFlow;
use super::open_program::OpenProgram;

pub(super) struct LazyLiteralFlow<'a> {
    program: OpenProgram<'a>,
    flow: OnceCell<LiteralFlow<'a>>,
}

impl<'a> LazyLiteralFlow<'a> {
    pub(super) fn new(program: OpenProgram<'a>) -> Self {
        Self {
            program,
            flow: OnceCell::new(),
        }
    }

    pub(super) fn get(&self) -> &LiteralFlow<'a> {
        self.flow.get_or_init(|| LiteralFlow::of(self.program))
    }
}
