use super::place_read::PlaceRead;
use super::text::refusals::text_holder::TextHolder;

pub enum LentTextOrigin<'n> {
    Macro,
    Inside(TextHolder),
    BehindAReference,
    Call,
    User(Option<PlaceRead<'n>>),
}
