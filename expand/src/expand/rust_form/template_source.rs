use super::template_author::TemplateAuthor;
use super::template_origin::TemplateOrigin;
use crate::core::TextSource;
use crate::expand::Expander;
use crate::reader::Form;

pub(in crate::expand) struct TemplateSource<'e, 'x> {
    origin: TemplateOrigin<'e, 'x>,
    author: TemplateAuthor<'e, 'x>,
}

impl<'e, 'x> TemplateSource<'e, 'x> {
    pub(in crate::expand) fn new(expander: &'e Expander<'x>) -> Self {
        Self {
            origin: TemplateOrigin::new(expander),
            author: TemplateAuthor::new(expander),
        }
    }

    pub(in crate::expand) fn at_head(&self, head: &Form) -> TextSource {
        TextSource {
            origin: self.origin.at_head(head),
            author: self.author.at_head(head),
        }
    }

    pub(in crate::expand) fn in_module(&self) -> TextSource {
        TextSource {
            origin: self.origin.in_module(),
            author: self.author.in_module(),
        }
    }
}
