/// Encodes a Rust string slice as a null-terminated UTF-16 vector for Win32 wide APIs.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
