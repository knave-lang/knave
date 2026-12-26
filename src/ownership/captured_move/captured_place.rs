use crate::ownership::moved_place::MovedPlace;

pub struct CapturedPlace {
    pub place: MovedPlace,
    pub is_moved_unless_called: bool,
}

impl CapturedPlace {
    pub fn written(&self) -> &str {
        self.place.written()
    }
}
