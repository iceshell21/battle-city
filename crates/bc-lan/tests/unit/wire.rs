use std::io::Cursor;

use super::*;

#[test]
fn test_round_trip_in_order() {
    let mut buffer = Vec::new();
    write_frame(&mut buffer, "first").expect("write");
    write_frame(&mut buffer, "second").expect("write");
    let mut cursor = Cursor::new(buffer);
    assert_eq!(
        read_frame(&mut cursor).expect("read"),
        Some(String::from("first"))
    );
    assert_eq!(
        read_frame(&mut cursor).expect("read"),
        Some(String::from("second"))
    );
    assert_eq!(read_frame(&mut cursor).expect("read"), None);
}

#[test]
fn test_empty_stream_is_clean_end() {
    let mut cursor = Cursor::new(Vec::new());
    assert_eq!(read_frame(&mut cursor).expect("read"), None);
}

#[test]
fn test_too_large_is_rejected() {
    let mut buffer = ((MAX_MESSAGE_BYTES + 1) as u32).to_be_bytes().to_vec();
    buffer.extend_from_slice(&[0u8; 8]);
    let mut cursor = Cursor::new(buffer);
    assert!(matches!(
        read_frame(&mut cursor),
        Err(FrameError::TooLarge(_))
    ));
}

#[test]
fn test_invalid_utf8_is_rejected() {
    let mut buffer = 2u32.to_be_bytes().to_vec();
    buffer.extend_from_slice(&[0xff, 0xfe]);
    let mut cursor = Cursor::new(buffer);
    assert!(matches!(read_frame(&mut cursor), Err(FrameError::NotUtf8)));
}

#[test]
fn test_truncated_payload_is_an_io_error() {
    let mut buffer = 4u32.to_be_bytes().to_vec();
    buffer.extend_from_slice(b"ab");
    let mut cursor = Cursor::new(buffer);
    assert!(matches!(read_frame(&mut cursor), Err(FrameError::Io(_))));
}
