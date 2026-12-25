//! Upstream manager.rs reduced to what the drivers use, for Desktopus. See VENDORED.md.

pub const APEX_3_TKL: u16 = 0x1622;
/// Recognized but not supported yet: never opened, see issue #9.
pub const APEX_3: u16 = 0x161A;

/// What tells one unit of a model from another of the same model: its serial number, hashed with the model's USB ids so
/// that it is never kept, logged or shown as it is (the notes of unfinished save tests keep it, see the app's
/// save_test.rs). `None` when the device gives no serial number that tells units apart: none, shorter than 4
/// characters, one character over and over (cheap devices give "000000" or "1111" to every unit), or with no digit at
/// all (a name such as "Receiver" or the product's own, given to every unit).
pub fn unit_serial(vendor_id: u16, product_id: u16, serial: Option<&str>) -> Option<String> {
    let serial = serial?.trim();
    let first = serial.chars().next()?;
    if serial.chars().count() < 4 || serial.chars().all(|c| c == first) || !serial.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let digest = sha256(format!("perihub-unit:{vendor_id:04x}:{product_id:04x}:{serial}").as_bytes());
    Some(digest.iter().take(8).map(|b| format!("{b:02x}")).collect())
}

/// SHA-256, for [`unit_serial`].
fn sha256(data: &[u8]) -> [u8; 32] {
    use sha2::Digest as _;
    sha2::Sha256::digest(data).into()
}
