//! Length-prefixed text framing of the relay transport.
//!
//! Every message is a 4-byte big-endian payload length followed by the UTF-8
//! RON text. The stream is reliable and ordered, so frames arrive in send
//! order; there are no acknowledgments at this level.

use std::io::{self, Read, Write};

use crate::protocol::MAX_MESSAGE_BYTES;

/// Size of the length prefix in bytes.
pub const LENGTH_BYTES: usize = 4;

/// Failure while reading a frame.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// The underlying stream failed.
    #[error("i/o error: {0}")]
    Io(#[from] io::Error),
    /// The declared payload exceeds the message limit.
    #[error("message of {0} bytes exceeds the limit")]
    TooLarge(usize),
    /// The payload is not valid UTF-8.
    #[error("message is not valid UTF-8")]
    NotUtf8,
}

/// Reads one frame; `Ok(None)` on a clean end of stream.
pub fn read_frame(reader: &mut impl Read) -> Result<Option<String>, FrameError> {
    let mut header = [0u8; LENGTH_BYTES];
    match reader.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    let length = u32::from_be_bytes(header) as usize;
    if length > MAX_MESSAGE_BYTES {
        return Err(FrameError::TooLarge(length));
    }
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload)?;
    let text = String::from_utf8(payload).map_err(|_| FrameError::NotUtf8)?;
    Ok(Some(text))
}

/// Writes one frame and flushes it.
pub fn write_frame(writer: &mut impl Write, text: &str) -> io::Result<()> {
    let length = u32::try_from(text.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "message too long"))?;
    writer.write_all(&length.to_be_bytes())?;
    writer.write_all(text.as_bytes())?;
    writer.flush()
}

#[cfg(test)]
#[path = "../tests/unit/wire.rs"]
mod tests;
