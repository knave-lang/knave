use crate::checks::Check;
use crate::crap::ScoredFunction;
use crate::functions::SourceFunction;

pub struct ComplexityLimit {
    maximum_crap: f64,
    functions: Vec<SourceFunction>,
}

impl ComplexityLimit {
    pub fn new(maximum_crap: f64, functions: Vec<SourceFunction>) -> Self {
        Self {
            maximum_crap,
            functions,
        }
    }

    fn over_limit(&self) -> impl Iterator<Item = &SourceFunction> {
        self.functions
            .iter()
            .filter(|function| ScoredFunction::lowest_crap(function) > self.maximum_crap)
    }

    fn advice(&self, function: &SourceFunction) -> String {
        format!(
            "  {function} has a complexity of {}, over the CRAP limit of {} even when tests cover every line. Split it into smaller functions.\n",
            function.complexity, self.maximum_crap
        )
    }
}

impl Check for ComplexityLimit {
    fn passes(&self) -> bool {
        self.over_limit().next().is_none()
    }

    fn summary(&self) -> String {
        format!(
            "{} changed functions, {} of them with a complexity over the CRAP limit of {}",
            self.functions.len(),
            self.over_limit().count(),
            self.maximum_crap
        )
    }

    fn details(&self) -> String {
        self.over_limit()
            .map(|function| self.advice(function))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::ComplexityLimit;
    use crate::checks::Check;
    use crate::functions::{LineSpan, SourceFunction};

    struct LimitCase;

    impl LimitCase {
        const MAXIMUM: f64 = 8.0;

        fn limit(complexities: &[usize]) -> ComplexityLimit {
            let functions = complexities
                .iter()
                .map(|complexity| Self::function(*complexity))
                .collect();
            ComplexityLimit::new(Self::MAXIMUM, functions)
        }

        fn function(complexity: usize) -> SourceFunction {
            SourceFunction {
                file: "src/shapes.rs".to_string(),
                name: format!("Shape::with_{complexity}_paths"),
                lines: LineSpan { first: 7, last: 30 },
                complexity,
            }
        }
    }

    #[test]
    fn a_function_exactly_at_the_limit_passes() {
        let limit = LimitCase::limit(&[8]);
        assert!(limit.passes());
        assert_eq!(limit.details(), "");
    }

    #[test]
    fn a_function_just_over_the_limit_is_named_with_what_to_do() {
        let limit = LimitCase::limit(&[8, 9]);
        assert!(!limit.passes());
        assert_eq!(
            limit.summary(),
            "2 changed functions, 1 of them with a complexity over the CRAP limit of 8"
        );
        assert_eq!(
            limit.details(),
            "  src/shapes.rs:7 Shape::with_9_paths has a complexity of 9, over the CRAP limit of 8 even when tests cover every line. Split it into smaller functions.\n"
        );
    }
}
