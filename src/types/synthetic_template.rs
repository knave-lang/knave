use super::template_read::TemplateRead;
use super::template_ties::TemplateTies;
use crate::core::{Conversion, RustTemplate};

pub struct SyntheticTemplate {
    text: &'static str,
    lifetime: &'static [usize],
    held: &'static [usize],
    read: TemplateRead,
}

impl SyntheticTemplate {
    pub const ITERATE: Self = Self::borrowing("{&0}.iter()", TemplateRead::EachItem);
    pub const ITERATE_COPIED: Self =
        Self::borrowing("{&0}.iter().copied()", TemplateRead::EachItemCopied);
    pub const COPY_OUT_OF_OPTION: Self = Self {
        text: "{0}.copied()",
        lifetime: &[],
        held: &[0],
        read: TemplateRead::ItemOfAnOption,
    };
    pub const LOOK_UP: Self = Self::borrowing("{&0}.get({1})", TemplateRead::LastArgument);
    pub const SLICE_LOOK_UP: Self =
        Self::borrowing("{&0}.get({index? 1})", TemplateRead::LastArgument);
    pub const KEYS: Self = Self::borrowing("{&0}.keys()", TemplateRead::EachKey);
    pub const VALUES: Self = Self::borrowing("{&0}.values()", TemplateRead::LastArgument);
    pub const PUSH: Self = Self::untied("{0}.push({1})");
    pub const PUSH_TEXT: Self = Self::untied("{0}.push_str({1})");
    pub const SET_AT_KEY: Self = Self::untied("*{0}.get_mut({1}).unwrap() = {2}");
    pub const ASSIGN: Self = Self::untied("*{0} = {1}");
    pub const MAP_UPDATE: Self = Self {
        text: "@map-update",
        lifetime: &[],
        held: &[0, 1],
        read: TemplateRead::WholeMap,
    };

    pub const ALL: [&'static Self; 10] = [
        &Self::ITERATE,
        &Self::ITERATE_COPIED,
        &Self::COPY_OUT_OF_OPTION,
        &Self::LOOK_UP,
        &Self::SLICE_LOOK_UP,
        &Self::KEYS,
        &Self::VALUES,
        &Self::PUSH,
        &Self::PUSH_TEXT,
        &Self::MAP_UPDATE,
    ];

    const fn borrowing(text: &'static str, read: TemplateRead) -> Self {
        Self {
            text,
            lifetime: &[0],
            held: &[],
            read,
        }
    }

    const fn untied(text: &'static str) -> Self {
        Self {
            text,
            lifetime: &[],
            held: &[],
            read: TemplateRead::Nothing,
        }
    }

    pub fn set_at(depth: usize) -> String {
        let indexes: String = (1..=depth)
            .map(|index| format!("[{}]", Conversion::Index.placeholder(index)))
            .collect();
        format!("{{0}}{indexes} = {{{}}}", depth + 1)
    }

    pub fn builds(template: &RustTemplate) -> bool {
        let text = &*template.template;
        !template.has_written_type()
            && (Self::named(text).is_some() || text == Self::set_at(text.matches('[').count()))
    }

    pub fn stores_item(template: &RustTemplate) -> bool {
        !template.has_written_type() && *template.template == *Self::PUSH.text
    }

    pub fn named(text: &str) -> Option<&'static Self> {
        Self::ALL
            .into_iter()
            .find(|template| template.is_written_as(text))
    }

    pub fn is_written_as(&self, text: &str) -> bool {
        self.text == text
    }

    pub fn text(&self) -> &'static str {
        self.text
    }

    pub fn read(&self) -> TemplateRead {
        self.read
    }

    pub fn ties(&self) -> TemplateTies {
        TemplateTies::new(self.lifetime, self.held)
    }
}
