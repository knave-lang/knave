use crate::types::collections::OpenWrite;

pub(in crate::types) trait OpenWrites {
    fn defer_open_write(&mut self, write: OpenWrite);
}
