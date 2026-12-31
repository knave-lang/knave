#[derive(Default)]
pub struct PathDoubts {
    enclosing: Vec<Doubt>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Doubt {
    Nowhere,
    InANestedBranch,
    OnThePath,
}

impl PathDoubts {
    pub fn enter(&mut self) {
        self.enclosing.push(Doubt::Nowhere);
    }

    pub fn doubt_the_path(&mut self) {
        self.raise(Doubt::OnThePath);
    }

    pub fn leave_branch(&mut self) {
        if let Some(Doubt::InANestedBranch | Doubt::OnThePath) = self.enclosing.pop() {
            self.raise(Doubt::InANestedBranch);
        }
    }

    pub fn leave_loop(&mut self) {
        if let Some(doubt) = self.enclosing.pop() {
            self.raise(doubt);
        }
    }

    pub fn cover_the_branch(&self) -> bool {
        (self.enclosing.last()).is_some_and(|doubt| *doubt != Doubt::Nowhere)
    }

    pub fn cover_the_path(&self) -> bool {
        self.enclosing.contains(&Doubt::OnThePath)
    }

    fn raise(&mut self, doubt: Doubt) {
        if let Some(innermost) = self.enclosing.last_mut() {
            *innermost = doubt.max(*innermost);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PathDoubts;

    struct DoubtsFixture;

    impl DoubtsFixture {
        fn in_a_branch() -> PathDoubts {
            let mut doubts = PathDoubts::default();
            doubts.enter();
            doubts
        }
    }

    #[test]
    fn a_path_outside_every_branch_is_never_in_doubt() {
        let mut doubts = PathDoubts::default();
        doubts.doubt_the_path();
        assert!(!doubts.cover_the_branch());
        assert!(!doubts.cover_the_path());
    }

    #[test]
    fn a_doubt_covers_its_branch_and_the_path() {
        let mut doubts = DoubtsFixture::in_a_branch();
        assert!(!doubts.cover_the_branch());
        doubts.doubt_the_path();
        assert!(doubts.cover_the_branch());
        assert!(doubts.cover_the_path());
    }

    #[test]
    fn a_doubt_before_a_nested_branch_covers_the_path_and_not_that_branch() {
        let mut doubts = DoubtsFixture::in_a_branch();
        doubts.doubt_the_path();
        doubts.enter();
        assert!(!doubts.cover_the_branch());
        assert!(doubts.cover_the_path());
    }

    #[test]
    fn a_doubt_in_a_nested_branch_covers_the_outer_branch_and_not_the_path() {
        let mut doubts = DoubtsFixture::in_a_branch();
        doubts.enter();
        doubts.doubt_the_path();
        doubts.leave_branch();
        assert!(doubts.cover_the_branch());
        assert!(!doubts.cover_the_path());
        doubts.leave_branch();
        assert!(!doubts.cover_the_branch());
    }

    #[test]
    fn a_doubt_two_branches_deep_covers_every_outer_branch() {
        let mut doubts = DoubtsFixture::in_a_branch();
        doubts.enter();
        doubts.enter();
        doubts.doubt_the_path();
        doubts.leave_branch();
        doubts.leave_branch();
        assert!(doubts.cover_the_branch());
    }

    #[test]
    fn a_doubt_on_the_path_of_a_loop_covers_the_path_after_the_loop() {
        let mut doubts = DoubtsFixture::in_a_branch();
        doubts.enter();
        doubts.doubt_the_path();
        doubts.leave_loop();
        assert!(doubts.cover_the_path());
    }

    #[test]
    fn a_nested_branch_in_doubt_leaves_an_earlier_doubt_on_the_path() {
        let mut doubts = DoubtsFixture::in_a_branch();
        doubts.doubt_the_path();
        doubts.enter();
        doubts.doubt_the_path();
        doubts.leave_branch();
        assert!(doubts.cover_the_path());
    }

    #[test]
    fn a_branch_without_a_doubt_leaves_none() {
        let mut doubts = DoubtsFixture::in_a_branch();
        doubts.enter();
        doubts.leave_branch();
        assert!(!doubts.cover_the_branch());
    }
}
