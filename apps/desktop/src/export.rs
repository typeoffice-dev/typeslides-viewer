//! The system's part of the viewer's PDF export on the desktop: the save dialog (rfd), showing
//! the file in the file manager and opening it in the PDF app.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use rfd::FileDialog;
use slideglance_viewer::{ExportDefaults, ExportHost};

/// The export of the deck folder `root`: its name names the PDF, and the folder beside it is
/// where the first export is saved.
pub struct Host {
    root: PathBuf,
}

impl Host {
    pub fn new(root: PathBuf) -> Self {
        Host { root }
    }
}

impl ExportHost for Host {
    fn defaults(&self) -> ExportDefaults {
        ExportDefaults {
            deck_name: self
                .root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            folder: self.root.parent().map(Path::to_path_buf),
        }
    }

    fn choose_location(
        &self,
        title: &str,
        folder: Option<&Path>,
        file_name: &str,
    ) -> Option<PathBuf> {
        let dialog = FileDialog::new()
            .set_title(title)
            .set_file_name(file_name)
            .add_filter("PDF", &["pdf"]);
        match folder {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        }
        .save_file()
    }

    fn reveal(&self, file: &Path) -> io::Result<()> {
        run(&reveal_invocation(Platform::current(), file)?)
    }

    fn open(&self, file: &Path) -> io::Result<()> {
        run(&open_invocation(Platform::current(), file)?)
    }
}

/// The systems the file is shown and opened on, each with its own program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Mac,
    Windows,
    Other,
}

impl Platform {
    fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Other
        }
    }
}

/// One argument of a program started for the file.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Arg {
    /// An argument the system quotes for the program: the path as one argument, whatever it
    /// holds.
    Plain(OsString),
    /// An argument written as the program reads it, for a program that parses its own command
    /// line (Windows' file manager reads `/select,"<path>"`). Only a path with no quote in it
    /// is written so, and Windows has none.
    Raw(OsString),
}

/// A program and its arguments, started directly: no shell reads the path, so what a file or
/// folder name holds is never a command.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Invocation {
    program: &'static str,
    args: Vec<Arg>,
}

/// The program that opens `file` in the system's PDF app.
fn open_invocation(platform: Platform, file: &Path) -> io::Result<Invocation> {
    let file = absolute(file)?;
    let (program, args) = match platform {
        Platform::Mac => ("open", vec![Arg::Plain(file.into_os_string())]),
        Platform::Windows => ("explorer.exe", vec![Arg::Plain(file.into_os_string())]),
        Platform::Other => ("xdg-open", vec![Arg::Plain(file.into_os_string())]),
    };
    Ok(Invocation { program, args })
}

/// The program that shows `file` in the file manager.
fn reveal_invocation(platform: Platform, file: &Path) -> io::Result<Invocation> {
    let file = absolute(file)?;
    let (program, args) = match platform {
        Platform::Mac => (
            "open",
            vec![
                Arg::Plain(OsString::from("-R")),
                Arg::Plain(file.into_os_string()),
            ],
        ),
        Platform::Windows => {
            let mut select = OsString::from("/select,\"");
            select.push(&file);
            select.push("\"");
            if file.to_string_lossy().contains('"') {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "a quote cannot be written into the file manager's command line",
                ));
            }
            ("explorer.exe", vec![Arg::Raw(select)])
        }
        Platform::Other => (
            "xdg-open",
            vec![Arg::Plain(
                file.parent().unwrap_or(&file).as_os_str().to_os_string(),
            )],
        ),
    };
    Ok(Invocation { program, args })
}

/// `file` as an absolute path, so that no program takes it for an option.
fn absolute(file: &Path) -> io::Result<PathBuf> {
    std::path::absolute(file)
}

/// Starts `invocation` and waits for it; its failure is the error.
fn run(invocation: &Invocation) -> io::Result<()> {
    let mut command = Command::new(invocation.program);
    for arg in &invocation.args {
        match arg {
            Arg::Plain(value) => {
                command.arg(value);
            }
            #[cfg(target_os = "windows")]
            Arg::Raw(value) => {
                use std::os::windows::process::CommandExt;
                command.raw_arg(value);
            }
            #[cfg(not(target_os = "windows"))]
            Arg::Raw(value) => {
                command.arg(value);
            }
        }
    }
    let status = command.status()?;
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other(format!(
            "{} exited with {status}",
            invocation.program
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name holding what a shell would take for a command, a variable or a second argument.
    const AWKWARD: &str = "q1 & q2 | q3 %PATH% ^x (y) ; z.pdf";

    #[test]
    fn a_file_name_is_one_argument_on_every_system_and_no_shell_is_started() {
        let dir = std::env::temp_dir().join("a & b | c %USERPROFILE% d");
        let file = dir.join(AWKWARD);
        let want = std::path::absolute(&file).unwrap().into_os_string();
        for platform in [Platform::Mac, Platform::Windows, Platform::Other] {
            let open = open_invocation(platform, &file).unwrap();
            assert_eq!(open.args, [Arg::Plain(want.clone())], "{platform:?}");
            assert!(!matches!(
                open.program,
                "cmd" | "sh" | "bash" | "powershell"
            ));
        }
        assert_eq!(
            open_invocation(Platform::Mac, &file).unwrap().program,
            "open"
        );
        assert_eq!(
            reveal_invocation(Platform::Mac, &file).unwrap().args,
            [Arg::Plain(OsString::from("-R")), Arg::Plain(want.clone())]
        );
        let mut select = OsString::from("/select,\"");
        select.push(&want);
        select.push("\"");
        let reveal = reveal_invocation(Platform::Windows, &file).unwrap();
        assert_eq!(reveal.program, "explorer.exe");
        assert_eq!(reveal.args, [Arg::Raw(select)]);
        let other = reveal_invocation(Platform::Other, &file).unwrap();
        assert_eq!(
            other.args,
            [Arg::Plain(
                std::path::absolute(&dir).unwrap().into_os_string()
            )]
        );
    }

    #[test]
    fn a_name_with_a_quote_is_refused_where_the_command_line_cannot_carry_it() {
        let file = Path::new("C:\\docs\\say \"hi\".pdf");
        let refused = reveal_invocation(Platform::Windows, file);
        assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        // Elsewhere the quote is a character of one argument.
        let name = "say \"hi\" & %x%.pdf";
        let open = open_invocation(Platform::Mac, &Path::new("/tmp").join(name)).unwrap();
        assert_eq!(
            open.args,
            [Arg::Plain(OsString::from(format!("/tmp/{name}")))]
        );
    }
}
