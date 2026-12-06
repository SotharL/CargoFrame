//! The catalog of connector packs and how a download is trusted.
//!
//! The catalog (`catalog.json`) lists every pack with the SHA-256 of its file, and is signed
//! (`catalog.sig`, Ed25519) by the repository's "Connectors catalog" workflow with a key kept as a
//! repository secret. CargoFrame knows the public half ([`KEYS`]), so a catalog and the packs it
//! lists are used only if that key signed them, wherever they were downloaded from (a company
//! can host a copy, and add its own key through its managed settings).

use super::manifest::Manifest;
use super::validate::{check, version_key, MAX_PACK_BYTES};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Where the catalog is published: assets of the `connectors` release of the repository.
pub const CATALOG_BASE: &str =
    "https://github.com/SotharL/CargoFrame/releases/download/connectors/";
pub const CATALOG_FILE: &str = "catalog.json";
pub const SIGNATURE_FILE: &str = "catalog.sig";
/// Largest catalog.
pub const MAX_CATALOG_BYTES: usize = 2 * 1024 * 1024;

/// A public key that signs catalogs: an id and the 32 bytes of the key, in base64.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedKey {
    pub id: String,
    pub public: String,
}

/// The keys of this project (see `docs/connector-packs.md`, "Signing"). The first, made in
/// December 2026, is the repository secret `CONNECTORS_SIGNING_KEY`.
pub const KEYS: &[(&str, &str)] = &[(
    "f35d7f4f21f9a79c",
    "mBvQYagHXsF98QsBAK/4xoDuzuwAiHQXemhOkP9ZBhQ=",
)];

/// A fixed key for tests only: its private half is in the tests, so nothing else may trust it.
#[cfg(test)]
pub const TEST_SEED: [u8; 32] = [7; 32];

pub fn trusted(extra: &[TrustedKey]) -> Vec<TrustedKey> {
    let mut out: Vec<TrustedKey> = KEYS
        .iter()
        .map(|(id, public)| TrustedKey {
            id: id.to_string(),
            public: public.to_string(),
        })
        .collect();
    out.extend(extra.iter().cloned());
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub schema: u32,
    pub packs: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub min_app: String,
    #[serde(default)]
    pub category: String,
    pub summary: String,
    /// The summary and category in each language.
    #[serde(default)]
    pub i18n: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub website: String,
    /// The pack's file next to the catalog (`gitlab-1.0.0.json`).
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

impl Entry {
    pub fn of(m: &Manifest, bytes: &[u8]) -> Self {
        let mut i18n = BTreeMap::new();
        for (lang, table) in &m.i18n {
            let mut t = BTreeMap::new();
            for text in [&m.summary, &m.category] {
                if let Some(tr) = table.get(text.as_str()) {
                    t.insert(text.clone(), tr.clone());
                }
            }
            i18n.insert(lang.clone(), t);
        }
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            version: m.version.clone(),
            min_app: m.min_app.clone(),
            category: m.category.clone(),
            summary: m.summary.clone(),
            i18n,
            icon: m.icon.clone(),
            website: m.website.clone(),
            file: format!("{}-{}.json", m.id, m.version),
            sha256: sha256_hex(bytes),
            size: bytes.len() as u64,
        }
    }

    pub fn tr<'a>(&'a self, lang: &str, text: &'a str) -> &'a str {
        self.i18n
            .get(lang)
            .and_then(|t| t.get(text))
            .map(String::as_str)
            .unwrap_or(text)
    }

    /// Whether this CargoFrame (`app` is its version) can read the pack.
    pub fn fits(&self, app: &str) -> bool {
        self.min_app.is_empty() || version_key(&self.min_app) <= version_key(app)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signature {
    /// Which key signed ([`key_id`]).
    pub key: String,
    /// The Ed25519 signature of the catalog file's bytes, in base64.
    pub sig: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A key's id: the start of the SHA-256 of its public bytes.
pub fn key_id(public: &[u8]) -> String {
    sha256_hex(public)[..16].to_string()
}

/// The catalog, if one of `keys` signed exactly these bytes.
pub fn verify_catalog(
    bytes: &[u8],
    signature: &[u8],
    keys: &[TrustedKey],
) -> Result<Catalog, String> {
    if bytes.len() > MAX_CATALOG_BYTES {
        return Err("the catalog is too large".into());
    }
    let sig: Signature =
        serde_json::from_slice(signature).map_err(|_| "the catalog's signature is unreadable")?;
    let key = keys
        .iter()
        .find(|k| k.id == sig.key)
        .ok_or("the catalog is signed with a key this CargoFrame does not trust")?;
    let public = STANDARD
        .decode(key.public.trim())
        .map_err(|_| "a trusted key is unreadable")?;
    let raw = STANDARD
        .decode(sig.sig.trim())
        .map_err(|_| "the catalog's signature is unreadable")?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &public)
        .verify(bytes, &raw)
        .map_err(|_| "the catalog's signature does not match it")?;
    let c: Catalog = serde_json::from_slice(bytes).map_err(|e| format!("the catalog: {e}"))?;
    if c.schema != super::manifest::SCHEMA {
        return Err("the catalog is for another CargoFrame".into());
    }
    Ok(c)
}

/// The pack, if these are the bytes the catalog lists and it holds a usable pack.
pub fn verify_pack(bytes: &[u8], entry: &Entry) -> Result<Manifest, String> {
    if bytes.len() > MAX_PACK_BYTES || bytes.len() as u64 != entry.size {
        return Err(format!("{}: not the size the catalog says", entry.name));
    }
    if sha256_hex(bytes) != entry.sha256 {
        return Err(format!("{}: not the file the catalog lists", entry.name));
    }
    read_pack(bytes, Some(entry))
}

/// Read and check a pack (an `entry` it must match, when it came from a catalog).
pub fn read_pack(bytes: &[u8], entry: Option<&Entry>) -> Result<Manifest, String> {
    let m: Manifest =
        serde_json::from_slice(bytes).map_err(|e| format!("not a connector pack: {e}"))?;
    if let Some(e) = entry {
        if m.id != e.id || m.version != e.version {
            return Err(format!("{}: not the pack the catalog lists", e.name));
        }
    }
    let problems = check(&m);
    if !problems.is_empty() {
        return Err(format!("{}: {}", m.name, problems.join("; ")));
    }
    Ok(m)
}

/// Sign a catalog with a PKCS#8 Ed25519 key (`openssl genpkey -algorithm ed25519`, as DER).
/// Only the pack tool and the tests sign.
pub fn sign(bytes: &[u8], pkcs8: &[u8]) -> Result<(Signature, Vec<u8>), String> {
    use ring::signature::KeyPair;
    let pair = ring::signature::Ed25519KeyPair::from_pkcs8_maybe_unchecked(pkcs8)
        .map_err(|_| "not an Ed25519 key in PKCS#8")?;
    let public = pair.public_key().as_ref().to_vec();
    Ok((
        Signature {
            key: key_id(&public),
            sig: STANDARD.encode(pair.sign(bytes).as_ref()),
        },
        public,
    ))
}

/// Sign with a raw 32-byte seed (tests).
#[cfg(test)]
pub fn sign_with_seed(bytes: &[u8], seed: &[u8; 32]) -> (Signature, TrustedKey) {
    use ring::signature::KeyPair;
    let pair = ring::signature::Ed25519KeyPair::from_seed_unchecked(seed).unwrap();
    let public = pair.public_key().as_ref().to_vec();
    (
        Signature {
            key: key_id(&public),
            sig: STANDARD.encode(pair.sign(bytes).as_ref()),
        },
        TrustedKey {
            id: key_id(&public),
            public: STANDARD.encode(&public),
        },
    )
}

/// A PEM file's DER bytes (`-----BEGIN PRIVATE KEY-----`).
pub fn pem_der(pem: &str) -> Option<Vec<u8>> {
    let body: String = pem
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .map(str::trim)
        .collect();
    STANDARD.decode(body).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_project_key_is_named_by_its_own_id() {
        for (id, public) in KEYS {
            let bytes = STANDARD.decode(public).expect("base64");
            assert_eq!(bytes.len(), 32, "{id}");
            assert_eq!(key_id(&bytes), *id);
        }
    }

    use super::*;

    fn pack_bytes() -> Vec<u8> {
        let m: Manifest = toml::from_str(include_str!("testdata/mini.toml")).unwrap();
        serde_json::to_vec(&m).unwrap()
    }

    #[test]
    fn a_signed_catalog_and_its_packs_are_trusted_and_nothing_else() {
        let bytes = pack_bytes();
        let m = read_pack(&bytes, None).unwrap();
        let catalog = Catalog {
            schema: 1,
            packs: vec![Entry::of(&m, &bytes)],
        };
        let cbytes = serde_json::to_vec(&catalog).unwrap();
        let (sig, key) = sign_with_seed(&cbytes, &TEST_SEED);
        let sbytes = serde_json::to_vec(&sig).unwrap();
        let got = verify_catalog(&cbytes, &sbytes, std::slice::from_ref(&key)).unwrap();
        assert_eq!(got, catalog);
        assert_eq!(verify_pack(&bytes, &got.packs[0]).unwrap(), m);

        // a key nobody trusts, a changed catalog, a changed pack
        assert!(verify_catalog(&cbytes, &sbytes, &[]).is_err());
        let mut changed = cbytes.clone();
        changed[10] ^= 1;
        assert!(verify_catalog(&changed, &sbytes, &[key]).is_err());
        let mut other = bytes.clone();
        let last = other.len() - 2;
        other[last] = b' ';
        assert!(verify_pack(&other, &got.packs[0]).is_err());
        // the project's own list holds no test key
        assert!(trusted(&[]).iter().all(|k| k.id != sig.key));
    }

    #[test]
    fn versions_decide_what_fits() {
        let bytes = pack_bytes();
        let m = read_pack(&bytes, None).unwrap();
        let mut e = Entry::of(&m, &bytes);
        e.min_app = "0.8.3".into();
        assert!(e.fits("0.8.3") && e.fits("0.9.0") && !e.fits("0.8.2"));
        assert_eq!(e.file, "mini-1.0.0.json");
    }
}
