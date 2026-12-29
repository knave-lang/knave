use crate::types::open_write::OpenWrite;

pub(in crate::types) trait OpenWrites {
    fn defer_open_write(&mut self, write: OpenWrite);
}
