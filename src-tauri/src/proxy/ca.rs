//! Root CA management and per-host leaf certificate minting (cached).

use std::{collections::HashMap, path::PathBuf, sync::Arc};

use anyhow::{Context, Result};
use parking_lot::Mutex;
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose, SerialNumber,
};
use rustls::{
    ServerConfig,
    crypto::CryptoProvider,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use time::{Duration, OffsetDateTime};

pub const CA_NAME: &str = "Peek Root CA";

pub struct Ca {
    pub cert_path: PathBuf,
    pub cert_pem: String,
    ca_cert: Certificate,
    ca_key: KeyPair,
    ca_der: CertificateDer<'static>,
    leaf_key: KeyPair,
    provider: Arc<CryptoProvider>,
    cache: Mutex<HashMap<String, Arc<ServerConfig>>>,
}

impl Ca {
    pub fn load_or_create(dir: &std::path::Path, provider: Arc<CryptoProvider>) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let cert_path = dir.join("peek-ca.pem");
        let key_path = dir.join("peek-ca.key");

        let (cert_pem, key_pem) = if cert_path.exists() && key_path.exists() {
            (std::fs::read_to_string(&cert_path)?, std::fs::read_to_string(&key_path)?)
        } else {
            let key = KeyPair::generate()?;
            let mut params = CertificateParams::default();
            let mut dn = DistinguishedName::new();
            dn.push(DnType::CommonName, CA_NAME);
            dn.push(DnType::OrganizationName, "Peek Debugging Proxy");
            params.distinguished_name = dn;
            params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            params.key_usages = vec![
                KeyUsagePurpose::KeyCertSign,
                KeyUsagePurpose::CrlSign,
                KeyUsagePurpose::DigitalSignature,
            ];
            let now = OffsetDateTime::now_utc();
            params.not_before = now - Duration::days(1);
            params.not_after = now + Duration::days(365 * 10);
            let cert = params.self_signed(&key)?;
            let (c, k) = (cert.pem(), key.serialize_pem());
            std::fs::write(&cert_path, &c)?;
            std::fs::write(&key_path, &k)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600));
            }
            (c, k)
        };

        let ca_key = KeyPair::from_pem(&key_pem).context("invalid CA key")?;
        let params = CertificateParams::from_ca_cert_pem(&cert_pem).context("invalid CA cert")?;
        // Re-signing the same params with the same key yields an issuer with identical
        // subject + key, which is all that is needed to sign leaf certificates.
        let ca_cert = params.self_signed(&ca_key)?;
        let ca_der = pem_to_der(&cert_pem).context("cannot decode CA pem")?;

        Ok(Self {
            cert_path,
            cert_pem,
            ca_cert,
            ca_key,
            ca_der,
            leaf_key: KeyPair::generate()?,
            provider,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// TLS server config presenting a certificate for `host`, signed by our CA.
    pub fn server_config(&self, host: &str) -> Result<Arc<ServerConfig>> {
        if let Some(cfg) = self.cache.lock().get(host) {
            return Ok(cfg.clone());
        }
        let mut params = CertificateParams::new(vec![host.to_string()])?;
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, host);
        params.distinguished_name = dn;
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        // ECDSA leaf: digitalSignature only (keyEncipherment is invalid for EC keys).
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        // Every leaf needs a unique serial: same issuer + serial with a different subject
        // makes browsers / macOS trustd reject the certificate.
        let mut serial = [0u8; 16];
        self.provider.secure_random.fill(&mut serial).map_err(|_| anyhow::anyhow!("rng failure"))?;
        serial[0] &= 0x7f;
        params.serial_number = Some(SerialNumber::from_slice(&serial));
        params.use_authority_key_identifier_extension = true;
        let now = OffsetDateTime::now_utc();
        params.not_before = now - Duration::days(1);
        params.not_after = now + Duration::days(365);
        let leaf = params.signed_by(&self.leaf_key, &self.ca_cert, &self.ca_key)?;

        let chain = vec![CertificateDer::from(leaf.der().to_vec()), self.ca_der.clone()];
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.leaf_key.serialize_der()));
        let mut cfg = ServerConfig::builder_with_provider(self.provider.clone())
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(chain, key)?;
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        let cfg = Arc::new(cfg);
        self.cache.lock().insert(host.to_string(), cfg.clone());
        Ok(cfg)
    }

    pub fn is_trusted(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("security")
                .args(["verify-cert", "-c"])
                .arg(&self.cert_path)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }

    /// Adds the CA to the user's login keychain as a trusted root (macOS shows an auth prompt).
    pub fn install(&self) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            let home = std::env::var("HOME").unwrap_or_default();
            let keychain = format!("{home}/Library/Keychains/login.keychain-db");
            let out = std::process::Command::new("security")
                .args(["add-trusted-cert", "-r", "trustRoot", "-k", &keychain])
                .arg(&self.cert_path)
                .output()?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                anyhow::bail!(crate::tr!("Could not install the certificate: {err}", "Không cài được chứng chỉ: {err}"));
            }
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let p = self.cert_path.display();
            anyhow::bail!(crate::tr!("Automatic CA install is macOS-only for now. Install {p} manually.", "Tự động cài CA hiện chỉ hỗ trợ macOS. Hãy cài file {p} thủ công."))
        }
    }
}

fn pem_to_der(pem: &str) -> Option<CertificateDer<'static>> {
    use base64::Engine;
    let b64: String = pem
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect::<Vec<_>>()
        .join("");
    let der = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    Some(CertificateDer::from(der))
}
