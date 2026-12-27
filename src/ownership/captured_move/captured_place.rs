use crate::ownership::moved_place::MovedPlace;

pub struct CapturedPlace {
    place: MovedPlace,
    is_moved_unless_called: bool,
}

impl CapturedPlace {
    pub fn new(place: MovedPlace) -> Self {
        Self {
            place,
            is_moved_unless_called: false,
        }
    }

    pub fn moved_unless_called(self) -> Self {
        Self {
            is_moved_unless_called: true,
            ..self
        }
    }

    pub fn is_moved_unless_called(&self) -> bool {
        self.is_moved_unless_called
    }

    pub fn borrowed(&self) -> Option<&str> {
        self.place.borrowed()
    }

    pub fn written(&self) -> &str {
        self.place.written()
    }
}
