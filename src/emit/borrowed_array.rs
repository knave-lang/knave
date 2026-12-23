use super::argument_role::ArgumentRole;
use super::fragment::{Code, Fragment, Precedence};
use super::slice_place::SlicePlace;
use crate::core::{ParsedTemplate, Piece};

pub struct BorrowedArray<'a> {
    code: &'a Code,
}

impl<'a> BorrowedArray<'a> {
    const BORROWING_METHODS: [&'static str; 9] = [
        "contains", "first", "get", "is_empty", "iter", "join", "last", "len", "windows",
    ];
    const INDEX_OPENER: char = '[';
    const ITERATING_METHOD: &'static str = "into_iter";

    pub fn new(code: &'a Code) -> Self {
        Self { code }
    }

    pub fn place_in(template: &ParsedTemplate, argument: usize) -> SlicePlace {
        let pieces = template.pieces();
        pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| piece.is_placeholder_of(argument))
            .map(|(position, _)| Self::place_before(pieces.get(position + 1)))
            .max()
            .unwrap_or(SlicePlace::Inferred)
    }

    fn place_before(next: Option<&Piece>) -> SlicePlace {
        let Some(Piece::Literal(member)) = next else {
            return SlicePlace::Inferred;
        };
        let member = member.trim_start();
        match ArgumentRole::method_name(member) {
            Some(name) if Self::BORROWING_METHODS.contains(&name) => SlicePlace::BorrowingReceiver,
            Some(Self::ITERATING_METHOD) => SlicePlace::Read,
            None if member.starts_with(Self::INDEX_OPENER) => SlicePlace::Read,
            _ => SlicePlace::Inferred,
        }
    }

    pub fn unborrowed(&self) -> Option<Code> {
        Some(Code {
            fragments: Fragment::without_prefix(&self.code.fragments, Self::without_borrow)?,
            precedence: Precedence::Atom,
            bare_struct_literal: false,
        })
    }

    pub fn cast_to(&self, slice: &str) -> Code {
        Code::joined_outside_delimiters(
            vec![self.code.clone(), Code::atom(format!(" as {slice}"))],
            Precedence::Operator,
        )
    }

    fn without_borrow(text: &str) -> Option<&str> {
        text.strip_prefix('&')
            .filter(|array| array.starts_with('['))
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowedArray;
    use crate::core::ParsedTemplate;
    use crate::emit::fragment::{Code, Precedence};
    use crate::emit::slice_place::SlicePlace;

    struct ArrayFixture;

    impl ArrayFixture {
        fn unborrowed(text: &str) -> Option<String> {
            BorrowedArray::new(&Code::with(text, Precedence::Prefix))
                .unborrowed()
                .map(|code| code.text())
        }

        fn place_in(template: &str) -> SlicePlace {
            let template = ParsedTemplate::parse(template).expect("the template parses");
            BorrowedArray::place_in(&template, 0)
        }
    }

    #[test]
    fn a_method_that_borrows_is_a_borrowing_receiver() {
        for method in BorrowedArray::BORROWING_METHODS {
            let place = ArrayFixture::place_in(&format!("{{0}} .{method}()"));
            assert_eq!(place, SlicePlace::BorrowingReceiver, "{method}");
        }
    }

    #[test]
    fn an_index_or_an_iteration_reads_the_borrowed_array() {
        for template in ["{0}[{1}]", "{0}.into_iter()", "({0}[0], {0}.len())"] {
            let place = ArrayFixture::place_in(template);
            assert_eq!(place, SlicePlace::Read, "{template}");
        }
    }

    #[test]
    fn every_other_use_needs_the_slice_itself() {
        for template in [
            "{0}",
            "Some({0})",
            "{0}{1}",
            "{0}.max({1})",
            "{0}.clone()",
            "{0}.iter_owned()",
            "{0} == {1}",
            "({0}.len(), {0})",
            "none()",
        ] {
            let place = ArrayFixture::place_in(template);
            assert_eq!(place, SlicePlace::Inferred, "{template}");
        }
    }

    #[test]
    fn only_a_borrowed_array_loses_its_borrow() {
        assert_eq!(ArrayFixture::unborrowed("&[a, b]"), Some("[a, b]".into()));
        for text in ["&a", "*[a]", "[a]"] {
            assert_eq!(ArrayFixture::unborrowed(text), None, "{text}");
        }
    }

    #[test]
    fn a_borrowed_array_becomes_a_slice_by_a_cast() {
        let code = Code::with("&[a, b]", Precedence::Prefix);
        let cast = BorrowedArray::new(&code).cast_to("&[Light]");
        assert_eq!(cast.text(), "&[a, b] as &[Light]");
        assert_eq!(cast.precedence, Precedence::Operator);
    }
}
