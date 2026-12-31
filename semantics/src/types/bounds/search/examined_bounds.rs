use crate::types::ty::{Bound, Type};

#[derive(Default)]
pub(in crate::types) struct ExaminedBounds {
    path: Vec<(Bound, Type)>,
    entered: usize,
}

impl ExaminedBounds {
    const MAXIMUM_DEPTH: usize = 8;
    const MAXIMUM_ENTERED: usize = 1_000;

    pub(in crate::types) fn repeats(&self, bound: &Bound, implementor: &Type) -> bool {
        self.path
            .iter()
            .any(|(examined, owner)| examined == bound && owner == implementor)
    }

    pub(in crate::types) fn reaches_a_limit(&self) -> bool {
        self.path.len() == Self::MAXIMUM_DEPTH || self.entered == Self::MAXIMUM_ENTERED
    }

    pub(in crate::types) fn enter(&mut self, bound: Bound, implementor: Type) {
        self.path.push((bound, implementor));
        self.entered += 1;
    }

    pub(in crate::types) fn leave(&mut self) {
        self.path.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::ExaminedBounds;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::ty::{Bound, Type};

    #[derive(Default)]
    struct SearchFixture {
        examined: ExaminedBounds,
    }

    impl SearchFixture {
        fn deepen(&mut self, steps: usize) {
            for _ in 0..steps {
                self.examined.enter(Self::bound(), Self::implementor());
            }
        }

        fn examine_side_by_side(&mut self, bounds: usize) {
            for _ in 0..bounds {
                self.deepen(1);
                self.examined.leave();
            }
        }

        fn repeats(&self) -> bool {
            self.examined.repeats(&Self::bound(), &Self::implementor())
        }

        fn bound() -> Bound {
            Bound::plain(BindingId::from_index(0))
        }

        fn implementor() -> Type {
            Type::Primitive(PrimitiveType::Bool)
        }
    }

    #[test]
    fn a_path_reaches_a_limit_at_its_maximum_depth() {
        let mut search = SearchFixture::default();
        search.deepen(ExaminedBounds::MAXIMUM_DEPTH - 1);
        assert!(!search.examined.reaches_a_limit());
        search.deepen(1);
        assert!(search.examined.reaches_a_limit());
    }

    #[test]
    fn a_path_that_leaves_its_maximum_depth_reaches_no_limit() {
        let mut search = SearchFixture::default();
        search.deepen(ExaminedBounds::MAXIMUM_DEPTH);
        search.examined.leave();
        assert!(!search.examined.reaches_a_limit());
    }

    #[test]
    fn many_short_paths_reach_a_limit_together() {
        let mut search = SearchFixture::default();
        search.examine_side_by_side(ExaminedBounds::MAXIMUM_ENTERED - 1);
        assert!(!search.examined.reaches_a_limit());
        search.examine_side_by_side(1);
        assert!(search.examined.reaches_a_limit());
    }

    #[test]
    fn a_bound_repeats_only_while_the_path_holds_it() {
        let mut search = SearchFixture::default();
        search.deepen(1);
        assert!(search.repeats());
        search.examined.leave();
        assert!(!search.repeats());
    }
}
