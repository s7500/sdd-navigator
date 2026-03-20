// @req SCS-SCAN-002

/// Language extension → comment prefix mapping.
/// Defined ONCE here; consumed by `annotations.rs`.
pub const LANGUAGE_MAP: &[(&str, &str)] = &[
    ("rs", "//"),
    ("ts", "//"),
    ("js", "//"),
    ("go", "//"),
    ("dart", "//"),
    ("py", "#"),
];

pub fn is_supported_extension(extension: &str) -> bool {
    LANGUAGE_MAP.iter().any(|(ext, _)| *ext == extension)
}
