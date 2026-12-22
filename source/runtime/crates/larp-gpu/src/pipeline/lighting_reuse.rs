//! Validated lighting compute variants for the native Windows RX 6600 path.
//!
//! The full original DXIL digest protects the translated resource interface.
//! Each embedded variant only consolidates reads of immutable descriptor indices.

pub(super) fn matching_variant(hash: &str, original: &[u8]) -> Option<&'static [u8]> {
    let (digest, variant): (&str, &[u8]) = match hash {
        "2dc364df5d3278b8" => ("634505b42237e51889af43d97a03e6290b80c3acc4583fe55330f641fc0756ce", include_bytes!("lighting_variants/2dc364df5d3278b8.dxil")),
        "34fb51b8a0312e82" => ("f9b7ffa98dff4e04facef83784534f339909e80aadb894b273aec6c63911e539", include_bytes!("lighting_variants/34fb51b8a0312e82.dxil")),
        "39f0e9aeb156a61c" => ("fb50938138e3721dbab73cbd8a940ad9d959a5ce69a454d00f6b851ae0229c89", include_bytes!("lighting_variants/39f0e9aeb156a61c.dxil")),
        "71883e40620a567a" => ("4a9b6f11389c79c3a2c8494099cf5142edcda420e0b8ed2892cdc4917f26860b", include_bytes!("lighting_variants/71883e40620a567a.dxil")),
        "922e1d0ee1e19a85" => ("1abea5585fc83f1206929489dbee5676c94c16921c69effecdaef1c796de4403", include_bytes!("lighting_variants/922e1d0ee1e19a85.dxil")),
        "940c2635dc1312f4" => ("1dea0139440694aef23b57b0522bfbe0ac9e5d90fe5bf3587ea3ca0d12a0792d", include_bytes!("lighting_variants/940c2635dc1312f4.dxil")),
        _ => return None,
    };
    (blake3::hash(original).to_hex().as_str() == digest).then_some(variant)
}
