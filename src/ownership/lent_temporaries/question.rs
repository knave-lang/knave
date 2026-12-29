use super::drop_scope::ScopeKey;
use super::followed_read::FollowedRead;
use super::passed::Passed;
use super::stored_views::StoredViews;
use super::text_references::TextReferences;

#[derive(PartialEq, Eq, Hash)]
pub(super) struct Question {
    pub read: FollowedRead,
    pub asked_in_a_call: Option<(ScopeKey, Passed)>,
    pub views: StoredViews,
    pub text: TextReferences,
}
