use crate::types::string_views::StringViews;

pub(in crate::types) trait StringViewRules {
    fn string_views(&self) -> StringViews<'_>;
}
