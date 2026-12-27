use crate::subject_program::SubjectProgram;

pub struct DeclaredProgram<'a> {
    program: &'a SubjectProgram,
    signatures: &'a str,
}

impl<'a> DeclaredProgram<'a> {
    const DECLARATION: &'static str = "(type ";
    const FUNCTION: &'static str = "(defn ";

    pub fn new(program: &'a SubjectProgram, signatures: &'a str) -> Self {
        Self {
            program,
            signatures,
        }
    }

    pub fn into_subject(self) -> SubjectProgram {
        self.program.with_entry_text(self.entry_text())
    }

    fn entry_text(&self) -> String {
        let written = self.program.entry_text();
        let inferred = self
            .inferred_declarations()
            .filter(|declaration| Self::is_missing_from(written, declaration));
        std::iter::once(written)
            .chain(inferred)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn inferred_declarations(&self) -> impl Iterator<Item = &'a str> {
        let starts: Vec<usize> = self
            .signatures
            .match_indices(Self::DECLARATION)
            .map(|(start, _)| start)
            .filter(|start| *start == 0 || self.signatures[..*start].ends_with('\n'))
            .collect();
        let ends = starts.iter().copied().skip(1);
        let ends: Vec<usize> = ends.chain([self.signatures.len()]).collect();
        let signatures = self.signatures;
        starts
            .into_iter()
            .zip(ends)
            .map(move |(start, end)| signatures[start..end].trim_end())
    }

    fn is_missing_from(written: &str, declaration: &str) -> bool {
        let name = declaration[Self::DECLARATION.len()..]
            .split_whitespace()
            .next()
            .unwrap_or_default();
        Self::holds(written, Self::FUNCTION, name) && !Self::holds(written, Self::DECLARATION, name)
    }

    fn holds(written: &str, head: &str, name: &str) -> bool {
        written
            .lines()
            .filter_map(|line| line.strip_prefix(head))
            .any(|rest| rest.split_whitespace().next() == Some(name))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::DeclaredProgram;
    use crate::subject_program::SubjectProgram;

    struct DeclaredFixture;

    impl DeclaredFixture {
        const WRITTEN: &str = "(type kept (fn (int) int))\n(defn kept (x) x)\n(defn added (x) (kept x))\n(defn main () (added 1))\n";
        const SIGNATURES: &str = "(type added\n  (fn (int) int))\n(type kept (fn (int) int))\n(type made-by-a-macro (fn () unit))\n";

        fn declared() -> SubjectProgram {
            let program = SubjectProgram::of_entry(
                "seed-1".to_string(),
                PathBuf::from("seed-1.knv"),
                Self::WRITTEN.to_string(),
            );
            DeclaredProgram::new(&program, Self::SIGNATURES).into_subject()
        }
    }

    #[test]
    fn adds_the_signature_of_each_function_that_has_no_declaration() {
        assert_eq!(
            DeclaredFixture::declared().entry_text(),
            format!(
                "{}\n(type added\n  (fn (int) int))",
                DeclaredFixture::WRITTEN
            )
        );
    }
}
