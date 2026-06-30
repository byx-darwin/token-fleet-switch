/// Normalize an exception message before computing the dedup signature.
///
/// Currently returns the message unchanged. Full normalization logic
/// (removing IDs, timestamps, paths, etc.) will be implemented in Task 5.
#[must_use]
pub fn normalize_message(msg: &str) -> String {
    msg.to_string()
}
