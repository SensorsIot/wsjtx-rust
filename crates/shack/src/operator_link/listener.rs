//! The checks of the listener, in their order, and its opening ('CL-003-07').

use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener};
use std::path::Path;
use std::sync::Arc;

use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::ServerConfig;
use socket2::{Domain, Socket, Type};

use super::{ListenRefusal, ListenRefusalCode, Listening};

/// A listener that passed the checks.
pub(crate) struct Opened {
    pub(crate) listener: TcpListener,
    pub(crate) tls: Option<Arc<ServerConfig>>,
    /// Its scheme, `://`, its address and its port.
    pub(crate) address: String,
    pub(crate) origin: String,
}

pub(crate) fn open(listening: &Listening) -> Result<Opened, ListenRefusal> {
    let configuration = |detail: &str| {
        refusal(
            ListenRefusalCode::InvalidRuntimeConfiguration,
            detail.to_owned(),
        )
    };
    let files = match (&listening.tls_cert, &listening.tls_key) {
        (Some(cert), Some(key)) => Some((cert, key)),
        (None, None) => None,
        (Some(_), None) => {
            return Err(configuration(
                "WSJT_RUST_TLS_CERT is set without WSJT_RUST_TLS_KEY",
            ))
        }
        (None, Some(_)) => {
            return Err(configuration(
                "WSJT_RUST_TLS_KEY is set without WSJT_RUST_TLS_CERT",
            ))
        }
    };
    // An address that is none cannot be beyond loopback; it is refused where it is opened.
    let address: Option<SocketAddr> = listening.web_bind.parse().ok();
    if address.is_some_and(|address| !address.ip().is_loopback()) {
        if files.is_none() {
            return Err(configuration(
                "a listener beyond loopback needs WSJT_RUST_TLS_CERT and WSJT_RUST_TLS_KEY",
            ));
        }
        if listening.web_origin.is_none() {
            return Err(configuration("a listener beyond loopback needs web_origin"));
        }
    }
    let scheme = if files.is_some() { "https" } else { "http" };
    if let Some(web_origin) = &listening.web_origin {
        if web_origin.split_once("://").map(|(given, _)| given) != Some(scheme) {
            return Err(configuration(&format!(
                "web_origin is not of the listener's scheme {scheme}"
            )));
        }
    }
    let tls = files
        .map(|(cert, key)| tls(&listening.program_directory, cert, key))
        .transpose()?;
    let unopened = |error: &dyn std::fmt::Display| {
        let detail = format!("{} cannot be listened on: {error}", listening.web_bind);
        refusal(ListenRefusalCode::ResourceUnavailable, detail)
    };
    let address = address.ok_or_else(|| unopened(&"it is no address and port"))?;
    let listener = match bind(address) {
        Ok(listener) => listener,
        Err(error) if error.kind() == ErrorKind::AddrInUse => {
            let detail = format!("another program listens on {address}");
            return Err(refusal(ListenRefusalCode::EndpointInUse, detail));
        }
        Err(error) => return Err(unopened(&error)),
    };
    let address = listener.local_addr().map_err(|error| unopened(&error))?;
    let address = format!("{scheme}://{address}");
    let origin = listening.web_origin.as_deref().unwrap_or(&address);
    Ok(Opened {
        listener,
        tls,
        origin: as_a_browser_writes(origin, scheme).to_owned(),
        address,
    })
}

fn refusal(code: ListenRefusalCode, detail: String) -> ListenRefusal {
    ListenRefusal { code, detail }
}

/// An origin without the port its scheme has by itself: no browser writes that one into Origin
/// (RFC 6454 section 6.2), with which the origin is compared.
fn as_a_browser_writes<'a>(origin: &'a str, scheme: &str) -> &'a str {
    let own_port = if scheme == "https" { ":443" } else { ":80" };
    origin.strip_suffix(own_port).unwrap_or(origin)
}

/// Listens on the address. Windows lets a program listen on one address while another listens on
/// every address of the PC with the same port; that port is in use too.
fn bind(address: SocketAddr) -> io::Result<TcpListener> {
    let every_address: IpAddr = match address {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    if address.port() != 0 && address.ip() != every_address {
        // It is bound and never listens, so that no firewall asks for it.
        let probe = Socket::new(Domain::for_address(address), Type::STREAM, None)?;
        match probe.bind(&SocketAddr::new(every_address, address.port()).into()) {
            Err(error) if error.kind() == ErrorKind::AddrInUse => return Err(error),
            _ => {}
        }
    }
    TcpListener::bind(address)
}

fn tls(directory: &Path, cert: &OsStr, key: &OsStr) -> Result<Arc<ServerConfig>, ListenRefusal> {
    let unusable = |name: &str, why: &dyn std::fmt::Display| {
        let detail = format!("{name}: {why}");
        refusal(ListenRefusalCode::ResourceUnavailable, detail)
    };
    let read = |name: &str, file: &OsStr| {
        if file.is_empty() {
            return Err(unusable(name, &"it names no file"));
        }
        // A relative path counts from the directory; an absolute one takes its place.
        fs::read(directory.join(file)).map_err(|error| unusable(name, &error))
    };
    let (cert, key) = (
        read("WSJT_RUST_TLS_CERT", cert)?,
        read("WSJT_RUST_TLS_KEY", key)?,
    );
    let chain = CertificateDer::pem_slice_iter(&cert)
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|chain| !chain.is_empty())
        .ok_or_else(|| unusable("WSJT_RUST_TLS_CERT", &"no certificate chain in PEM"))?;
    // What is wrong with a key is not told, so that nothing of it is.
    let key = PrivateKeyDer::from_pem_slice(&key)
        .map_err(|_| unusable("WSJT_RUST_TLS_KEY", &"no private key in PEM"))?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .and_then(|builder| builder.with_no_client_auth().with_single_cert(chain, key))
        .map_err(|_| {
            unusable(
                "WSJT_RUST_TLS_CERT and WSJT_RUST_TLS_KEY",
                &"the certificate and the private key do not belong together",
            )
        })?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests;
