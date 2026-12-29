pub struct PlaceRead<'n> {
    pub written: String,
    pub field_owner: Option<&'n str>,
}
