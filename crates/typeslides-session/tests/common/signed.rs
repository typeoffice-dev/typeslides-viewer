//! A package with a digital signature added, for the tests that edit a signed package.

use std::io::{Cursor, Read, Write};

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const ORIGIN: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";
const SIGNATURE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature";

/// Base64 of `bytes`.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let word = chunk
            .iter()
            .enumerate()
            .fold(0u32, |w, (i, b)| w | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            match i <= chunk.len() {
                true => out.push(ALPHABET[(word >> (18 - 6 * i) & 63) as usize] as char),
                false => out.push('='),
            }
        }
    }
    out
}

/// `zip` with a signature origin, one signature over its slide parts and the content types and
/// relationship that name them added: the form a package takes once it is signed, whose
/// signature an edit of a signed part invalidates.
pub fn signed(zip: &[u8]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    let mut references = String::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
            references.push_str(&format!(
                "<Reference URI=\"/{name}?ContentType=application/vnd.openxmlformats-officedocument.presentationml.slide+xml\">\
                 <DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"/>\
                 <DigestValue>{}</DigestValue></Reference>",
                base64(&Sha256::digest(&data))
            ));
        }
        let text = |data: &[u8]| String::from_utf8(data.to_vec()).unwrap();
        let data = match name.as_str() {
            "[Content_Types].xml" => text(&data)
                .replace(
                    "</Types>",
                    "<Default Extension=\"sigs\" \
                     ContentType=\"application/vnd.openxmlformats-package.digital-signature-origin\"/>\
                     <Override PartName=\"/_xmlsignatures/sig1.xml\" \
                     ContentType=\"application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml\"/>\
                     </Types>",
                )
                .into_bytes(),
            "_rels/.rels" => text(&data)
                .replace(
                    "</Relationships>",
                    &format!(
                        "<Relationship Id=\"rIdSig\" Type=\"{ORIGIN}\" \
                         Target=\"_xmlsignatures/origin.sigs\"/></Relationships>"
                    ),
                )
                .into_bytes(),
            _ => data,
        };
        out.start_file(name, options).unwrap();
        out.write_all(&data).unwrap();
    }
    let added: [(&str, Vec<u8>); 3] = [
        ("_xmlsignatures/origin.sigs", Vec::new()),
        (
            "_xmlsignatures/_rels/origin.sigs.rels",
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"{SIGNATURE}\" Target=\"sig1.xml\"/>\
                 </Relationships>"
            )
            .into_bytes(),
        ),
        (
            "_xmlsignatures/sig1.xml",
            format!(
                "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\" Id=\"idPackageSignature\">\
                 <Object Id=\"idPackageObject\"><Manifest>{references}</Manifest></Object></Signature>"
            )
            .into_bytes(),
        ),
    ];
    for (name, data) in added {
        out.start_file(name, options).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap().into_inner()
}
