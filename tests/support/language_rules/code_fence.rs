#[derive(Clone, Copy)]
pub struct CodeFence {
    mark: char,
    length: usize,
}

impl CodeFence {
    const BACKTICK: char = '`';
    const TILDE: char = '~';
    const MINIMUM_LENGTH: usize = 3;

    pub fn lines_outside(text: &str) -> impl Iterator<Item = &str> {
        let mut open_fence: Option<Self> = None;
        text.lines().filter(move |line| match open_fence {
            Some(fence) => {
                open_fence = fence.after(line);
                false
            }
            None => {
                open_fence = Self::opened_by(line);
                open_fence.is_none()
            }
        })
    }

    fn after(self, line: &str) -> Option<Self> {
        let (length, rest) = Self::run_of(self.mark, line);
        let closes = length >= self.length && rest.trim().is_empty();
        (!closes).then_some(self)
    }

    fn opened_by(line: &str) -> Option<Self> {
        [Self::BACKTICK, Self::TILDE].into_iter().find_map(|mark| {
            let (length, info) = Self::run_of(mark, line);
            let is_code_span = mark == Self::BACKTICK && info.contains(mark);
            let opens = length >= Self::MINIMUM_LENGTH && !is_code_span;
            opens.then_some(Self { mark, length })
        })
    }

    fn run_of(mark: char, line: &str) -> (usize, &str) {
        let text = line.trim_start();
        let rest = text.trim_start_matches(mark);
        (text.len() - rest.len(), rest)
    }
}
