//! Writes a copy of a PPTX package encrypted with a password, as PowerPoint encrypts a package
//! it saves with one (agile encryption, AES-256, SHA-512; `slideglance_pptx::encrypt`), its salts
//! and keys read from the system's random source. The end-to-end lane makes the encrypted
//! presentations it opens with it (`testing/e2e`).
//!
//!   cargo run --release -p slideglance-viewer --example encrypt_pptx -- <in.pptx> <out.pptx> <password>

use std::fs::File;
use std::io::Read;
use std::process::ExitCode;

/// The system's random source.
const RANDOM: &str = "/dev/urandom";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, password] = args.as_slice() else {
        eprintln!("usage: encrypt_pptx <in.pptx> <out.pptx> <password>");
        return ExitCode::from(2);
    };
    match encrypt(input, output, password) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("encrypt_pptx: {e}");
            ExitCode::FAILURE
        }
    }
}

fn encrypt(input: &str, output: &str, password: &str) -> Result<(), String> {
    let zip = std::fs::read(input).map_err(|e| format!("{input}: {e}"))?;
    let mut source = File::open(RANDOM).map_err(|e| format!("{RANDOM}: {e}"))?;
    let mut failed = None;
    let mut random = |bytes: &mut [u8]| {
        if let Err(e) = source.read_exact(bytes) {
            failed = Some(format!("{RANDOM}: {e}"));
        }
    };
    let encrypted = slideglance_pptx::encrypt(&zip, password, &mut random)
        .map_err(|e| format!("{input}: {e}"))?;
    if let Some(e) = failed {
        return Err(e);
    }
    std::fs::write(output, encrypted).map_err(|e| format!("{output}: {e}"))
}
