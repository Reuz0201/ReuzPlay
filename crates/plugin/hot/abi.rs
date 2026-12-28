use westplay_shared::Telemetry;

#[repr(C)]
pub struct Frame {
    pub data: Telemetry,
    pub head: [f32; 3],
    pub cabin: [f32; 3],
    pub camera: [f32; 3],
    pub known: bool,
}

// Both builds must agree on the entire source of the C layout, even for equal-size edits.
pub fn abi() -> u64 {
    let mut tag = std::mem::size_of::<Frame>() as u64;
    for byte in include_bytes!("abi.rs").iter().chain(include_bytes!("../../shared/src/lib.rs")) {
        tag = tag.wrapping_mul(16777619) ^ u64::from(*byte);
    }
    tag
}
