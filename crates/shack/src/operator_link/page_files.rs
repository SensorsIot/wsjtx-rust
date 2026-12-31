//! The BrowserPage and its files as the link serves them ('CL-003-16', 'CL-003-09').

use std::io::{self, Write};

use aws_lc_rs::digest::{Context, SHA256};
use flate2::write::GzEncoder;
use flate2::Compression;
use wsjt_rust_ui::{browser_page, PageFile, BUILD_PLACE, INDEX, PAGE_FILES};

use super::http::{Head, Response};
use crate::limits::client_build;

/// The files, ready to be served.
pub(crate) struct PageFiles {
    build: String,
    index: Vec<u8>,
    /// Each of PAGE_FILES with its gzip, where it is coded.
    files: Vec<(PageFile, Option<Vec<u8>>)>,
}

impl PageFiles {
    pub(crate) fn new() -> io::Result<Self> {
        let index = browser_page();
        let build = client_build(index.as_bytes());
        let index = index.replace(BUILD_PLACE, &build);
        let files = PAGE_FILES.iter().map(|&file| {
            let is_manifest = file.name.ends_with(".webmanifest");
            let coded = (!is_manifest).then(|| gzip(file.bytes)).transpose()?;
            Ok((file, coded))
        });
        Ok(PageFiles {
            build,
            index: index.into_bytes(),
            files: files.collect::<io::Result<_>>()?,
        })
    }

    /// The program's ClientBuild.
    pub(crate) fn build(&self) -> &str {
        &self.build
    }

    /// Where the file of a path stands among the files.
    pub(crate) fn find(&self, path: &str) -> Option<usize> {
        let name = path.strip_prefix('/')?;
        self.files.iter().position(|(file, _)| file.name == name)
    }

    /// The answer to the GET of `/`.
    pub(crate) fn index(&self, source_commit: &str) -> Response {
        Response {
            status: 200,
            headers: vec![
                ("Content-Type", INDEX.content_type.to_owned()),
                ("x-wsjt-rust-source-commit", source_commit.to_owned()),
            ],
            body: self.index.clone(),
        }
    }

    /// The answer to the GET of a file, coded where the request selects it.
    pub(crate) fn file(&self, at: usize, head: &Head) -> Response {
        let (file, coded) = &self.files[at];
        let mut headers = vec![("Content-Type", file.content_type.to_owned())];
        let mut body = file.bytes;
        if let Some(coded) = coded {
            headers.push(("Vary", "Accept-Encoding".to_owned()));
            if selects_gzip(head.values("accept-encoding")) {
                headers.push(("Content-Encoding", "gzip".to_owned()));
                body = coded;
            }
        }
        Response {
            status: 200,
            headers,
            body: body.to_vec(),
        }
    }
}

/// WsjtRustShack::ClientBuild. Each file counts with its name and its length, so that no two sets
/// of files have the same bytes one after the other. `index`: the BrowserPage before its build is
/// filled in.
fn client_build(index: &[u8]) -> String {
    let mut context = Context::new(&SHA256);
    let files = PAGE_FILES.iter().map(|file| (file.name, file.bytes));
    for (name, bytes) in std::iter::once((INDEX.name, index)).chain(files) {
        context.update(name.as_bytes());
        context.update(&[0]);
        context.update(&(bytes.len() as u64).to_be_bytes());
        context.update(bytes);
    }
    let digest = context.finish();
    let mut build: String = digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    build.truncate(client_build::HEX_DIGITS);
    build
}

fn gzip(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(bytes)?;
    encoder.finish()
}

/// Whether Accept-Encoding gives gzip, by name or by `*`, a weight above 0 and at least that of
/// identity, which has the weight 1 unless it or `*` is named.
fn selects_gzip<'a>(accept_encoding: impl Iterator<Item = &'a [u8]>) -> bool {
    let (mut gzip, mut identity, mut any) = (None, None, None);
    for value in accept_encoding {
        let value = String::from_utf8_lossy(value);
        for item in value.split(',') {
            let mut parts = item.split(';').map(|part| part.trim_matches([' ', '\t']));
            let coding = parts.next().unwrap_or_default().to_ascii_lowercase();
            let Some(weight) = weight(parts.next()).filter(|_| parts.next().is_none()) else {
                continue;
            };
            match coding.as_str() {
                "gzip" | "x-gzip" => gzip = Some(weight),
                "identity" => identity = Some(weight),
                "*" => any = Some(weight),
                _ => {}
            }
        }
    }
    let gzip = gzip.or(any).unwrap_or(0);
    gzip > 0 && gzip >= identity.or(any).unwrap_or(1000)
}

/// A weight in thousandths (RFC 9110 section 12.4.2), 1000 where none is given; `None` where it is
/// not of its form.
fn weight(parameter: Option<&str>) -> Option<u32> {
    let Some(parameter) = parameter else {
        return Some(1000);
    };
    let (name, value) = parameter.split_once('=')?;
    if !name.eq_ignore_ascii_case("q") {
        return None;
    }
    let (whole, part) = value.split_once('.').unwrap_or((value, ""));
    if part.len() > 3 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let thousandths = format!("{part:0<3}").parse().ok()?;
    match whole {
        "0" => Some(thousandths),
        "1" if thousandths == 0 => Some(1000),
        _ => None,
    }
}
