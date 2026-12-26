#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum EvaluatedPaths {
    #[default]
    NoneArrive,
    Arrive {
        evaluated: Vec<usize>,
    },
}

impl EvaluatedPaths {
    pub fn at_the_start() -> Self {
        Self::Arrive {
            evaluated: Vec::new(),
        }
    }

    pub fn evaluate(&mut self, argument: usize) {
        if let Self::Arrive { evaluated } = self {
            evaluated.push(argument);
        }
    }

    pub fn always_evaluate(&self, argument: usize) -> bool {
        match self {
            Self::NoneArrive => true,
            Self::Arrive { evaluated } => evaluated.contains(&argument),
        }
    }

    pub fn joined_with(self, other: Self) -> Self {
        match (self, other) {
            (Self::NoneArrive, paths) | (paths, Self::NoneArrive) => paths,
            (Self::Arrive { mut evaluated }, Self::Arrive { evaluated: others }) => {
                evaluated.retain(|argument| others.contains(argument));
                Self::Arrive { evaluated }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EvaluatedPaths;

    struct PathsFixture;

    impl PathsFixture {
        fn evaluating(arguments: &[usize]) -> EvaluatedPaths {
            let mut paths = EvaluatedPaths::at_the_start();
            (arguments.iter()).for_each(|argument| paths.evaluate(*argument));
            paths
        }
    }

    #[test]
    fn joined_paths_keep_what_both_evaluate() {
        let joined = PathsFixture::evaluating(&[0, 1]).joined_with(PathsFixture::evaluating(&[1]));
        assert_eq!(joined, PathsFixture::evaluating(&[1]));
    }

    #[test]
    fn paths_that_never_arrive_change_no_other() {
        let paths = PathsFixture::evaluating(&[1]);
        assert_eq!(
            EvaluatedPaths::NoneArrive.joined_with(paths.clone()),
            paths.clone()
        );
        assert_eq!(paths.clone().joined_with(EvaluatedPaths::NoneArrive), paths);
    }
}
