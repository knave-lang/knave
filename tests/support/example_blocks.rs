use knave::format::MarkdownFence;

#[derive(Default)]
pub struct ExampleBlocks<'a> {
    examples: Vec<String>,
    paragraph: Vec<&'a str>,
    fence: Option<Fence<'a>>,
}

struct Fence<'a> {
    markdown: MarkdownFence,
    lines: Vec<&'a str>,
}

impl<'a> ExampleBlocks<'a> {
    const RESULT: &'static str = "=>";

    pub fn of(body: &'a str) -> Vec<String> {
        let mut blocks = Self::default();
        for line in body.lines() {
            blocks.take(line);
        }
        blocks.end_paragraph();
        blocks.examples
    }

    fn take(&mut self, line: &'a str) {
        match self.fence.take() {
            Some(fence) => self.take_fenced(fence, line),
            None => self.take_unfenced(line),
        }
    }

    fn take_fenced(&mut self, mut fence: Fence<'a>, line: &'a str) {
        if !fence.markdown.is_closed_by(line) {
            fence.lines.push(line);
            self.fence = Some(fence);
        } else if fence.markdown.holds_code() {
            self.examples.push(Self::code(&fence.lines));
        }
    }

    fn take_unfenced(&mut self, line: &'a str) {
        if let Some(markdown) = MarkdownFence::opened_by(line) {
            self.end_paragraph();
            let lines = Vec::new();
            self.fence = Some(Fence { markdown, lines });
        } else if line.trim().is_empty() {
            self.end_paragraph();
        } else {
            self.paragraph.push(line);
        }
    }

    fn end_paragraph(&mut self) {
        let lines = std::mem::take(&mut self.paragraph);
        if lines.iter().any(|line| line.starts_with(Self::RESULT)) {
            self.examples.push(Self::code(&lines));
        }
    }

    fn code(lines: &[&str]) -> String {
        lines
            .iter()
            .filter(|line| !line.starts_with(Self::RESULT))
            .map(|line| format!("{line}\n"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::ExampleBlocks;

    #[test]
    fn examples_are_result_paragraphs_and_code_fences() {
        let body = "Prose.\n\n(f 1)\n=> 2\n\n(g 1)\n\n```\n(h 1)\n```\n\n```knave\n(k 1)\n=> 3\n```\n\n```text\n(t 1)\n```";
        assert_eq!(ExampleBlocks::of(body), ["(f 1)\n", "(h 1)\n", "(k 1)\n"]);
    }

    #[test]
    fn a_last_paragraph_and_a_paragraph_before_a_fence_are_examples() {
        let body = "(f 1)\n=> 2\n```\n(h 1)\n```\n(g 1)\n=> 3";
        assert_eq!(ExampleBlocks::of(body), ["(f 1)\n", "(h 1)\n", "(g 1)\n"]);
    }

    #[test]
    fn a_code_span_that_starts_a_line_hides_no_later_example() {
        let body = "```code``` starts no fence.\n\n(f 1)\n=> 2";
        assert_eq!(ExampleBlocks::of(body), ["(f 1)\n"]);
    }
}
