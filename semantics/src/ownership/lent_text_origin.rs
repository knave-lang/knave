use super::place_read::PlaceRead;

pub enum LentTextOrigin<'n> {
    Macro,
    User(Option<PlaceRead<'n>>),
}
