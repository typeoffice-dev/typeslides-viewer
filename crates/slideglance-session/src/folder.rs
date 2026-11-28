//! What a product keeps in a document folder ([`DocumentFolder`]): the folder that holds the
//! write lock, the watch's socket and the history, the hidden files a document reads, and the
//! prefix of the names a browser keeps a document under.

/// What a product keeps in a document folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentFolder {
    /// The folder inside a document folder that holds the write lock, the socket and the
    /// history.
    pub document_dir: &'static str,
    /// The hidden files a document reads, by document path; every other hidden entry is left
    /// out of its files.
    pub kept: &'static [&'static str],
    /// What the names a browser keeps a document under start with: the private folder, the
    /// lock holder's key and the folder's keys.
    pub storage_prefix: &'static str,
}

impl DocumentFolder {
    /// The write lock's file, by its path under the document folder.
    #[must_use]
    pub fn lock_file(&self) -> String {
        format!("{}/lock", self.document_dir)
    }
}
