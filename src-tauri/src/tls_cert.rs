use crate::mdns::MDNS_HOSTNAME;
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose, SanType,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

pub struct LocalTlsBundle {
    pub server_config: Arc<ServerConfig>,
    pub ca_cert_pem: String,
    pub ca_cert_der: Vec<u8>,
}

/// Genera o reutiliza una Autoridad Certificadora (CA) local persistente en `%APPDATA%\SolarHaze\certs\`
/// y firma un certificado TLS hoja válido por 365 días (estrictamente compatible con iOS 18+ y Android 14+)
/// para `solarhaze.local`, `localhost` y la IP LAN actual.
pub fn load_or_create_tls_bundle(data_dir: &Path, lan_ip: Ipv4Addr) -> Result<LocalTlsBundle, String> {
    // Asegurar que el proveedor criptográfico `ring` de rustls esté instalado
    let _ = rustls::crypto::ring::default_provider().install_default();

    let certs_dir = data_dir.join("certs");
    std::fs::create_dir_all(&certs_dir).map_err(|e| format!("Error creando carpeta certs: {e}"))?;

    let ca_key_path = certs_dir.join("solarhaze-ca.key");
    let ca_crt_path = certs_dir.join("solarhaze-ca.crt");

    // 1. Cargar o generar Root CA local persistente (10 años)
    let (ca_key_pair, ca_cert, ca_pem) = if ca_key_path.exists() && ca_crt_path.exists() {
        let key_pem = std::fs::read_to_string(&ca_key_path)
            .map_err(|e| format!("Error leyendo CA key: {e}"))?;
        let kp = KeyPair::from_pem(&key_pem).map_err(|e| format!("Error parseando CA key: {e}"))?;
        let existing_pem = std::fs::read_to_string(&ca_crt_path)
            .map_err(|e| format!("Error leyendo CA crt: {e}"))?;
        let parsed_params = CertificateParams::from_ca_cert_pem(&existing_pem)
            .map_err(|e| format!("Error parseando CA crt: {e}"))?;
        let rebuilt = parsed_params
            .self_signed(&kp)
            .map_err(|e| format!("Error cargando CA persistente: {e}"))?;
        (kp, rebuilt, existing_pem)
    } else {
        let kp = KeyPair::generate().map_err(|e| format!("Error generando llave CA: {e}"))?;
        let ca_params = build_ca_params();
        let cert = ca_params
            .self_signed(&kp)
            .map_err(|e| format!("Error firmando CA: {e}"))?;
        let pem = cert.pem();
        std::fs::write(&ca_key_path, kp.serialize_pem())
            .map_err(|e| format!("Error guardando CA key: {e}"))?;
        std::fs::write(&ca_crt_path, &pem)
            .map_err(|e| format!("Error guardando CA crt: {e}"))?;
        (kp, cert, pem)
    };

    // Extraer DER exacto del Root CA persistido en disco para enviarlo en cadena y /ca.crt
    let ca_der_bytes = pem_to_der(&ca_pem).unwrap_or_else(|| ca_cert.der().to_vec());

    // 2. Firmar certificado TLS hoja válido por 365 días (<398 días exigido por Apple Safari/iOS)
    let mut leaf_params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, MDNS_HOSTNAME);
    dn.push(DnType::OrganizationName, "SolarHaze");
    leaf_params.distinguished_name = dn;
    leaf_params.is_ca = IsCa::NoCa;
    leaf_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];

    let now = OffsetDateTime::now_utc();
    leaf_params.not_before = now - Duration::days(1);
    leaf_params.not_after = now + Duration::days(365);

    leaf_params.subject_alt_names = vec![
        SanType::DnsName(MDNS_HOSTNAME.try_into().map_err(|e| format!("SAN DNS error: {e}"))?),
        SanType::DnsName("localhost".try_into().map_err(|e| format!("SAN localhost error: {e}"))?),
        SanType::IpAddress(IpAddr::V4(lan_ip)),
        SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)),
    ];

    let leaf_key = KeyPair::generate().map_err(|e| format!("Error generando llave hoja: {e}"))?;
    let leaf_cert = leaf_params
        .signed_by(&leaf_key, &ca_cert, &ca_key_pair)
        .map_err(|e| format!("Error firmando certificado TLS: {e}"))?;

    let cert_chain = vec![
        CertificateDer::from(leaf_cert.der().to_vec()),
        CertificateDer::from(ca_der_bytes.clone()),
    ];
    let priv_key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));

    let mut cfg = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(cert_chain, priv_key)
        .map_err(|e| format!("Error configurando rustls ServerConfig: {e}"))?;
    cfg.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    Ok(LocalTlsBundle {
        server_config: Arc::new(cfg),
        ca_cert_pem: ca_pem,
        ca_cert_der: ca_der_bytes,
    })
}

fn build_ca_params() -> CertificateParams {
    let mut p = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "SolarHaze Local Root CA");
    dn.push(DnType::OrganizationName, "SolarHaze");
    p.distinguished_name = dn;
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    p.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let now = OffsetDateTime::now_utc();
    p.not_before = now - Duration::days(1);
    p.not_after = now + Duration::days(3650);
    p
}

fn pem_to_der(pem: &str) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let b64: String = pem
        .lines()
        .filter(|l| !l.starts_with("-----") && !l.trim().is_empty())
        .map(|l| l.trim())
        .collect();
    STANDARD.decode(b64.as_bytes()).ok()
}
