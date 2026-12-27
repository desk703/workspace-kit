use std::path::PathBuf;

/// The harness sets both values together. An invalid candidate is a test
/// infrastructure failure and can never fall back to the built executable.
pub fn candidate() -> PathBuf {
    match std::env::var_os("WK_TEST_BINARY") {
        Some(file) => {
            let file = PathBuf::from(file);
            assert!(
                file.is_absolute() && file.is_file(),
                "invalid WK_TEST_BINARY"
            );
            assert!(
                std::env::var("WK_TEST_VERSION").is_ok_and(|s| !s.is_empty()),
                "missing candidate version"
            );
            file
        }
        None => env!("CARGO_BIN_EXE_wk").into(),
    }
}
pub fn expected_version() -> String {
    if std::env::var_os("WK_TEST_BINARY").is_some() {
        std::env::var("WK_TEST_VERSION").expect("missing candidate version")
    } else {
        option_env!("WK_VERSION").unwrap_or("dev").to_owned()
    }
}
