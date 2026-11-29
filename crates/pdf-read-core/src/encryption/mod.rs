use crate::error::{Error, Result};
use crate::object::Object;

mod aes;
mod algorithms;
mod handler;
pub mod permissions;
pub(crate) mod rc4;

pub use handler::EncryptionHandler;
pub use permissions::PdfPermissions;

#[cfg(feature = "legacy-crypto")]
pub(crate) fn md5_kdf_hasher() -> Result<Box<dyn crate::crypto::Hasher>> {
    crate::crypto::active()
        .hasher(crate::crypto::HashAlgorithm::Md5)
        .map_err(|e| {
            Error::InvalidPdf(format!(
                "MD5 key derivation is not permitted by the active crypto \
                 policy/provider (ISO 32000-1 §7.6.3 Standard Security \
                 Handler, R≤4): {e}"
            ))
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    None,

    RC4_40,

    Rc4_128,

    Aes128,

    Aes256,
}

impl Algorithm {
    pub fn key_length(&self) -> usize {
        match self {
            Algorithm::None => 0,
            Algorithm::RC4_40 => 5,
            Algorithm::Rc4_128 => 16,
            Algorithm::Aes128 => 16,
            Algorithm::Aes256 => 32,
        }
    }

    pub fn is_aes(&self) -> bool {
        matches!(self, Algorithm::Aes128 | Algorithm::Aes256)
    }

    pub fn is_rc4(&self) -> bool {
        matches!(self, Algorithm::RC4_40 | Algorithm::Rc4_128)
    }
}

#[derive(Debug, Clone)]
pub struct EncryptDict {
    pub filter: String,

    pub sub_filter: Option<String>,

    pub version: u32,

    pub length: Option<u32>,

    pub revision: u32,

    pub owner_password: Vec<u8>,

    pub user_password: Vec<u8>,

    pub permissions: i32,

    pub encrypt_metadata: bool,

    pub owner_encryption: Option<Vec<u8>>,

    pub user_encryption: Option<Vec<u8>>,

    pub perms: Option<Vec<u8>>,

    pub stream_crypt_method: Option<String>,
}

impl EncryptDict {
    pub fn from_object(obj: &Object) -> Result<Self> {
        let dict = obj
            .as_dict()
            .ok_or_else(|| Error::InvalidPdf("Encrypt entry is not a dictionary".to_string()))?;

        let filter = dict
            .get("Filter")
            .and_then(|o| o.as_name())
            .ok_or_else(|| Error::InvalidPdf("Encrypt dictionary missing /Filter".to_string()))?
            .to_string();

        let version = dict
            .get("V")
            .and_then(|o| match o {
                Object::Integer(i) => Some(*i as u32),
                _ => None,
            })
            .ok_or_else(|| Error::InvalidPdf("Encrypt dictionary missing /V".to_string()))?;

        let revision = dict
            .get("R")
            .and_then(|o| match o {
                Object::Integer(i) => Some(*i as u32),
                _ => None,
            })
            .ok_or_else(|| Error::InvalidPdf("Encrypt dictionary missing /R".to_string()))?;

        let owner_password = dict
            .get("O")
            .and_then(|o| o.as_string())
            .ok_or_else(|| Error::InvalidPdf("Encrypt dictionary missing /O".to_string()))?
            .to_vec();

        let user_password = dict
            .get("U")
            .and_then(|o| o.as_string())
            .ok_or_else(|| Error::InvalidPdf("Encrypt dictionary missing /U".to_string()))?
            .to_vec();

        let permissions = dict
            .get("P")
            .and_then(|o| match o {
                Object::Integer(i) => Some(*i as i32),
                _ => None,
            })
            .ok_or_else(|| Error::InvalidPdf("Encrypt dictionary missing /P".to_string()))?;

        let sub_filter = dict
            .get("SubFilter")
            .and_then(|o| o.as_name())
            .map(|s| s.to_string());

        let length = dict.get("Length").and_then(|o| match o {
            Object::Integer(i) => Some(*i as u32),
            _ => None,
        });

        let encrypt_metadata = dict
            .get("EncryptMetadata")
            .and_then(|o| match o {
                Object::Boolean(b) => Some(*b),
                _ => None,
            })
            .unwrap_or(true);

        let owner_encryption = dict
            .get("OE")
            .and_then(|o| o.as_string())
            .map(|s| s.to_vec());

        let user_encryption = dict
            .get("UE")
            .and_then(|o| o.as_string())
            .map(|s| s.to_vec());

        let perms = dict
            .get("Perms")
            .and_then(|o| o.as_string())
            .map(|s| s.to_vec());

        let stream_crypt_method = if version == 4 {
            let stm_filter_name = dict
                .get("StmF")
                .and_then(|o| o.as_name())
                .unwrap_or("Identity");
            dict.get("CF")
                .and_then(|cf| cf.as_dict())
                .and_then(|cf_dict| cf_dict.get(stm_filter_name))
                .and_then(|filter_obj| filter_obj.as_dict())
                .and_then(|filter_dict| filter_dict.get("CFM"))
                .and_then(|cfm| cfm.as_name())
                .map(|s| s.to_string())
        } else {
            None
        };

        Ok(EncryptDict {
            filter,
            sub_filter,
            version,
            length,
            revision,
            owner_password,
            user_password,
            permissions,
            encrypt_metadata,
            owner_encryption,
            user_encryption,
            perms,
            stream_crypt_method,
        })
    }

    pub fn algorithm(&self) -> Result<Algorithm> {
        match (self.version, self.revision) {
            (1, 2) => Ok(Algorithm::RC4_40),
            (2, 3) => Ok(Algorithm::Rc4_128),
            (4, _) => match self.stream_crypt_method.as_deref() {
                Some("V2") => {
                    log::info!("V=4 R={}: CFM=V2 → RC4-128", self.revision);
                    Ok(Algorithm::Rc4_128)
                }
                Some("AESV2") | None => Ok(Algorithm::Aes128),
                Some(other) => {
                    log::warn!(
                        "V=4 R={}: unknown CFM '{}', falling back to AES-128",
                        self.revision,
                        other
                    );
                    Ok(Algorithm::Aes128)
                }
            },
            (5, 5) | (5, 6) => Ok(Algorithm::Aes256),
            (1, r) => {
                log::warn!("Non-standard encryption V=1, R={}, using RC4-40", r);
                Ok(Algorithm::RC4_40)
            }
            (2, r) => {
                log::warn!("Non-standard encryption V=2, R={}, using RC4-128", r);
                Ok(Algorithm::Rc4_128)
            }
            _ => Err(Error::Unsupported(format!(
                "Unsupported encryption version V={}, R={}",
                self.version, self.revision
            ))),
        }
    }

    pub fn key_length_bytes(&self) -> usize {
        if let Some(length) = self.length {
            (length / 8) as usize
        } else {
            match self.version {
                1 => 5,
                2 => 16,
                4 => 16,
                5 => 32,
                _ => 16,
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Permissions {
    bits: i32,
}

impl Permissions {
    pub fn from_bits(bits: i32) -> Self {
        Self { bits }
    }

    #[inline]
    fn decoded(&self) -> PdfPermissions {
        PdfPermissions::from_p_flag(self.bits)
    }

    pub fn can_print(&self) -> bool {
        self.decoded().print_low_res
    }

    pub fn can_modify(&self) -> bool {
        self.decoded().modify
    }

    pub fn can_copy(&self) -> bool {
        self.decoded().copy
    }

    pub fn can_annotate(&self) -> bool {
        self.decoded().annotate
    }

    pub fn can_fill_forms(&self) -> bool {
        self.decoded().fill_forms
    }

    pub fn can_extract_accessibility(&self) -> bool {
        self.decoded().accessibility
    }

    pub fn can_assemble(&self) -> bool {
        self.decoded().assemble
    }

    pub fn can_print_high_quality(&self) -> bool {
        self.decoded().print_high_res
    }
}
