//! Reading monitor names out of an EDID block.
//!
//! Linux exposes the raw EDID of every connected monitor in
//! `/sys/class/drm/*/edid`, which is where the friendly name comes from. (Windows gets
//! the same information through the CCD API instead.)

/// The `0xFC` descriptor holds the monitor name, e.g. `DELL U2720Q`.
pub fn monitor_name(edid: &[u8]) -> Option<String> {
    for offset in [54usize, 72, 90, 108] {
        let descriptor = edid.get(offset..offset + 18)?;
        if descriptor[0..3] != [0, 0, 0] || descriptor[3] != 0xFC {
            continue;
        }
        let text: String = descriptor[5..18]
            .iter()
            .take_while(|byte| **byte != 0x0A && **byte != 0)
            .map(|byte| *byte as char)
            .collect();
        let text = text.trim().to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

/// `AOC 3202` from the manufacturer id and product code, when there is no name descriptor.
pub fn manufacturer_model(edid: &[u8]) -> Option<String> {
    let manufacturer = u16::from_be_bytes([*edid.get(8)?, *edid.get(9)?]);
    let letters = [
        (manufacturer >> 10) & 0x1F,
        (manufacturer >> 5) & 0x1F,
        manufacturer & 0x1F,
    ];
    if letters.iter().any(|value| !(1..=26).contains(value)) {
        return None;
    }
    let brand: String = letters
        .iter()
        .map(|value| (b'A' + (*value as u8) - 1) as char)
        .collect();
    let product = u16::from_le_bytes([*edid.get(10)?, *edid.get(11)?]);
    Some(format!("{brand} {product:04X}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edid_with_name(name: &str) -> Vec<u8> {
        let mut edid = vec![0u8; 128];
        edid[8] = 0x04;
        edid[9] = 0x69;
        let mut descriptor = [0u8; 18];
        descriptor[3] = 0xFC;
        let bytes = name.as_bytes();
        let length = bytes.len().min(13);
        descriptor[5..5 + length].copy_from_slice(&bytes[..length]);
        descriptor[5 + length] = 0x0A;
        edid[54..72].copy_from_slice(&descriptor);
        edid
    }

    #[test]
    fn reads_the_monitor_name_descriptor() {
        assert_eq!(
            monitor_name(&edid_with_name("DELL U2720Q")).as_deref(),
            Some("DELL U2720Q")
        );
        assert_eq!(
            monitor_name(&edid_with_name("L27q-4A")).as_deref(),
            Some("L27q-4A")
        );
    }

    #[test]
    fn falls_back_to_manufacturer_and_product_code() {
        let mut edid = vec![0u8; 128];
        edid[8] = 0x04;
        edid[9] = 0x69;
        edid[10] = 0x02;
        edid[11] = 0x32;
        assert_eq!(manufacturer_model(&edid).as_deref(), Some("ACI 3202"));
        assert_eq!(monitor_name(&edid), None);
    }

    #[test]
    fn ignores_short_or_blank_blocks() {
        assert_eq!(monitor_name(&[0u8; 20]), None);
        assert_eq!(monitor_name(&edid_with_name("   ")), None);
        assert_eq!(manufacturer_model(&[0u8; 4]), None);
    }
}
