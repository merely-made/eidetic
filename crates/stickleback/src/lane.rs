pub fn lane_id(kind: &str, space: [u8; 32]) -> String {
    let hex: String = space.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{kind}/{hex}")
}

#[derive(Debug, thiserror::Error)]
pub enum JoinError {
    #[error("logsync spawn: {0}")]
    Spawn(String),
    #[error("logsync stream: {0}")]
    Stream(String),
    #[error("logsync subscribe: {0}")]
    Subscribe(String),
    #[error("publish: {0}")]
    Publish(String),
    #[error("logsync shutdown: {0}")]
    Shutdown(String),
}
