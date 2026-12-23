use std::cell::OnceCell;

use super::literal_flow::LiteralFlow;
use crate::types::open_literals::OpenProgram;

pub(in crate::types) struct LazyLiteralFlow<'a> {
    program: OpenProgram<'a>,
    flow: OnceCell<LiteralFlow<'a>>,
}

impl<'a> LazyLiteralFlow<'a> {
    pub(in crate::types) fn new(program: OpenProgram<'a>) -> Self {
        Self {
            program,
            flow: OnceCell::new(),
        }
    }

    pub(in crate::types) fn get(&self) -> &LiteralFlow<'a> {
        self.flow.get_or_init(|| LiteralFlow::of(self.program))
    }
}
