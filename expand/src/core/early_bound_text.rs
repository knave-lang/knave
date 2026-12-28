use super::access::Access;
use super::conversion::Conversion;
use super::piece::Piece;
use super::template::ParsedTemplate;

#[derive(Debug, PartialEq, Eq)]
pub enum EarlyBoundText {
    MethodCall {
        receiver: usize,
        arguments: Vec<usize>,
    },
    ElementAssignment {
        place: usize,
        index: usize,
        value: usize,
    },
}

impl EarlyBoundText {
    const METHOD: char = '.';
    const ARGUMENTS: (char, &'static str) = ('(', ")");
    const SEPARATOR: &'static str = ",";
    const INDEX: &'static str = "[";

    pub fn of(template: &ParsedTemplate) -> Option<Self> {
        let text = Self::element_assignment(template.pieces())
            .or_else(|| Self::method_call(template.pieces()))?;
        text.names_its_arguments_in_order().then_some(text)
    }

    pub fn place(&self) -> usize {
        match self {
            Self::MethodCall { receiver, .. } => *receiver,
            Self::ElementAssignment { place, .. } => *place,
        }
    }

    pub fn movable(&self) -> &[usize] {
        match self {
            Self::MethodCall { arguments, .. } => arguments,
            Self::ElementAssignment { index, .. } => std::slice::from_ref(index),
        }
    }

    pub fn overtakes(&self, earlier: usize, later: usize) -> bool {
        matches!(self, Self::ElementAssignment { index, value, .. } if (earlier, later) == (*index, *value))
    }

    fn element_assignment(pieces: &[Piece]) -> Option<Self> {
        let [
            place,
            Piece::Literal(open),
            index,
            Piece::Literal(assign),
            value,
        ] = pieces
        else {
            return None;
        };
        let is_an_assignment = open.trim() == Self::INDEX && Self::closes_and_assigns(assign);
        is_an_assignment.then_some(Self::ElementAssignment {
            place: Self::plain(place)?,
            index: Self::converted_index(index)?,
            value: Self::plain(value)?,
        })
    }

    fn closes_and_assigns(text: &str) -> bool {
        text.split_whitespace().collect::<String>() == "]="
    }

    fn method_call(pieces: &[Piece]) -> Option<Self> {
        let [
            receiver,
            Piece::Literal(method),
            arguments @ ..,
            Piece::Literal(close),
        ] = pieces
        else {
            return None;
        };
        let is_a_call = Self::opens_a_method(method) && close.trim() == Self::ARGUMENTS.1;
        is_a_call.then_some(Self::MethodCall {
            receiver: Self::plain(receiver)?,
            arguments: Self::separated(arguments)?,
        })
    }

    fn opens_a_method(text: &str) -> bool {
        (text.trim().strip_prefix(Self::METHOD))
            .and_then(|call| call.strip_suffix(Self::ARGUMENTS.0))
            .is_some_and(|name| {
                (name.trim().chars())
                    .all(|character| character.is_alphanumeric() || character == '_')
            })
    }

    fn separated(pieces: &[Piece]) -> Option<Vec<usize>> {
        let (first, others) = pieces.split_first()?;
        std::iter::once(Self::passed(first))
            .chain(others.chunks(2).map(Self::passed_after_a_separator))
            .collect()
    }

    fn passed_after_a_separator(pieces: &[Piece]) -> Option<usize> {
        match pieces {
            [Piece::Literal(separator), argument] if separator.trim() == Self::SEPARATOR => {
                Self::passed(argument)
            }
            _ => None,
        }
    }

    fn passed(piece: &Piece) -> Option<usize> {
        Self::plain(piece).or_else(|| Self::converted_index(piece))
    }

    fn plain(piece: &Piece) -> Option<usize> {
        match piece {
            Piece::Placeholder {
                index,
                access: Access::Passed,
                conversion: None,
            } => Some(*index),
            _ => None,
        }
    }

    fn converted_index(piece: &Piece) -> Option<usize> {
        match piece.conversion()? {
            (index, Conversion::Index) => Some(index),
            (_, Conversion::OptionalIndex) => None,
        }
    }

    fn names_its_arguments_in_order(&self) -> bool {
        self.named().is_sorted_by(|earlier, later| earlier < later)
    }

    fn named(&self) -> Vec<usize> {
        match self {
            Self::MethodCall {
                receiver,
                arguments,
            } => std::iter::once(receiver)
                .chain(arguments)
                .copied()
                .collect(),
            Self::ElementAssignment {
                place,
                index,
                value,
            } => vec![*place, *index, *value],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EarlyBoundText;
    use crate::core::ParsedTemplate;

    struct TextFixture;

    impl TextFixture {
        fn read(text: &str) -> Option<EarlyBoundText> {
            EarlyBoundText::of(&ParsedTemplate::parse(text).expect("a valid template"))
        }
    }

    #[test]
    fn a_method_call_on_plain_arguments_is_read() {
        for (text, arguments) in [
            ("{0}.push({1})", vec![1]),
            ("{0}.insert({1}, {2})", vec![1, 2]),
            ("{0}.insert({index 1}, {2})", vec![1, 2]),
            ("{0} . put_all( {1} ,{3}\n)", vec![1, 3]),
        ] {
            let call = EarlyBoundText::MethodCall {
                receiver: 0,
                arguments,
            };
            assert_eq!(TextFixture::read(text), Some(call), "{text}");
        }
    }

    #[test]
    fn an_assignment_to_an_element_is_read() {
        for text in ["{0}[{index 1}] = {2}", "{0} [ {index 1} ]={2}"] {
            let assignment = EarlyBoundText::ElementAssignment {
                place: 0,
                index: 1,
                value: 2,
            };
            assert_eq!(TextFixture::read(text), Some(assignment), "{text}");
        }
    }

    #[test]
    fn every_other_text_is_left_alone() {
        for text in [
            "{0}.pop()",
            "{0}.push({1});",
            "{0}.push({1}).max({2})",
            "{0}.items.push({1})",
            "{0}.extend::<{a}>({1})",
            "{0}.push({1} as u8)",
            "{0}.push({&1})",
            "{0}.push({owned 1})",
            "{0}.get({index? 1})",
            "{0}.push({1}, 2)",
            "{0}.push({1} {2})",
            "{0}.push({1},, {2})",
            "{0}.push({1}{2})",
            "{&0}.push({1})",
            "{index 0}.max({1})",
            "Vec::push({0}, {1})",
            "{0}.insert({2}, {1})",
            "{1}.push({0})",
            "{0}.append({0})",
            "{0}[{1}] = {2}",
            "{0}[{index? 1}] = {2}",
            "{0}[{index 1}] += {2}",
            "{0}[{index 1}] == {2}",
            "{0}[{index 1}] = {index 2}",
            "{0}[{index 1}] = {2} + 1",
            "{&0}[{index 1}] = {2}",
            "{0}.items[{index 1}] = {2}",
            "{0}[{index 2}] = {1}",
            "{{ {0}[{index 1}] = {2}; }}",
        ] {
            assert_eq!(TextFixture::read(text), None, "{text}");
        }
    }

    #[test]
    fn only_an_assigned_value_overtakes_an_argument() {
        for (text, overtaken) in [
            ("{0}[{index 1}] = {2}", true),
            ("{0}.insert({1}, {2})", false),
        ] {
            let read = TextFixture::read(text).expect("the text binds arguments early");
            assert_eq!(read.overtakes(1, 2), overtaken, "{text}");
            assert!(!read.overtakes(0, 2), "{text}");
        }
    }
}
