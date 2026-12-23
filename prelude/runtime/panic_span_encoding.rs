pub struct PanicSpanEncoding;

impl PanicSpanEncoding {
    pub const PAYLOAD_BITS: usize = 5;
    pub const CONTINUES: usize = 1 << Self::PAYLOAD_BITS;
    pub const FIRST_SYMBOL: u8 = b'#';
    pub const ARITHMETIC: usize = 1;
    pub const INDEX: usize = 2;
    pub const CALL: usize = 4;
}
