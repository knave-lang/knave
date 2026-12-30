pub struct GatedCounters;

impl GatedCounters {
    pub const ALLOCATED_BYTES: &'static str = "allocator.allocated_bytes";
    pub const ALLOCATIONS: &'static str = "allocator.allocations";
    pub const PEAK_LIVE_BYTES: &'static str = "allocator.peak_live_bytes";
    pub const NAMES: [&'static str; 3] = [
        Self::ALLOCATED_BYTES,
        Self::ALLOCATIONS,
        Self::PEAK_LIVE_BYTES,
    ];

    pub fn listed() -> String {
        let quoted = Self::NAMES.map(|counter| format!("`{counter}`"));
        let [leading @ .., last] = &quoted;
        format!("{} or {last}", leading.join(", "))
    }
}
