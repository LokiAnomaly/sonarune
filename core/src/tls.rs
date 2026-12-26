//! Per-server certificate trust.
//!
//! Instead of blanket-accepting invalid certificates, connections are validated
//! by the operating system's own certificate verifier (the normal, public-CA
//! path) and, additionally, against explicit SHA-256 fingerprints the user has
//! confirmed for a given server. That lets self-signed home servers work
//! without disabling all verification: only the exact certificate the user
//! pinned is accepted, and a silently changed certificate is rejected until
//! re-confirmed.
//!
//! The custom [`ServerCertVerifier`] records the fingerprint of every leaf it is
//! shown, so the caller can read back which certificate a failed handshake
//! presented and offer it for confirmation — no second probe connection needed.

use crate::error::{AppError, AppResult};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, Error as TlsError, RootCertStore,
    SignatureScheme,
};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex, OnceLock};

/// The fingerprint observed on the most recent handshake, shared with the
/// [`crate::api::JellyfinClient`] that owns the reqwest client.
pub type ObservedFingerprint = Arc<Mutex<Option<String>>>;

/// Colon-separated uppercase hex SHA-256 of a DER-encoded certificate, e.g.
/// `AB:CD:…`. This is the canonical stored/displayed form.
pub fn fingerprint(cert_der: &[u8]) -> String {
    Sha256::digest(cert_der)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Strip separators and case so two fingerprints compare equal regardless of
/// how they were entered/stored.
pub fn normalize(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_hexdigit())
        .flat_map(|c| c.to_uppercase())
        .collect()
}

/// True when `a` and `b` denote the same certificate fingerprint.
pub fn matches(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

/// A SHA-256 fingerprint in one of the accepted spellings: exactly 64 hex
/// digits, optionally separated by `:`, `-` or spaces. Anything else is
/// rejected rather than normalized — `normalize` alone would turn arbitrary
/// text with 64 hex digits somewhere in it into a valid-looking pin.
pub fn is_valid_fingerprint(raw: &str) -> bool {
    raw.chars()
        .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '-' | ' '))
        && normalize(raw).len() == 64
}

#[derive(Debug)]
struct PinningVerifier {
    /// Normal verification of public certificates by the OS ([`os_verifier`]).
    /// `None` when the OS has no trust anchors at all (a Linux/macOS system
    /// without a CA bundle): then only pinned certificates can pass.
    inner: Option<Arc<dyn ServerCertVerifier>>,
    /// Signature algorithms for the handshake when there is no `inner`.
    provider: Arc<CryptoProvider>,
    /// User-confirmed fingerprints for this server, normalized.
    trusted: Vec<String>,
    /// Fingerprint of the last leaf certificate this verifier was shown.
    observed: ObservedFingerprint,
}

/// Read one DER TLV at `pos`: `(tag, content_start, content_len, next_pos)`.
/// Long-form lengths only up to four bytes; indefinite length is rejected.
fn read_tlv(bytes: &[u8], pos: usize) -> Option<(u8, usize, usize, usize)> {
    let tag = *bytes.get(pos)?;
    let len_byte = *bytes.get(pos + 1)?;
    let (len, header_len) = if len_byte < 0x80 {
        (len_byte as usize, 2)
    } else {
        let count = (len_byte & 0x7f) as usize;
        if count == 0 || count > 4 || pos + 2 + count > bytes.len() {
            return None;
        }
        let mut len = 0usize;
        for &byte in &bytes[pos + 2..pos + 2 + count] {
            len = (len << 8) | byte as usize;
        }
        (len, 2 + count)
    };
    let content_start = pos + header_len;
    if content_start.checked_add(len)? > bytes.len() {
        return None;
    }
    Some((tag, content_start, len, content_start + len))
}

/// The `(tag, content)` children of a DER value whose content spans
/// `content[..]`, or `None` when they do not tile it exactly.
fn der_children(content: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut children = Vec::new();
    let mut pos = 0;
    while pos < content.len() {
        let (tag, start, len, next) = read_tlv(content, pos)?;
        children.push((tag, &content[start..start + len]));
        pos = next;
    }
    Some(children)
}

/// Days from 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((m + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + d.saturating_sub(1) as i64;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Parse an ASN.1 time (UTCTime `0x17` or GeneralizedTime `0x18`) to Unix
/// seconds. Two-digit years follow RFC 5280: 50-99 is 19xx, 00-49 is 20xx.
fn parse_asn1_time(tag: u8, content: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(content).ok()?;
    let digits = |from: usize, count: usize| -> Option<i64> {
        let slice = text.get(from..from + count)?;
        if !slice.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        slice.parse().ok()
    };
    let (year, mut at) = match tag {
        0x17 => (
            2000 + digits(0, 2)? - if digits(0, 2)? >= 50 { 100 } else { 0 },
            2,
        ),
        0x18 => (digits(0, 4)?, 4),
        _ => return None,
    };
    let month = digits(at, 2)? as u32;
    let day = digits(at + 2, 2)? as u32;
    let hour = digits(at + 4, 2)?;
    let minute = digits(at + 6, 2)?;
    let mut seconds = 0i64;
    at += 8;
    if text.len() >= at + 2 && text[at..at + 2].bytes().all(|b| b.is_ascii_digit()) {
        seconds = digits(at, 2)?;
        at += 2;
    }
    if !(1..=12).contains(&month)
        || day == 0
        || day > 31
        || hour >= 24
        || minute >= 60
        || seconds > 60
    {
        return None;
    }
    // Fractional seconds, then the zone: `Z` or +/-HHMM (or +/-HH:MM).
    if text.as_bytes().get(at) == Some(&b'.') {
        at += 1;
        while text.as_bytes().get(at).is_some_and(|b| b.is_ascii_digit()) {
            at += 1;
        }
    }
    let offset = match text.as_bytes().get(at) {
        Some(b'Z') => 0,
        Some(b'+') | Some(b'-') => {
            let sign = if text.as_bytes()[at] == b'+' { 1 } else { -1 };
            let (oh, om) = if text.as_bytes().get(at + 3) == Some(&b':') {
                (digits(at + 1, 2)?, digits(at + 4, 2)?)
            } else {
                (digits(at + 1, 2)?, digits(at + 3, 2)?)
            };
            sign * (oh * 3600 + om * 60)
        }
        _ => return None,
    };
    Some(days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + seconds - offset)
}

/// Whether `der` is a certificate whose validity window covers `now`.
/// `None` when the DER cannot be walked to the validity field (a test
/// fixture, a truncated leaf): the caller then falls back to the pin
/// alone, exactly as before — a fingerprint match plus the TLS stack's
/// own signature check is still required either way.
fn cert_valid_at(der: &[u8], now: UnixTime) -> Option<bool> {
    let (tag, start, len, _) = read_tlv(der, 0)?;
    if tag != 0x30 {
        return None;
    }
    // First child of the Certificate SEQUENCE is the TBSCertificate.
    let tbs = der_children(&der[start..start + len])?.into_iter().next()?;
    if tbs.0 != 0x30 {
        return None;
    }
    let fields = der_children(tbs.1)?;
    // version?, serial, signature, issuer, validity, subject, ...
    let validity_index = if fields.first().is_some_and(|(tag, _)| *tag == 0xa0) {
        4
    } else {
        3
    };
    let (tag, validity) = fields.get(validity_index)?;
    if *tag != 0x30 {
        return None;
    }
    let mut times = der_children(validity)?.into_iter();
    let (not_before_tag, not_before) = times.next()?;
    let (not_after_tag, not_after) = times.next()?;
    if times.next().is_some() {
        return None;
    }
    let not_before = parse_asn1_time(not_before_tag, not_before)?;
    let not_after = parse_asn1_time(not_after_tag, not_after)?;
    let now = i64::try_from(now.as_secs()).ok()?;
    Some(now >= not_before && now <= not_after)
}

impl ServerCertVerifier for PinningVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let canonical = fingerprint(end_entity.as_ref());
        let pinned = self.trusted.iter().any(|t| *t == normalize(&canonical));

        let Some(inner) = &self.inner else {
            // Nothing public to validate against: record the fingerprint for
            // the trust prompt and accept only a pinned leaf, still inside
            // its validity window when that window can be read.
            *self
                .observed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(canonical);
            return if pinned && cert_valid_at(end_entity.as_ref(), now) != Some(false) {
                Ok(ServerCertVerified::assertion())
            } else {
                Err(TlsError::InvalidCertificate(
                    CertificateError::UnknownIssuer,
                ))
            };
        };
        match inner.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now) {
            Ok(verified) => {
                // Publicly valid: there is nothing for the user to confirm.
                // Clearing matters — a leftover fingerprint would make the
                // next unrelated network failure (server down, DNS, timeout)
                // read as "untrusted certificate" and raise a trust prompt for
                // a certificate that is perfectly fine.
                *self
                    .observed
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                Ok(verified)
            }
            // Public validation failed (self-signed / unknown CA). Record the
            // fingerprint so the caller can offer it for confirmation, and
            // accept only if the user pinned this exact leaf certificate.
            //
            // The pinned branch still does not re-check the host name: pins
            // are stored per `server_url`, so a pin can only ever be
            // presented for the server it was confirmed on, and self-signed
            // home servers routinely have no matching SAN (reached by IP, or
            // a bare CN) — which is exactly the case this feature exists to
            // support. Validity dates, though, are enforced when the DER
            // can be read: an expired or not-yet-valid pinned certificate
            // is rejected until the user re-confirms it.
            Err(err) => {
                *self
                    .observed
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(canonical);
                if pinned && cert_valid_at(end_entity.as_ref(), now) != Some(false) {
                    Ok(ServerCertVerified::assertion())
                } else {
                    Err(err)
                }
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        match &self.inner {
            Some(inner) => inner.verify_tls12_signature(message, cert, dss),
            None => rustls::crypto::verify_tls12_signature(
                message,
                cert,
                dss,
                &self.provider.signature_verification_algorithms,
            ),
        }
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        match &self.inner {
            Some(inner) => inner.verify_tls13_signature(message, cert, dss),
            None => rustls::crypto::verify_tls13_signature(
                message,
                cert,
                dss,
                &self.provider.signature_verification_algorithms,
            ),
        }
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        match &self.inner {
            Some(inner) => inner.supported_verify_schemes(),
            None => self
                .provider
                .signature_verification_algorithms
                .supported_schemes(),
        }
    }
}

/// The crypto provider of every client, created once. Matches reqwest's
/// rustls backend (aws-lc-rs) so there is one provider in the process and no
/// default-provider ambiguity.
fn provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    PROVIDER
        .get_or_init(|| Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .clone()
}

/// The OS trust store, loaded once per process. Only the fallback verifier
/// reads it (see [`os_verifier`]).
fn root_store() -> Arc<RootCertStore> {
    static ROOTS: OnceLock<Arc<RootCertStore>> = OnceLock::new();
    ROOTS
        .get_or_init(|| {
            let mut roots = RootCertStore::empty();
            let result = rustls_native_certs::load_native_certs();
            for cert in result.certs {
                // A single malformed OS cert must not sink the whole store.
                let _ = roots.add(cert);
            }
            if roots.is_empty() {
                tracing::warn!("no OS trust anchors found; only pinned certificates are accepted");
            }
            Arc::new(roots)
        })
        .clone()
}

/// webpki over `roots`, or `None` when there is nothing to verify against:
/// webpki refuses to build over an empty store.
fn webpki_verifier(
    roots: Arc<RootCertStore>,
    provider: Arc<CryptoProvider>,
) -> Result<Option<Arc<dyn ServerCertVerifier>>, String> {
    if roots.is_empty() {
        return Ok(None);
    }
    let verifier = WebPkiServerVerifier::builder_with_provider(roots, provider)
        .build()
        .map_err(|e| format!("cannot build certificate verifier: {e}"))?;
    Ok(Some(verifier as Arc<dyn ServerCertVerifier>))
}

/// How public certificates are checked: by the operating system's own
/// verifier (rustls-platform-verifier), built once per process. On Windows
/// that is CryptoAPI's chain engine, which the rest of the system trusts too:
/// it fetches a root that is not on disk yet when a chain needs it, honours
/// distrusted roots and sees roots added while the app runs. A snapshot of
/// the ROOT store checked by webpki does none of that, so a perfectly valid
/// certificate could be offered for pinning — and a pinned leaf breaks at the
/// server's next renewal. Where no platform verifier can be built, the OS
/// trust store goes through webpki instead.
fn os_verifier() -> Result<Option<Arc<dyn ServerCertVerifier>>, String> {
    static OS: OnceLock<Result<Option<Arc<dyn ServerCertVerifier>>, String>> = OnceLock::new();
    OS.get_or_init(
        || match rustls_platform_verifier::Verifier::new(provider()) {
            Ok(verifier) => Ok(Some(Arc::new(verifier) as Arc<dyn ServerCertVerifier>)),
            Err(e) => {
                tracing::warn!("no platform certificate verifier ({e}), using the OS trust store");
                webpki_verifier(root_store(), provider())
            }
        },
    )
    .clone()
}

fn client_config(trusted: &[String]) -> AppResult<(ClientConfig, ObservedFingerprint)> {
    client_config_with(trusted, os_verifier().map_err(AppError::Other)?)
}

fn client_config_with(
    trusted: &[String],
    inner: Option<Arc<dyn ServerCertVerifier>>,
) -> AppResult<(ClientConfig, ObservedFingerprint)> {
    let provider = provider();
    let observed: ObservedFingerprint = Arc::new(Mutex::new(None));
    let verifier = PinningVerifier {
        inner,
        provider: provider.clone(),
        trusted: trusted.iter().map(|t| normalize(t)).collect(),
        observed: observed.clone(),
    };
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| AppError::Other(format!("tls setup failed: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok((config, observed))
}

/// Install the pinning TLS backend and the proxy policy
/// ([`crate::system_proxy`]) on a reqwest builder. Returns the builder and the
/// shared cell that will hold the fingerprint the next handshake presents.
pub fn apply(
    builder: reqwest::ClientBuilder,
    trusted: &[String],
) -> AppResult<(reqwest::ClientBuilder, ObservedFingerprint)> {
    let (config, observed) = client_config(trusted)?;
    let builder = crate::system_proxy::apply(builder.tls_backend_preconfigured(config));
    Ok((builder, observed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_canonical_colon_hex() {
        // SHA-256 of the empty input is a known vector.
        let fp = fingerprint(b"");
        assert_eq!(
            fp,
            "E3:B0:C4:42:98:FC:1C:14:9A:FB:F4:C8:99:6F:B9:24:27:AE:41:E4:64:9B:93:4C:A4:95:99:1B:78:52:B8:55"
        );
    }

    #[test]
    fn a_client_builds_without_os_trust_anchors() {
        // A system without a CA bundle must still reach plain-HTTP and pinned
        // servers; webpki alone refuses to build over an empty store.
        let inner = webpki_verifier(Arc::new(RootCertStore::empty()), provider());
        assert!(matches!(inner, Ok(None)));
        let pinned = [fingerprint(b"pinned")];
        assert!(client_config_with(&pinned, None).is_ok());
        assert!(client_config_with(&[], None).is_ok());
    }

    #[test]
    fn public_certificates_are_checked_by_the_os_verifier() {
        let inner = os_verifier().expect("the OS verifier builds");
        // The platform verifier exists on every system the app ships for;
        // only a Unix without any CA bundle is left with pinned leaves alone.
        #[cfg(windows)]
        assert!(inner.is_some());
        assert!(client_config_with(&[], inner).is_ok());
    }

    /// An OS verifier with a fixed answer.
    #[derive(Debug)]
    struct Fixed(bool);

    impl ServerCertVerifier for Fixed {
        fn verify_server_cert(
            &self,
            _end_entity: &CertificateDer<'_>,
            _intermediates: &[CertificateDer<'_>],
            _server_name: &ServerName<'_>,
            _ocsp_response: &[u8],
            _now: UnixTime,
        ) -> Result<ServerCertVerified, TlsError> {
            if self.0 {
                Ok(ServerCertVerified::assertion())
            } else {
                Err(TlsError::InvalidCertificate(
                    CertificateError::UnknownIssuer,
                ))
            }
        }

        fn verify_tls12_signature(
            &self,
            _message: &[u8],
            _cert: &CertificateDer<'_>,
            _dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, TlsError> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn verify_tls13_signature(
            &self,
            _message: &[u8],
            _cert: &CertificateDer<'_>,
            _dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, TlsError> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            provider()
                .signature_verification_algorithms
                .supported_schemes()
        }
    }

    fn pinning(inner: Arc<dyn ServerCertVerifier>, trusted: Vec<String>) -> PinningVerifier {
        PinningVerifier {
            inner: Some(inner),
            provider: provider(),
            trusted,
            observed: Arc::new(Mutex::new(None)),
        }
    }

    #[test]
    fn a_publicly_valid_certificate_leaves_nothing_to_confirm() {
        let leaf = CertificateDer::from(b"publicly valid".to_vec());
        let verifier = pinning(Arc::new(Fixed(true)), Vec::new());
        // A fingerprint left over from an earlier failed handshake must not
        // turn the next unrelated network error into a trust prompt.
        *verifier
            .observed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(fingerprint(b"earlier"));
        let name = ServerName::try_from("music.example.com").unwrap();
        assert!(verifier
            .verify_server_cert(&leaf, &[], &name, &[], UnixTime::now())
            .is_ok());
        assert_eq!(
            *verifier
                .observed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            None
        );
    }

    #[test]
    fn a_rejected_certificate_passes_only_when_pinned() {
        let leaf = CertificateDer::from(b"self-signed".to_vec());
        let name = ServerName::try_from("music.home").unwrap();
        let now = UnixTime::now();

        let unpinned = pinning(Arc::new(Fixed(false)), Vec::new());
        assert!(matches!(
            unpinned.verify_server_cert(&leaf, &[], &name, &[], now),
            Err(TlsError::InvalidCertificate(
                CertificateError::UnknownIssuer
            ))
        ));
        assert_eq!(
            unpinned
                .observed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .as_deref(),
            Some(fingerprint(leaf.as_ref()).as_str()),
            "the fingerprint is offered for confirmation"
        );

        let other = pinning(
            Arc::new(Fixed(false)),
            vec![normalize(&fingerprint(b"other"))],
        );
        assert!(other
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_err());

        let pinned = pinning(
            Arc::new(Fixed(false)),
            vec![normalize(&fingerprint(leaf.as_ref()))],
        );
        assert!(pinned
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_ok());
    }

    #[test]
    fn the_os_verifier_rejects_what_it_cannot_validate_and_a_pin_still_passes() {
        let Some(os) = os_verifier().expect("the OS verifier builds") else {
            return;
        };
        let leaf = CertificateDer::from(b"not really a certificate".to_vec());
        let name = ServerName::try_from("music.home").unwrap();
        let now = UnixTime::now();
        assert!(pinning(os.clone(), Vec::new())
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_err());
        assert!(pinning(os, vec![normalize(&fingerprint(leaf.as_ref()))])
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_ok());
    }

    #[test]
    fn without_trust_anchors_only_a_pinned_leaf_passes() {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let leaf = CertificateDer::from(b"not really a certificate".to_vec());
        let verifier = |trusted: Vec<String>| PinningVerifier {
            inner: None,
            provider: provider.clone(),
            trusted,
            observed: Arc::new(Mutex::new(None)),
        };
        let name = ServerName::try_from("music.home").unwrap();
        let now = UnixTime::now();

        let unpinned = verifier(Vec::new());
        assert!(unpinned
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_err());
        assert_eq!(
            unpinned
                .observed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .as_deref(),
            Some(fingerprint(leaf.as_ref()).as_str()),
            "the fingerprint is offered for confirmation"
        );

        let pinned = verifier(vec![normalize(&fingerprint(leaf.as_ref()))]);
        assert!(pinned
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_ok());
        assert!(!pinned.supported_verify_schemes().is_empty());
    }

    /// Minimal DER builders for a synthetic certificate: only the validity
    /// field matters to `cert_valid_at`.
    fn der_len(n: usize) -> Vec<u8> {
        if n < 0x80 {
            vec![n as u8]
        } else {
            let mut bytes = n.to_be_bytes().to_vec();
            while bytes.len() > 1 && bytes[0] == 0 {
                bytes.remove(0);
            }
            let mut out = vec![0x80 | bytes.len() as u8];
            out.extend(bytes);
            out
        }
    }
    fn der_tlv(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend(der_len(content.len()));
        out.extend(content);
        out
    }
    fn der_seq(children: &[Vec<u8>]) -> Vec<u8> {
        der_tlv(0x30, &children.concat())
    }
    fn synthetic_cert(not_before: (u8, &str), not_after: (u8, &str)) -> Vec<u8> {
        let validity = der_seq(&[
            der_tlv(not_before.0, not_before.1.as_bytes()),
            der_tlv(not_after.0, not_after.1.as_bytes()),
        ]);
        let tbs = der_seq(&[
            der_tlv(0xa0, &der_tlv(0x02, &[2])),
            der_tlv(0x02, &[1]),
            der_seq(&[]),
            der_seq(&[]),
            validity,
            der_seq(&[]),
        ]);
        der_seq(&[tbs, der_seq(&[]), der_tlv(0x03, &[0])])
    }

    #[test]
    fn a_pinned_certificate_outside_its_validity_window_is_rejected() {
        let name = ServerName::try_from("music.home").unwrap();
        let now = UnixTime::now();
        let pinned_verifier = |der: Vec<u8>| {
            let leaf = CertificateDer::from(der.clone());
            (
                pinning(Arc::new(Fixed(false)), vec![normalize(&fingerprint(&der))]),
                leaf,
            )
        };
        // Expired: both ends in the past.
        let (verifier, leaf) = pinned_verifier(synthetic_cert(
            (0x17, "010101000000Z"),
            (0x17, "200101000000Z"),
        ));
        assert!(verifier
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_err());
        // Not yet valid: starts in the future (GeneralizedTime).
        let (verifier, leaf) = pinned_verifier(synthetic_cert(
            (0x18, "20990101000000Z"),
            (0x18, "21000101000000Z"),
        ));
        assert!(verifier
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_err());
        // Inside the window: passes on the pin alone.
        let (verifier, leaf) = pinned_verifier(synthetic_cert(
            (0x17, "010101000000Z"),
            (0x18, "20990101000000Z"),
        ));
        assert!(verifier
            .verify_server_cert(&leaf, &[], &name, &[], now)
            .is_ok());
        // Unparseable DER falls back to the pin alone (existing behaviour).
        assert_eq!(cert_valid_at(b"not really a certificate", now), None);
    }

    #[test]
    fn normalize_ignores_separators_and_case() {
        assert!(matches("ab:cd:ef", "ABCDEF"));
        assert!(matches("AB CD-EF", "ab:cd:ef"));
        assert!(!matches("ab:cd", "ab:ce"));
    }

    #[test]
    fn only_complete_sha256_fingerprints_are_valid() {
        let canonical = fingerprint(b"");
        assert!(is_valid_fingerprint(&canonical));
        assert!(is_valid_fingerprint(&normalize(&canonical).to_lowercase()));
        assert!(is_valid_fingerprint(&canonical.replace(':', " ")));
        // One digit short, one too many, and SHA-1 length.
        assert!(!is_valid_fingerprint(&canonical[..canonical.len() - 1]));
        assert!(!is_valid_fingerprint(&format!("{canonical}:00")));
        assert!(!is_valid_fingerprint(&"AB:".repeat(19)));
        // 64 hex digits hidden in other text must not pass as a fingerprint.
        assert!(!is_valid_fingerprint(&format!("sha256={canonical}")));
        assert!(!is_valid_fingerprint(""));
    }
}
