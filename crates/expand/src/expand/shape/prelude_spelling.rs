use crate::core::{DefinitionForm, KernelForm};

pub(super) struct PreludeSpelling<'a> {
    definer: &'a str,
    kernel: KernelForm,
}

impl<'a> PreludeSpelling<'a> {
    pub(super) fn new(definer: &'a str, kernel: KernelForm) -> Self {
        Self { definer, kernel }
    }

    pub(super) fn text(&self) -> String {
        let kernel_head = format!("({}", self.kernel.name());
        let body = self
            .kernel
            .shape()
            .strip_prefix(&kernel_head)
            .expect("a kernel shape starts with the kernel form's name");
        if self.names_rust_thing() {
            format!("({}{}", self.definer, Self::with_rust_clause(body))
        } else {
            format!("({}{body}", self.definer)
        }
    }

    fn names_rust_thing(&self) -> bool {
        matches!(
            self.kernel,
            KernelForm::Definition(DefinitionForm::RustType | DefinitionForm::RustTrait)
        )
    }

    fn with_rust_clause(body: &str) -> String {
        let open = body
            .find('"')
            .expect("the shape of a Rust definition holds its string");
        let close = open
            + 1
            + body[open + 1..]
                .find('"')
                .expect("the string of a shape is closed");
        let string = &body[open..=close];
        format!("{}(rust {string}){}", &body[..open], &body[close + 1..])
    }
}
