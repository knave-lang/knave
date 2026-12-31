use crate::reader::Form;

pub(in crate::expand) enum WrittenUse {
    BodyItem(Form),
    Expression(Form),
}

impl WrittenUse {
    pub(in crate::expand) fn form(&self) -> &Form {
        match self {
            Self::BodyItem(form) | Self::Expression(form) => form,
        }
    }
}
