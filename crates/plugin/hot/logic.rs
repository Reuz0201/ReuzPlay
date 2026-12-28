//! Pure per-frame logic shared by the built-in fallback and the replaceable DLL.
//! No callbacks, threads or retained references may outlive publish().
use westplay_shared::Telemetry;

pub fn publish(mut frame: Telemetry, head: [f32; 3], cabin: [f32; 3], camera: Option<[f32; 3]>) -> Telemetry {
    frame.head_x += head[0];
    frame.head_y += head[1];
    frame.head_z += head[2];
    frame.camera_known = camera.is_some();
    [frame.camera_x, frame.camera_y, frame.camera_z] = camera.unwrap_or_default();
    [frame.cabin_x, frame.cabin_y, frame.cabin_z] = cabin;
    frame
}
