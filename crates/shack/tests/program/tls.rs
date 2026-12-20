//! A certificate of the tests' own for `localhost`, and a client over TLS that trusts it.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::common::web::{self, Connection};

/// Writes a certificate for `localhost` and its key in PEM into the two files; the certificate's
/// text.
pub fn certificate(cert: &Path, key: &Path) -> Vec<u8> {
    let names = vec!["localhost".to_string()];
    let made = rcgen::generate_simple_self_signed(names).expect("a certificate");
    let text = pem("CERTIFICATE", made.cert.der());
    fs::write(cert, &text).expect("the certificate's file");
    let key_text = pem("PRIVATE KEY", &made.signing_key.serialize_der());
    fs::write(key, key_text).expect("the key's file");
    text.into_bytes()
}

/// The PEM text of these DER bytes (RFC 7468): base64 in lines of 64.
fn pem(label: &str, der: &[u8]) -> String {
    let text = crate::common::base64(der);
    let lines: Vec<&str> = text
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).expect("base64"))
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

/// A connection over TLS to the port on this PC, trusting the certificate's text alone.
#[track_caller]
pub fn over_tls(port: &str, pem: &[u8]) -> Connection {
    let mut roots = RootCertStore::empty();
    let root = CertificateDer::from_pem_slice(pem).expect("a certificate");
    roots.add(root).expect("a root");
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from("localhost").expect("a name");
    let tls = ClientConnection::new(Arc::new(config), name).expect("a TLS client");
    let wire = web::connect(&format!("127.0.0.1:{port}"));
    let wire = StreamOwned::new(tls, wire);
    Connection::over(Box::new(wire), &format!("localhost:{port}"))
}

/// The port of an origin or an address.
pub fn port_of(origin: &str) -> String {
    let (_, port) = origin.rsplit_once(':').expect("a port");
    port.trim_end_matches('/').into()
}
