use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::types::TypedExpr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldReads {
    Everywhere,
    At(Rc<FxHashSet<*const TypedExpr>>),
}

impl HeldReads {
    pub fn are_none(&self) -> bool {
        matches!(self, Self::At(mentions) if mentions.is_empty())
    }

    pub fn include(&self, mention: &TypedExpr) -> bool {
        match self {
            Self::Everywhere => true,
            Self::At(mentions) => mentions.contains(&std::ptr::from_ref(mention)),
        }
    }

    pub fn joined(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::At(mentions), Self::At(others)) => {
                Self::At(Rc::new(mentions.union(others).copied().collect()))
            }
            _ => Self::Everywhere,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::HeldReads;
    use crate::emit::test_program::TestProgram;
    use crate::types::TypedExpr;

    struct ReadsFixture;

    impl ReadsFixture {
        fn at(mentions: &[&TypedExpr]) -> HeldReads {
            let mentions = (mentions.iter()).map(|mention| std::ptr::from_ref(*mention));
            HeldReads::At(Rc::new(mentions.collect()))
        }
    }

    #[test]
    fn joined_reads_include_the_mentions_of_both() {
        let program = TestProgram::new("(defn one () 1) (defn two () 2) (defn main ())");
        let (one, two) = (program.definition("one"), program.definition("two"));
        let joined = ReadsFixture::at(&[one]).joined(&ReadsFixture::at(&[two]));
        assert!(joined.include(one) && joined.include(two));
        assert!(!ReadsFixture::at(&[one]).include(two));
    }

    #[test]
    fn reads_joined_with_every_read_include_every_mention() {
        let program = TestProgram::new("(defn one () 1) (defn main ())");
        let joined = ReadsFixture::at(&[]).joined(&HeldReads::Everywhere);
        assert!(joined.include(program.definition("one")));
    }

    #[test]
    fn only_a_search_that_found_nothing_has_no_read() {
        let program = TestProgram::new("(defn one () 1) (defn main ())");
        assert!(ReadsFixture::at(&[]).are_none());
        assert!(!ReadsFixture::at(&[program.definition("one")]).are_none());
        assert!(!HeldReads::Everywhere.are_none());
    }
}
