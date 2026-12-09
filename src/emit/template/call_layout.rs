use std::rc::Rc;

use super::argument_layout::ArgumentLayout;

#[derive(Clone, Default)]
pub struct TemplateCallLayout {
    texts: Rc<[ArgumentLayout]>,
}

impl TemplateCallLayout {
    const CALLEE_CHILDREN: usize = 1;

    pub fn new(texts: Rc<[ArgumentLayout]>) -> Self {
        Self { texts }
    }

    pub fn binds_arguments(&self) -> bool {
        self.texts.iter().any(ArgumentLayout::binds_arguments)
    }

    pub fn defers_child(&self, child: usize) -> bool {
        child
            .checked_sub(Self::CALLEE_CHILDREN)
            .is_some_and(|argument| {
                self.texts
                    .iter()
                    .any(|text| text.deferred().contains(&argument))
            })
    }
}
