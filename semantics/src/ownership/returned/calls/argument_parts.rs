#[derive(Clone, Copy)]
pub struct ArgumentParts {
    holds_itself: bool,
    holds_contents: bool,
}

impl ArgumentParts {
    pub const WHOLE: Self = Self {
        holds_itself: true,
        holds_contents: true,
    };

    pub const CONTENTS: Self = Self {
        holds_itself: false,
        holds_contents: true,
    };

    pub const NOTHING: Self = Self {
        holds_itself: false,
        holds_contents: false,
    };

    pub fn include_the_argument_itself(self) -> bool {
        self.holds_itself
    }

    pub fn include_its_contents(self) -> bool {
        self.holds_contents
    }

    pub fn rest(self) -> Self {
        Self {
            holds_itself: !self.holds_itself,
            holds_contents: !self.holds_contents,
        }
    }
}
