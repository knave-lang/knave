use crate::cli::exit_status::ExitStatus;

pub struct WorstStatus {
    status: ExitStatus,
}

impl WorstStatus {
    pub fn new() -> Self {
        Self {
            status: ExitStatus::Success,
        }
    }

    pub fn status(&self) -> ExitStatus {
        self.status
    }

    pub fn record(&mut self, status: ExitStatus) {
        if Self::severity(status) > Self::severity(self.status) {
            self.status = status;
        }
    }

    fn severity(status: ExitStatus) -> u8 {
        match status {
            ExitStatus::Success => 0,
            ExitStatus::ProgramErrors => 1,
            _ => 2,
        }
    }
}
