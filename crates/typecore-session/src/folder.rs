//! What a product keeps in a document folder ([`DocumentFolder`]): the folder that holds the
//! write lock, the watch's socket and the history, the hidden files a document reads, and the
//! app data folder's name, whose lower case starts the names a browser keeps a document under.

/// What a product keeps in a document folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentFolder {
    /// The folder inside a document folder that holds the write lock, the socket and the
    /// history.
    pub document_dir: &'static str,
    /// The hidden files a document reads, by document path; every other hidden entry is left
    /// out of its files.
    pub kept: &'static [&'static str],
    /// The app data folder's name of the product's apps (their identity's `data_folder`), which
    /// the names a browser keeps a document under start with ([`DocumentFolder::storage_prefix`]).
    pub data_folder: &'static str,
}

impl DocumentFolder {
    /// The write lock's file, by its path under the document folder.
    #[must_use]
    pub fn lock_file(&self) -> String {
        format!("{}/lock", self.document_dir)
    }

    /// What the names a browser keeps a document under start with: the app data folder's name
    /// in ASCII lower case. It names the private folder of the origin private file system
    /// itself, and starts the folder's lock name ([`DocumentFolder::lock_name`]) and the lock
    /// holder's key ([`DocumentFolder::holder_key`]).
    #[must_use]
    pub fn storage_prefix(&self) -> String {
        self.data_folder.to_ascii_lowercase()
    }

    /// The Web Locks name of the folder `name` of `kind` (`local` or `private`).
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn lock_name(&self, kind: &str, name: &str) -> String {
        format!("{}-deck:{kind}:{name}", self.storage_prefix())
    }

    /// The local storage key the holder of the lock named `lock` is recorded under.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn holder_key(&self, lock: &str) -> String {
        format!("{}-lock-holder:{lock}", self.storage_prefix())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names a browser keeps a document under, each from the app data folder's name.
    #[test]
    fn the_browser_names_start_with_the_lower_case_app_data_folder() {
        let folder = DocumentFolder {
            document_dir: ".type-app",
            kept: &[],
            data_folder: "TypeApp",
        };
        assert_eq!(folder.storage_prefix(), "typeapp");
        assert_eq!(folder.lock_name("local", "q3"), "typeapp-deck:local:q3");
        assert_eq!(folder.lock_name("private", "q3"), "typeapp-deck:private:q3");
        assert_eq!(
            folder.holder_key("typeapp-deck:local:q3"),
            "typeapp-lock-holder:typeapp-deck:local:q3"
        );
        assert_eq!(folder.lock_file(), ".type-app/lock");
    }
}
