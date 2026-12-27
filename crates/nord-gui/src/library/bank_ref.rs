//! Where a sound bank picked by hand comes from, as one string the DAW project stores: an entry
//! of the primary backup, an entry of a merged bank, or a file opened on its own (drop or file
//! dialog).

use std::path::Path;

/// Between a merged bank's file and its entry; neither a path nor an archive name holds one.
const SEP: char = '\n';

/// A stored bank reference.
#[derive(Debug, PartialEq, Eq)]
pub enum BankRef<'a> {
    /// An entry of the primary backup, by archive name (never an absolute path).
    Entry(&'a str),
    /// An entry of another `.ns4b`, by its real archive name.
    Merged { bank: &'a Path, entry: &'a str },
    /// A `.npno`, `.sfz` or `.nsmp4` file.
    File(&'a Path),
}

impl<'a> BankRef<'a> {
    pub fn parse(stored: &'a str) -> Self {
        match stored.split_once(SEP) {
            Some((bank, entry)) => Self::Merged {
                bank: Path::new(bank),
                entry,
            },
            None if Path::new(stored).is_absolute() => Self::File(Path::new(stored)),
            None => Self::Entry(stored),
        }
    }

    /// The stored form of `entry` of the merged bank at `bank`.
    pub fn merged(bank: &Path, entry: &str) -> String {
        format!("{}{SEP}{entry}", bank.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_forms_are_told_apart() {
        let bank = std::env::temp_dir().join("b.ns4b");
        let stored = BankRef::merged(&bank, "Piano/G/A.npno");
        assert_eq!(
            BankRef::parse(&stored),
            BankRef::Merged {
                bank: &bank,
                entry: "Piano/G/A.npno"
            }
        );
        let file = std::env::temp_dir().join("A.npno");
        let stored = file.display().to_string();
        assert_eq!(BankRef::parse(&stored), BankRef::File(&file));
        assert_eq!(
            BankRef::parse("Piano/G/A.npno"),
            BankRef::Entry("Piano/G/A.npno")
        );
    }
}
