// @req SCS-SCAN-002

pub const SUPPORTED_EXTENSIONS: &[&str] = &["rs", "ts", "js", "go", "dart", "py"];

pub fn is_supported_extension(extension: &str) -> bool {
    SUPPORTED_EXTENSIONS.contains(&extension)
}
