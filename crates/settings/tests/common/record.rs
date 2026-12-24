//! The record of an unfinished change of the settings, written by the tests as the product's own
//! FileStorage writes it (crates/settings/src/files.rs, Change): one JSON object whose list
//! `changes` names each file, where what it held before stands, and where its new text waits.

use std::fs;
use std::path::{Path, PathBuf};

use super::json::quoted;

/// The record of a change that ended in its middle.
pub const OPEN_RECORD: &str = "settings_step.open.json";
/// The record of the files of unfinished changes that could not be put back yet.
pub const LEFT_RECORD: &str = "settings_step.left.json";

/// The change of one file.
#[derive(Debug, Clone, Default)]
pub struct Changed {
    pub file: PathBuf,
    /// Where what it held before stands; none: it was not there.
    pub before: Option<PathBuf>,
    /// `before` is the name of a part kept aside or of a copy.
    pub aside: bool,
    /// Where its new text waited; none: the file is taken away.
    pub after: Option<PathBuf>,
}

impl Changed {
    /// The change of a file that was there, by the names the product gives.
    pub fn replaced(file: &Path) -> Self {
        Changed {
            before: Some(beside(file, "before-1")),
            ..Changed::added(file)
        }
    }

    /// The change that writes a file that was not there.
    pub fn added(file: &Path) -> Self {
        Changed {
            file: file.into(),
            before: None,
            aside: false,
            after: Some(beside(file, "after-1")),
        }
    }

    /// Does what the run did before it ended in the middle: the file away, and `text` in its place.
    pub fn done_with(&self, text: &str) {
        if let Some(before) = &self.before {
            fs::rename(&self.file, before).expect("the file moved away");
        }
        fs::write(&self.file, text).expect("the new text in its place");
    }
}

/// The name of a file with this word before its ending.
pub fn beside(file: &Path, word: &str) -> PathBuf {
    let name = file.file_name().and_then(|n| n.to_str()).expect("a name");
    let (stem, ending) = name.rsplit_once('.').expect("an ending");
    file.with_file_name(format!("{stem}.{word}.{ending}"))
}

/// The text of the record of these changes.
pub fn record_text(changes: &[Changed]) -> String {
    let path = |path: &Path| quoted(path.to_str().expect("a path in Unicode"));
    let one = |change: &Changed| {
        let mut members = vec![format!("\"file\":{}", path(&change.file))];
        if let Some(before) = &change.before {
            members.push(format!("\"before\":{}", path(before)));
        }
        members.push(format!("\"aside\":{}", change.aside));
        if let Some(after) = &change.after {
            members.push(format!("\"after\":{}", path(after)));
        }
        format!("{{{}}}", members.join(","))
    };
    let changes: Vec<String> = changes.iter().map(one).collect();
    format!("{{\"changes\":[{}]}}", changes.join(","))
}

/// Writes the open record of these changes in this directory.
pub fn write_record(directory: &Path, changes: &[Changed]) {
    fs::write(directory.join(OPEN_RECORD), record_text(changes)).expect("the record written");
}
