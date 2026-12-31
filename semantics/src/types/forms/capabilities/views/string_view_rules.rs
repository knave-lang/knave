use crate::types::views::StringViews;

pub(in crate::types) trait StringViewRules {
    fn string_views(&self) -> StringViews<'_>;
}
