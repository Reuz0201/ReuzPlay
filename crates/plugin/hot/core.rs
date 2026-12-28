mod abi;
mod logic;

#[unsafe(no_mangle)]
pub extern "C" fn reuzplay_abi() -> u64 {
    abi::abi()
}

#[unsafe(no_mangle)]
pub extern "C" fn reuzplay_frame(frame: &mut abi::Frame) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        frame.data = logic::publish(frame.data, frame.head, frame.cabin, frame.known.then_some(frame.camera));
    }))
    .is_ok()
}
