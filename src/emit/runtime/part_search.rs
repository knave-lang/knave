use std::collections::BTreeSet;

use crate::emit::emitted_code::EmittedCode;
use crate::emit::runtime_part::RuntimePart;
use crate::emit::scanned_part::ScannedPart;

pub struct PartSearch<'c> {
    code: EmittedCode<'c>,
}

impl<'c> PartSearch<'c> {
    pub fn new(code: &'c str) -> Self {
        Self {
            code: EmittedCode::new(code),
        }
    }

    pub fn needed_parts(&self) -> BTreeSet<RuntimePart> {
        let named = Self::with_required(self.code.named_parts());
        let unnamed: Vec<RuntimePart> = self
            .scanned_parts(&named)
            .chain(Self::panic_message_part(&named))
            .collect();
        Self::with_required(named.into_iter().chain(unnamed).collect())
    }

    fn scanned_parts(&self, named: &BTreeSet<RuntimePart>) -> impl Iterator<Item = RuntimePart> {
        ScannedPart::ALL
            .iter()
            .filter(|scanned| scanned.found_in(&self.code, named))
            .map(ScannedPart::part)
    }

    fn panic_message_part(named: &BTreeSet<RuntimePart>) -> Option<RuntimePart> {
        if !named.contains(&RuntimePart::RunTest) {
            None
        } else if named.contains(&RuntimePart::PanicReport) {
            Some(RuntimePart::HookPanicMessage)
        } else {
            Some(RuntimePart::PanicMessage)
        }
    }

    fn with_required(mut parts: BTreeSet<RuntimePart>) -> BTreeSet<RuntimePart> {
        let mut unchecked: Vec<RuntimePart> = parts.iter().copied().collect();
        while let Some(part) = unchecked.pop() {
            for required in part.required() {
                if parts.insert(*required) {
                    unchecked.push(*required);
                }
            }
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::PartSearch;
    use crate::emit::runtime_part::RuntimePart;

    #[test]
    fn a_required_part_brings_the_parts_it_requires() {
        let parts = PartSearch::new("crate::rt::Float").needed_parts();
        assert!(parts.into_iter().eq([
            RuntimePart::Number,
            RuntimePart::Signed,
            RuntimePart::Float
        ]));
    }

    #[test]
    fn a_scanned_part_brings_the_parts_it_requires() {
        let parts = PartSearch::new("N::from_literal(2)").needed_parts();
        assert!(
            parts
                .into_iter()
                .eq([RuntimePart::Number, RuntimePart::FromLiteral])
        );
    }

    #[test]
    fn code_without_a_runtime_name_needs_no_part() {
        assert!(PartSearch::new("fn main() {}").needed_parts().is_empty());
    }
}
