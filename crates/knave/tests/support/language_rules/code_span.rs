use std::ops::Range;

pub struct CodeSpan {
    place: Range<usize>,
}

impl CodeSpan {
    const MARK: char = '`';
    const ESCAPE: char = '\\';

    pub fn pieces_outside(line: &str) -> Vec<&str> {
        let mut pieces = Vec::new();
        let mut rest = line;
        while let Some(span) = Self::first_in(rest) {
            pieces.push(&rest[..span.place.start]);
            rest = &rest[span.place.end..];
        }
        pieces.push(rest);
        pieces
    }

    fn first_in(text: &str) -> Option<Self> {
        let runs = Self::mark_runs(text);
        runs.iter().enumerate().find_map(|(index, opening)| {
            let is_escaped = text[..opening.start].ends_with(Self::ESCAPE);
            let closing = runs[index + 1..]
                .iter()
                .find(|run| run.len() == opening.len() && !is_escaped)?;
            let place = opening.start..closing.end;
            Some(Self { place })
        })
    }

    fn mark_runs(text: &str) -> Vec<Range<usize>> {
        let marks: Vec<usize> = text
            .match_indices(Self::MARK)
            .map(|(index, _)| index)
            .collect();
        marks
            .chunk_by(|mark, next| mark + 1 == *next)
            .map(|run| run[0]..run[0] + run.len())
            .collect()
    }
}
