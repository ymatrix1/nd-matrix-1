//! Which library files are laid out first. The two block tables hold only part of a factory bank
//! (`docs/research/lle-flash-reads.md` s1), so a program whose sample sorts late has no sample
//! behind it. `NS4_LLE_FLASH_FIRST` (opt-in, default unset) names the files to place first.

/// Environment variable: file name fragments separated by `|`, case sensitive.
pub const FIRST_ENV: &str = "NS4_LLE_FLASH_FIRST";

/// The fragments from the environment (empty when unset).
pub fn first_from_env() -> String {
    std::env::var(FIRST_ENV).unwrap_or_default()
}

/// Moves the entries whose name contains one of the `|` separated fragments of `first` to the
/// front. Both groups keep their archive order, so an empty `first` changes nothing.
pub fn put_first<T>(entries: &mut [T], first: &str, name: impl Fn(&T) -> &str) {
    let wanted: Vec<&str> = first.split('|').filter(|f| !f.is_empty()).collect();
    entries.sort_by_key(|e| !wanted.iter().any(|f| name(e).contains(f)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_files_move_to_the_front_and_the_rest_keep_their_order() {
        assert_eq!(FIRST_ENV, "NS4_LLE_FLASH_FIRST");
        let order = |first: &str| {
            let mut v = vec!["a/Choir Ah", "b/Bells", "c/Choir Mm", "d/Wine"];
            put_first(&mut v, first, |s| s);
            v
        };
        assert_eq!(order(""), ["a/Choir Ah", "b/Bells", "c/Choir Mm", "d/Wine"]);
        assert_eq!(
            order("Wine"),
            ["d/Wine", "a/Choir Ah", "b/Bells", "c/Choir Mm"]
        );
        assert_eq!(
            order("Wine|Bells|"),
            ["b/Bells", "d/Wine", "a/Choir Ah", "c/Choir Mm"]
        );
    }
}
