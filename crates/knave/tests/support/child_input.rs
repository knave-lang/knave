use std::io::{self, ErrorKind, Write};
use std::process::{Child, ChildStdin};

pub struct ChildInput {
    stdin: ChildStdin,
}

impl ChildInput {
    pub fn taken_from(child: &mut Child) -> Self {
        Self {
            stdin: child.stdin.take().expect("the child's stdin is piped"),
        }
    }

    pub fn offer(mut self, input: &[u8]) {
        self.stdin
            .write_all(input)
            .or_else(Self::allow_exit_before_reading)
            .expect("the child accepts its input");
    }

    fn allow_exit_before_reading(error: io::Error) -> io::Result<()> {
        match error.kind() {
            ErrorKind::BrokenPipe => Ok(()),
            _ => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};

    use super::ChildInput;

    #[test]
    fn a_child_that_exits_before_reading_its_input_is_allowed() {
        let closed_pipe = io::Error::from(ErrorKind::BrokenPipe);
        assert!(ChildInput::allow_exit_before_reading(closed_pipe).is_ok());
    }

    #[test]
    fn any_other_failure_to_give_a_child_its_input_stays_an_error() {
        let refused = io::Error::from(ErrorKind::PermissionDenied);
        assert!(ChildInput::allow_exit_before_reading(refused).is_err());
    }
}
