pub mod assets;
pub mod protocol;
pub mod qr;
pub mod server;

pub use protocol::{PROTOCOL_VERSION, RemoteCommand, RemoteState, RemoteTrack, map_remote_command};
pub use qr::{
    constant_time_eq, detect_device_name, detect_lan_ipv4, generate_token, render_qr_rgba,
};
pub use server::{ConnectHandle, ConnectServer};
