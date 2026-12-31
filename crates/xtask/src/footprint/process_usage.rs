#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessUsage {
    cpu_milliseconds: f64,
    largest_process_kilobytes: u64,
}

impl ProcessUsage {
    pub fn cpu_milliseconds(&self) -> f64 {
        self.cpu_milliseconds
    }

    pub fn largest_process_kilobytes(&self) -> u64 {
        self.largest_process_kilobytes
    }

    pub fn followed_by(self, next: Self) -> Self {
        Self {
            cpu_milliseconds: self.cpu_milliseconds + next.cpu_milliseconds,
            largest_process_kilobytes: self
                .largest_process_kilobytes
                .max(next.largest_process_kilobytes),
        }
    }
}

impl From<libc::rusage> for ProcessUsage {
    fn from(usage: libc::rusage) -> Self {
        let milliseconds =
            |time: libc::timeval| time.tv_sec as f64 * 1_000.0 + time.tv_usec as f64 / 1_000.0;
        Self {
            cpu_milliseconds: milliseconds(usage.ru_utime) + milliseconds(usage.ru_stime),
            largest_process_kilobytes: u64::try_from(usage.ru_maxrss).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_in_sequence_add_their_cpu_and_keep_the_largest_process() {
        let check = ProcessUsage {
            cpu_milliseconds: 54.0,
            largest_process_kilobytes: 16_000,
        };
        let test = ProcessUsage {
            cpu_milliseconds: 1_346.0,
            largest_process_kilobytes: 230_000,
        };
        let cycle = ProcessUsage {
            cpu_milliseconds: 1_400.0,
            largest_process_kilobytes: 230_000,
        };
        assert_eq!(check.followed_by(test), cycle);
        assert_eq!(test.followed_by(check), cycle);
    }
}
