//! The document folder of a writing session in the browser (viewer.md 「웹의 쓰기 세션」): a folder the
//! person picked through the File System Access API ([`BrowserFolder::local`]) or a folder of the
//! origin private file system ([`BrowserFolder::private`]), read and written through one handle
//! type, and the Web Locks lock that keeps one writer per document in the browser.
//!
//! The session stays synchronous: it builds and keeps its history as everywhere, and notes the
//! files each change touched. What reaches the folder is asynchronous, so the host that runs the
//! session takes those writes (the product session's `take_writes`) and awaits them
//! ([`BrowserWrites::write`]) before it answers the job, and on a local folder reads what other
//! programs changed (the product session's `outside_poll`, [`BrowserPoll::read`]) every
//! [`crate::QUIET`] while it is idle.
//!
//! Bound: one modification time and size per file of the folder; the paths a change touched until
//! the host takes them; the lock and its holder record while the session lives.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use js_sys::{
    Array, AsyncIterator, Date, Error as JsError, Function, Object, Promise, Reflect, Uint8Array,
};
use typecore_doc::{Files, skipped_in_deck_folder};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    File, FileSystemDirectoryHandle, FileSystemFileHandle, FileSystemGetDirectoryOptions,
    FileSystemGetFileOptions, FileSystemHandle, FileSystemHandleKind, FileSystemRemoveOptions,
    FileSystemWritableFileStream, window,
};

use crate::error::SessionError;
use crate::folder::DocumentFolder;
use crate::lock::Holder;

#[wasm_bindgen]
extern "C" {
    /// `navigator.locks.request(name, options, callback)`, which web-sys offers only behind its
    /// unstable cfg.
    #[wasm_bindgen(js_namespace = ["navigator", "locks"], js_name = request)]
    fn request_lock(name: &str, options: &JsValue, callback: &Function) -> Promise;
}

/// Where a document folder lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A folder the person picked: other programs may change it.
    Local,
    /// A folder of the origin private file system: this tab's session alone writes it.
    Private,
}

/// A document folder in the browser, with the modification time and size of each file as the
/// session last read or wrote it.
#[derive(Clone)]
pub struct BrowserFolder {
    handle: FileSystemDirectoryHandle,
    /// What the product keeps in the folder and the names it keeps it under.
    folder: DocumentFolder,
    kind: Kind,
    name: String,
    modified: Rc<RefCell<BTreeMap<String, Mark>>>,
}

impl BrowserFolder {
    /// The document folder the person picked (`showDirectoryPicker`); other programs and other
    /// browsers may change it, and the session reads their changes.
    pub fn local(handle: FileSystemDirectoryHandle, folder: &DocumentFolder) -> BrowserFolder {
        let name = handle.unchecked_ref::<FileSystemHandle>().name();
        BrowserFolder {
            handle,
            folder: *folder,
            kind: Kind::Local,
            name,
            modified: Rc::default(),
        }
    }

    /// The document folder `name` of the origin private file system, made when it is missing.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the folder.
    pub async fn private(
        name: &str,
        folder: &DocumentFolder,
    ) -> Result<BrowserFolder, SessionError> {
        let root = private_root(folder).await?;
        let handle = directory(&root, name, true, name).await?;
        Ok(BrowserFolder {
            handle,
            folder: *folder,
            kind: Kind::Private,
            name: name.to_owned(),
            modified: Rc::default(),
        })
    }

    /// The names of the document folders of the origin private file system, in name order: the
    /// documents the browser holds for a person whose browser has no folder access.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the file system or its listing.
    pub async fn private_names(folder: &DocumentFolder) -> Result<Vec<String>, SessionError> {
        let root = private_root(folder).await?;
        let private_root_name = folder.storage_prefix;
        let entries: AsyncIterator = root.entries();
        let mut names = Vec::new();
        loop {
            let next = JsFuture::from(entries.next().map_err(|e| browser(private_root_name, &e))?)
                .await
                .map_err(|e| browser(private_root_name, &e))?;
            if Reflect::get(&next, &"done".into())
                .ok()
                .and_then(|d| d.as_bool())
                .unwrap_or(true)
            {
                break;
            }
            let pair: Array = Reflect::get(&next, &"value".into())
                .map_err(|e| browser(private_root_name, &e))?
                .unchecked_into();
            let handle: FileSystemHandle = pair.get(1).unchecked_into();
            let name = pair.get(0).as_string().unwrap_or_default();
            if handle.kind() == FileSystemHandleKind::Directory && !name.starts_with('.') {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    /// Removes the document folder `name` of the origin private file system with every file in
    /// it, as an import that did not finish leaves it; a folder already gone is removed.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the removal.
    pub async fn remove_private(name: &str, folder: &DocumentFolder) -> Result<(), SessionError> {
        let root = private_root(folder).await?;
        let options = FileSystemRemoveOptions::new();
        options.set_recursive(true);
        match JsFuture::from(root.remove_entry_with_options(name, &options)).await {
            Ok(_) => Ok(()),
            Err(e) if is_not_found(&e) => Ok(()),
            Err(e) => Err(browser(name, &e)),
        }
    }

    /// The name of the folder.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The handle the folder is read and written through.
    pub fn handle(&self) -> &FileSystemDirectoryHandle {
        &self.handle
    }

    /// Writes `files` into the folder, as an import into a private folder does.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] naming the first file the browser refused.
    pub async fn put(&self, files: &Files) -> Result<(), SessionError> {
        for (path, bytes) in files {
            self.write(path, Some(bytes)).await?;
        }
        Ok(())
    }

    /// Every file of the folder by document path, as the product's folder reading reads a document
    /// folder from disk: hidden entries and `node_modules` left out, but for the hidden files
    /// its [`DocumentFolder`] keeps; records their modification times.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when a file or a folder cannot be read.
    pub async fn read_all(&self) -> Result<Files, SessionError> {
        let mut files = Files::new();
        let mut modified = BTreeMap::new();
        for (path, handle) in self.list().await? {
            let file = file_of(&handle, &path).await?;
            modified.insert(path.clone(), Mark::of(&file));
            files.insert(path.clone(), bytes_of(&file, &path).await?);
        }
        *self.modified.borrow_mut() = modified;
        Ok(files)
    }

    /// The name of the Web Locks lock of the document: the same folder always takes the same name,
    /// so two tabs writing one folder never miss each other; two folders of one name are taken
    /// for one, and the second is refused with the first named.
    fn lock_name(&self) -> String {
        let kind = match self.kind {
            Kind::Local => "local",
            Kind::Private => "private",
        };
        format!("{}-deck:{kind}:{}", self.folder.storage_prefix, self.name)
    }

    /// Every file of the folder with its handle, by document path.
    async fn list(&self) -> Result<Vec<(String, FileSystemFileHandle)>, SessionError> {
        let mut out = Vec::new();
        let mut folders = vec![(String::new(), self.handle.clone())];
        while let Some((prefix, folder)) = folders.pop() {
            let entries: AsyncIterator = folder.entries();
            loop {
                let next = JsFuture::from(entries.next().map_err(|e| browser(&prefix, &e))?)
                    .await
                    .map_err(|e| browser(&prefix, &e))?;
                if Reflect::get(&next, &"done".into())
                    .ok()
                    .and_then(|d| d.as_bool())
                    .unwrap_or(true)
                {
                    break;
                }
                let pair: Array = Reflect::get(&next, &"value".into())
                    .map_err(|e| browser(&prefix, &e))?
                    .unchecked_into();
                let name = pair.get(0).as_string().unwrap_or_default();
                if skipped_in_deck_folder(&name) {
                    continue;
                }
                let path = format!("{prefix}{name}");
                let handle: FileSystemHandle = pair.get(1).unchecked_into();
                match handle.kind() {
                    FileSystemHandleKind::Directory => {
                        folders.push((format!("{path}/"), handle.unchecked_into()));
                    }
                    _ => out.push((path, handle.unchecked_into())),
                }
            }
        }
        for kept in self.folder.kept {
            if let Some(handle) = self.kept_file(kept).await? {
                out.push(((*kept).to_owned(), handle));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(out)
    }

    /// The handle of the kept hidden file at the document path `path`, `None` when the folder holds
    /// no such file.
    async fn kept_file(&self, path: &str) -> Result<Option<FileSystemFileHandle>, SessionError> {
        let (Some(folder), name) = self.parent_of(path, false).await? else {
            return Ok(None);
        };
        match JsFuture::from(folder.get_file_handle(name)).await {
            Ok(handle) => Ok(Some(handle.unchecked_into())),
            Err(e) if is_not_found(&e) => Ok(None),
            Err(e) => Err(browser(path, &e)),
        }
    }

    /// Writes `bytes` at `path`, or removes the file at `path` for `None`, and records the
    /// modification time the browser gives the file.
    async fn write(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SessionError> {
        let (folder, name) = self.parent_of(path, bytes.is_some()).await?;
        let Some(bytes) = bytes else {
            if let Some(folder) = folder {
                // A file already gone is the removal asked for.
                let _ = JsFuture::from(folder.remove_entry(name)).await;
            }
            self.modified.borrow_mut().remove(path);
            return Ok(());
        };
        let folder = folder.ok_or_else(|| browser_message(path, "no folder"))?;
        let options = FileSystemGetFileOptions::new();
        options.set_create(true);
        let handle: FileSystemFileHandle =
            JsFuture::from(folder.get_file_handle_with_options(name, &options))
                .await
                .map_err(|e| browser(path, &e))?
                .unchecked_into();
        let stream: FileSystemWritableFileStream = JsFuture::from(handle.create_writable())
            .await
            .map_err(|e| browser(path, &e))?
            .unchecked_into();
        // The bytes are copied out of the module's memory first: a view of it may be read after
        // the call returns, when the memory has moved on (WebKit reads it so, and writes what
        // the memory holds by then).
        let written = stream
            .write_with_js_u8_array(&Uint8Array::from(bytes))
            .map_err(|e| browser(path, &e))?;
        JsFuture::from(written)
            .await
            .map_err(|e| browser(path, &e))?;
        JsFuture::from(stream.close())
            .await
            .map_err(|e| browser(path, &e))?;
        let file = file_of(&handle, path).await?;
        self.modified
            .borrow_mut()
            .insert(path.to_owned(), Mark::of(&file));
        Ok(())
    }

    /// The folder holding `path` and the file's name: made when `create`, `None` when it is
    /// missing and not made.
    async fn parent_of<'p>(
        &self,
        path: &'p str,
        create: bool,
    ) -> Result<(Option<FileSystemDirectoryHandle>, &'p str), SessionError> {
        let mut folder = self.handle.clone();
        let mut parts: Vec<&str> = path.split('/').collect();
        let name = parts.pop().unwrap_or(path);
        for part in parts {
            match directory(&folder, part, create, path).await {
                Ok(next) => folder = next,
                Err(_) if !create => return Ok((None, name)),
                Err(e) => return Err(e),
            }
        }
        Ok((Some(folder), name))
    }
}

/// What tells a file's content changed without reading it: its modification time and size. A
/// program that keeps a file's time but changes its length is still seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    at: f64,
    size: f64,
}

impl Mark {
    fn of(file: &File) -> Mark {
        Mark {
            at: file.last_modified(),
            size: file.size(),
        }
    }
}

/// The files a session changed and has not written yet, with the bytes it holds for them now,
/// `None` for a file it took out.
pub struct BrowserWrites {
    folder: BrowserFolder,
    files: Vec<(String, Option<Vec<u8>>)>,
}

/// Why writes did not reach the folder: the reason, and what the folder holds now at the paths
/// the session changed (a path that could not be read either is left out), which the session
/// takes back (the product session's `refuse_writes`).
pub struct WriteFailure {
    pub reason: SessionError,
    pub folder: BTreeMap<String, Option<Vec<u8>>>,
}

impl BrowserWrites {
    /// The paths to write.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(p, _)| p.as_str())
    }

    /// Writes every file into the folder, in path order.
    ///
    /// # Errors
    ///
    /// [`WriteFailure`] at the first file the browser refused, with what the folder holds at
    /// each path of the writes.
    pub async fn write(self) -> Result<(), WriteFailure> {
        for (path, bytes) in &self.files {
            if let Err(reason) = self.folder.write(path, bytes.as_deref()).await {
                let mut folder = BTreeMap::new();
                for (path, _) in &self.files {
                    if let Ok(now) = self.folder.read_one(path).await {
                        folder.insert(path.clone(), now);
                    }
                }
                return Err(WriteFailure { reason, folder });
            }
        }
        Ok(())
    }
}

impl BrowserFolder {
    /// The bytes of the file at `path`, `None` when the folder has none there.
    async fn read_one(&self, path: &str) -> Result<Option<Vec<u8>>, SessionError> {
        let (Some(folder), name) = self.parent_of(path, false).await? else {
            return Ok(None);
        };
        let handle = match JsFuture::from(folder.get_file_handle(name)).await {
            Ok(handle) => handle.unchecked_into::<FileSystemFileHandle>(),
            Err(_) => return Ok(None),
        };
        let file = file_of(&handle, path).await?;
        bytes_of(&file, path).await.map(Some)
    }
}

/// A look at what other programs changed in a local folder since the session last read or wrote
/// it.
pub struct BrowserPoll {
    folder: BrowserFolder,
}

impl BrowserPoll {
    /// The files whose modification time or size differs from the one recorded, with their
    /// bytes now,
    /// and `None` for the files recorded that the folder no longer has; records the times read.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the folder cannot be listed or a changed file read.
    pub async fn read(self) -> Result<BTreeMap<String, Option<Vec<u8>>>, SessionError> {
        let listed = self.folder.list().await?;
        let mut changed = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (path, handle) in listed {
            let file = file_of(&handle, &path).await?;
            let at = Mark::of(&file);
            seen.insert(path.clone());
            let known = self.folder.modified.borrow().get(&path).copied();
            if known == Some(at) {
                continue;
            }
            let bytes = bytes_of(&file, &path).await?;
            self.folder.modified.borrow_mut().insert(path.clone(), at);
            changed.insert(path, Some(bytes));
        }
        let gone: Vec<String> = self
            .folder
            .modified
            .borrow()
            .keys()
            .filter(|p| !seen.contains(*p))
            .cloned()
            .collect();
        for path in gone {
            self.folder.modified.borrow_mut().remove(&path);
            changed.insert(path, None);
        }
        Ok(changed)
    }
}

/// The document's Web Locks lock, held while it lives.
pub struct BrowserLock {
    /// Ends the lock's callback, which lets the lock go.
    release: Function,
    /// The local storage key of the holder record.
    key: String,
    /// The callback the lock runs, kept alive while the lock is held.
    _callback: Closure<dyn FnMut(JsValue) -> Promise>,
}

impl BrowserLock {
    /// Takes the lock of `folder` at once, or says who holds it.
    ///
    /// # Errors
    ///
    /// [`SessionError::Locked`] naming the holding tab as far as it left its record
    /// (its title and when it took the lock); [`SessionError::Browser`] when the browser has
    /// no Web Locks.
    pub async fn take(folder: &BrowserFolder) -> Result<BrowserLock, SessionError> {
        let name = folder.lock_name();
        // Answers whether the lock was granted; its own resolve ends the hold.
        let answer: Rc<RefCell<Option<Function>>> = Rc::default();
        let release: Rc<RefCell<Option<Function>>> = Rc::default();
        let granted = Promise::new(&mut |resolve, _| *answer.borrow_mut() = Some(resolve));
        let (told, held) = (Rc::clone(&answer), Rc::clone(&release));
        let callback = Closure::wrap(Box::new(move |lock: JsValue| {
            let got = !lock.is_null();
            if let Some(tell) = told.borrow_mut().take() {
                // A resolve function does not throw.
                let _ = tell.call1(&JsValue::NULL, &JsValue::from_bool(got));
            }
            match got {
                true => Promise::new(&mut |resolve, _| *held.borrow_mut() = Some(resolve)),
                false => Promise::resolve(&JsValue::UNDEFINED),
            }
        }) as Box<dyn FnMut(JsValue) -> Promise>);
        let options = Object::new();
        Reflect::set(&options, &"ifAvailable".into(), &JsValue::TRUE)
            .map_err(|e| browser(&name, &e))?;
        // The request's own promise settles when the lock is let go; nothing waits for it.
        let _ = request_lock(&name, &options, callback.as_ref().unchecked_ref());
        let got = JsFuture::from(granted)
            .await
            .map_err(|e| browser(&name, &e))?
            .as_bool()
            .unwrap_or(false);
        let key = format!("{}-lock-holder:{name}", folder.folder.storage_prefix);
        if !got {
            return Err(SessionError::Locked {
                holder: holder_record(&key),
            });
        }
        let release = release
            .borrow_mut()
            .take()
            .ok_or_else(|| browser_message(&name, "the lock was granted without a hold"))?;
        write_holder_record(&key);
        Ok(BrowserLock {
            release,
            key,
            _callback: callback,
        })
    }
}

impl Drop for BrowserLock {
    fn drop(&mut self) {
        if let Some(storage) = window().and_then(|w| w.local_storage().ok().flatten()) {
            // A record left behind names a holder the next refusal would not find holding.
            let _ = storage.remove_item(&self.key);
        }
        // A resolve function does not throw.
        let _ = self.release.call0(&JsValue::NULL);
    }
}

impl BrowserFolder {
    /// A look at the changes other programs made, for a local folder; `None` for a private
    /// folder, which only this tab writes.
    pub fn poll(&self) -> Option<BrowserPoll> {
        (self.kind == Kind::Local).then(|| BrowserPoll {
            folder: self.clone(),
        })
    }

    /// The writes of `files`, to be taken from the folder.
    pub fn writes(&self, files: Vec<(String, Option<Vec<u8>>)>) -> BrowserWrites {
        BrowserWrites {
            folder: self.clone(),
            files,
        }
    }
}

/// The holder a refused tab reads: the title and the time the holding tab left.
fn holder_record(key: &str) -> Option<Holder> {
    let storage = window()?.local_storage().ok().flatten()?;
    let text = storage.get_item(key).ok().flatten()?;
    let (title, opened) = text.split_once('\n')?;
    Some(Holder {
        pid: 0,
        program: title.to_owned(),
        tab_opened: Some(opened.to_owned()),
    })
}

/// Leaves this tab's title and the time it took the lock for a tab the lock refuses.
fn write_holder_record(key: &str) {
    let Some(w) = window() else {
        return;
    };
    let title = w.document().map(|d| d.title()).unwrap_or_default();
    let opened: String = Date::new_0().to_iso_string().into();
    if let Ok(Some(storage)) = w.local_storage() {
        // Without the record a refused tab names no holder; the lock holds all the same.
        let _ = storage.set_item(key, &format!("{title}\n{opened}"));
    }
}

/// The root of the origin private file system's document folders, named by the product's
/// storage prefix.
async fn private_root(folder: &DocumentFolder) -> Result<FileSystemDirectoryHandle, SessionError> {
    let root_name = folder.storage_prefix;
    let navigator = window()
        .ok_or_else(|| browser_message(root_name, "no window"))?
        .navigator();
    let root: FileSystemDirectoryHandle = JsFuture::from(navigator.storage().get_directory())
        .await
        .map_err(|e| browser(root_name, &e))?
        .unchecked_into();
    directory(&root, root_name, true, root_name).await
}

/// The folder `name` inside `parent`, made when `create`.
async fn directory(
    parent: &FileSystemDirectoryHandle,
    name: &str,
    create: bool,
    path: &str,
) -> Result<FileSystemDirectoryHandle, SessionError> {
    let options = FileSystemGetDirectoryOptions::new();
    options.set_create(create);
    JsFuture::from(parent.get_directory_handle_with_options(name, &options))
        .await
        .map(JsCast::unchecked_into)
        .map_err(|e| browser(path, &e))
}

async fn file_of(handle: &FileSystemFileHandle, path: &str) -> Result<File, SessionError> {
    JsFuture::from(handle.get_file())
        .await
        .map(JsCast::unchecked_into)
        .map_err(|e| browser(path, &e))
}

async fn bytes_of(file: &File, path: &str) -> Result<Vec<u8>, SessionError> {
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|e| browser(path, &e))?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

/// Whether the browser's error says the entry is not there (a `DOMException` named
/// `NotFoundError`).
fn is_not_found(error: &JsValue) -> bool {
    Reflect::get(error, &"name".into())
        .ok()
        .and_then(|n| n.as_string())
        .is_some_and(|n| n == "NotFoundError")
}

/// The browser's refusal at `path`.
fn browser(path: &str, error: &JsValue) -> SessionError {
    let message = error
        .dyn_ref::<JsError>()
        .map(|e| String::from(e.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"));
    browser_message(path, &message)
}

fn browser_message(path: &str, message: &str) -> SessionError {
    SessionError::Browser {
        path: path.to_owned(),
        message: message.to_owned(),
    }
}

/// What a session writing a browser folder holds of it: the folder, its lock, and the paths
/// its changes touched that the host has not taken to write yet.
pub struct BrowserPlace {
    pub folder: BrowserFolder,
    pub _lock: BrowserLock,
    pub unwritten: RefCell<BTreeSet<String>>,
}
