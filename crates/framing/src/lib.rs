use serde::{Serialize, de::DeserializeOwned};

pub const HEADER_LEN: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    TooShort { got: usize },
    WrongSchema { found: [u8; 8], expected: [u8; 8] },
    UnknownVersion { found: u16, expected: u16 },
    Malformed,
    Encode,
}

pub fn frame<T: Serialize>(magic: [u8; 8], version: u16, value: &T) -> Result<Vec<u8>, FrameError> {
    let payload = postcard::to_allocvec(value).map_err(|_| FrameError::Encode)?;
    let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
    bytes.extend_from_slice(&magic);
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub fn unframe<T: DeserializeOwned>(
    magic: [u8; 8],
    version: u16,
    bytes: &[u8],
) -> Result<T, FrameError> {
    let (found, payload) = split(magic, bytes)?;
    decode(found, version, payload)
}

pub fn peek(magic: [u8; 8], bytes: &[u8]) -> Result<u16, FrameError> {
    split(magic, bytes).map(|(version, _)| version)
}

pub fn split(magic: [u8; 8], bytes: &[u8]) -> Result<(u16, &[u8]), FrameError> {
    if bytes.len() < HEADER_LEN {
        return Err(FrameError::TooShort { got: bytes.len() });
    }
    let found: [u8; 8] = bytes[..8].try_into().expect("checked header length");
    if found != magic {
        return Err(FrameError::WrongSchema {
            found,
            expected: magic,
        });
    }
    Ok((
        u16::from_le_bytes([bytes[8], bytes[9]]),
        &bytes[HEADER_LEN..],
    ))
}

pub fn split_or_legacy(magic: [u8; 8], bytes: &[u8]) -> Result<(u16, &[u8]), FrameError> {
    if bytes.starts_with(&magic) {
        split(magic, bytes)
    } else {
        Ok((0, bytes))
    }
}

pub fn unframe_or_legacy<T: DeserializeOwned>(
    magic: [u8; 8],
    version: u16,
    bytes: &[u8],
) -> Result<T, FrameError> {
    let (found, payload) = split_or_legacy(magic, bytes)?;
    decode(found, version, payload)
}

fn decode<T: DeserializeOwned>(found: u16, expected: u16, payload: &[u8]) -> Result<T, FrameError> {
    if found != expected {
        return Err(FrameError::UnknownVersion { found, expected });
    }
    postcard::from_bytes(payload).map_err(|_| FrameError::Malformed)
}

#[cfg(test)]
mod tests;
