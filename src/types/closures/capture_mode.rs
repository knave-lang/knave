#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureMode {
    #[default]
    ByUse,
    ByMove,
    ByEnclosingMove,
}

impl CaptureMode {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::ByMove => "move ",
            Self::ByUse | Self::ByEnclosingMove => "",
        }
    }

    pub fn left_to_the_enclosing_closure(self) -> Self {
        match self {
            Self::ByUse => Self::ByUse,
            Self::ByMove | Self::ByEnclosingMove => Self::ByEnclosingMove,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CaptureMode;

    #[test]
    fn a_closure_that_borrows_still_borrows_inside_a_moving_closure() {
        assert_eq!(
            CaptureMode::ByUse.left_to_the_enclosing_closure(),
            CaptureMode::ByUse
        );
    }

    #[test]
    fn a_move_left_to_the_enclosing_closure_is_not_written() {
        let left = CaptureMode::ByMove.left_to_the_enclosing_closure();
        assert_eq!(left, CaptureMode::ByEnclosingMove);
        assert_eq!(left.keyword(), "");
    }
}
