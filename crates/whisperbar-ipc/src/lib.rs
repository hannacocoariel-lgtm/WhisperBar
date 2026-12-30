//! Längenpräfixiertes Worker-Protokoll für lokale stdin/stdout-Pipes.
//! Es öffnet weder Sockets noch Netzwerkports.

use std::io::{self, Read, Write};

pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
const HEADER_BYTES: usize = 4;

#[derive(Debug)]
pub enum FrameError {
    Io(io::Error),
    TooLarge { length: usize, maximum: usize },
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "IPC I/O-Fehler: {error}"),
            Self::TooLarge { length, maximum } => {
                write!(
                    formatter,
                    "IPC-Nachricht mit {length} Bytes überschreitet das Limit von {maximum} Bytes"
                )
            }
        }
    }
}

impl std::error::Error for FrameError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::TooLarge { .. } => None,
        }
    }
}

impl From<io::Error> for FrameError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> Result<(), FrameError> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge {
            length: payload.len(),
            maximum: MAX_FRAME_BYTES,
        });
    }
    let length = u32::try_from(payload.len()).map_err(|_| FrameError::TooLarge {
        length: payload.len(),
        maximum: MAX_FRAME_BYTES,
    })?;
    writer.write_all(&length.to_be_bytes())?;
    writer.write_all(payload)?;
    Ok(())
}

pub fn read_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, FrameError> {
    let mut header = [0_u8; HEADER_BYTES];
    reader.read_exact(&mut header)?;
    let length = u32::from_be_bytes(header) as usize;
    if length > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge {
            length,
            maximum: MAX_FRAME_BYTES,
        });
    }
    let mut payload = vec![0_u8; length];
    reader.read_exact(&mut payload)?;
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frame_round_trip_preserves_utf8_bytes() {
        let expected = "Grüße 👋".as_bytes();
        let mut wire = Vec::new();
        write_frame(&mut wire, expected).unwrap();
        assert_eq!(&wire[..4], &(expected.len() as u32).to_be_bytes());
        assert_eq!(read_frame(&mut Cursor::new(wire)).unwrap(), expected);
    }

    #[test]
    fn empty_frame_is_valid() {
        let mut wire = Vec::new();
        write_frame(&mut wire, &[]).unwrap();
        assert_eq!(
            read_frame(&mut Cursor::new(wire)).unwrap(),
            Vec::<u8>::new()
        );
    }

    #[test]
    fn oversized_writer_payload_is_rejected() {
        let oversized = vec![0_u8; MAX_FRAME_BYTES + 1];
        let error = write_frame(&mut Vec::new(), &oversized).unwrap_err();
        assert!(matches!(error, FrameError::TooLarge { .. }));
    }

    #[test]
    fn oversized_reader_header_is_rejected_without_allocating_payload() {
        let oversized = (MAX_FRAME_BYTES as u32 + 1).to_be_bytes();
        let error = read_frame(&mut Cursor::new(oversized)).unwrap_err();
        assert!(matches!(error, FrameError::TooLarge { .. }));
    }

    #[test]
    fn truncated_payload_is_an_io_error() {
        let wire = [0, 0, 0, 3, b'a'];
        assert!(matches!(
            read_frame(&mut Cursor::new(wire)),
            Err(FrameError::Io(_))
        ));
    }
}
