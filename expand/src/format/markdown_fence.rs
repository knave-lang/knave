use crate::language::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkdownFence {
    mark: char,
    length: usize,
    holds_code: bool,
}

impl MarkdownFence {
    const BACKTICK: char = '`';
    const TILDE: char = '~';
    const MINIMUM_LENGTH: usize = 3;

    pub fn lines_outside(text: &str) -> impl Iterator<Item = &str> {
        let mut open_fence: Option<Self> = None;
        text.lines().filter(move |line| {
            let fence_before = open_fence;
            open_fence = match fence_before {
                Some(fence) => (!fence.is_closed_by(line)).then_some(fence),
                None => Self::opened_by(line),
            };
            fence_before.is_none() && open_fence.is_none()
        })
    }

    pub fn opened_by(line: &str) -> Option<Self> {
        let text = line.trim_start();
        [Self::BACKTICK, Self::TILDE]
            .into_iter()
            .map(|mark| Self::of_run(text, mark))
            .find(|fence| fence.length >= Self::MINIMUM_LENGTH && !fence.is_code_span_in(text))
    }

    fn is_code_span_in(self, text: &str) -> bool {
        self.mark == Self::BACKTICK && text[self.length..].contains(Self::BACKTICK)
    }

    pub fn of_run(text: &str, mark: char) -> Self {
        let length = Self::run_length(text, mark);
        let info = text[length * mark.len_utf8()..].trim();
        Self {
            mark,
            length,
            holds_code: info.is_empty() || info == Language::NAME,
        }
    }

    pub fn length(self) -> usize {
        self.length
    }

    pub fn holds_code(self) -> bool {
        self.holds_code
    }

    pub fn is_closed_by(self, line: &str) -> bool {
        let text = line.trim_start();
        let length = Self::run_length(text, self.mark);
        length >= self.length && text[length * self.mark.len_utf8()..].trim().is_empty()
    }

    fn run_length(text: &str, mark: char) -> usize {
        text.chars()
            .take_while(|character| *character == mark)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::MarkdownFence;

    #[test]
    fn a_fence_without_a_language_holds_code() {
        assert!(MarkdownFence::of_run("```", '`').holds_code());
    }

    #[test]
    fn a_fence_that_names_knave_holds_code() {
        assert!(MarkdownFence::of_run("~~~ knave", '~').holds_code());
    }

    #[test]
    fn a_fence_that_names_another_language_holds_no_code() {
        assert!(!MarkdownFence::of_run("```rust", '`').holds_code());
    }

    #[test]
    fn a_fence_counts_its_run_of_marks() {
        assert_eq!(MarkdownFence::of_run("````x", '`').length(), 4);
    }

    #[test]
    fn a_fence_opens_with_three_backticks_or_tildes_after_any_indent() {
        assert_eq!(
            ["```", "  ~~~~ sh", "``", "text ```"]
                .map(|line| MarkdownFence::opened_by(line).map(MarkdownFence::length)),
            [Some(3), Some(4), None, None]
        );
    }

    #[test]
    fn a_line_that_starts_with_a_code_span_opens_no_fence() {
        assert_eq!(MarkdownFence::opened_by("```code``` text"), None);
    }

    #[test]
    fn a_tilde_fence_takes_marks_in_its_info() {
        assert!(MarkdownFence::opened_by("~~~ `info` ~").is_some());
    }

    #[test]
    fn the_lines_outside_leave_out_each_fence_and_its_inside() {
        let text = "a\n````\n```\nb\n````\nc\n  ~~~\n  d\n  ~~~\ne\n```\nunclosed\n";
        assert_eq!(
            MarkdownFence::lines_outside(text).collect::<Vec<_>>(),
            ["a", "c", "e"]
        );
    }

    #[test]
    fn a_fence_closes_on_a_run_of_its_mark_at_least_as_long() {
        let fence = MarkdownFence::of_run("````", '`');
        assert_eq!(
            (
                fence.is_closed_by("```"),
                fence.is_closed_by("~~~~"),
                fence.is_closed_by("````` "),
                fence.is_closed_by("```` x")
            ),
            (false, false, true, false)
        );
    }
}
