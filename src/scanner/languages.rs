// @req SCS-SCAN-002

pub const SUPPORTED_EXTENSIONS: &[&str] = &["rs", "ts", "js", "go", "dart", "py"];

pub const TEST_PATH_SEGMENTS: &[&str] = &["/tests/", "tests/", "/test/"];
pub const TEST_FILE_NAME_PREFIXES: &[&str] = &["test_"];
pub const TEST_FILE_NAME_SUBSTRINGS: &[&str] = &["_test.", ".test.", "_spec."];

pub fn is_supported_extension(extension: &str) -> bool {
    SUPPORTED_EXTENSIONS.contains(&extension)
}
