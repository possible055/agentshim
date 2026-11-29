use super::algorithms;
use super::{Algorithm, EncryptDict, Permissions};
use crate::error::{Error, Result};
use crate::object::Object;

#[derive(Debug, Clone)]
pub struct EncryptionHandler {
    dict: EncryptDict,

    encryption_key: Option<Vec<u8>>,

    file_id: Vec<u8>,

    algorithm: Algorithm,
}

impl EncryptionHandler {
    pub fn new(encrypt_obj: &Object, file_id: Vec<u8>) -> Result<Self> {
        let dict = EncryptDict::from_object(encrypt_obj)?;
        let algorithm = dict.algorithm()?;

        log::info!(
            "PDF is encrypted with {:?} (V={}, R={})",
            algorithm,
            dict.version,
            dict.revision
        );

        #[cfg(not(feature = "legacy-crypto"))]
        if dict.revision <= 4 {
            return Err(Error::InvalidPdf(format!(
                "pdf_oxide compiled without 'legacy-crypto': PDF Standard Security R={} \
                 (R≤4 requires MD5 key derivation) is not supported. \
                 Add `features = [\"legacy-crypto\"]` (the default) to re-enable.",
                dict.revision
            )));
        }

        Ok(Self {
            dict,
            encryption_key: None,
            file_id,
            algorithm,
        })
    }

    pub fn authenticate(&mut self, password: &[u8]) -> Result<bool> {
        if let Some(key) = algorithms::authenticate_user_password(
            password,
            &self.dict.user_password,
            &self.dict.owner_password,
            self.dict.permissions,
            &self.file_id,
            self.dict.revision,
            self.dict.key_length_bytes(),
            self.dict.encrypt_metadata,
            self.dict.user_encryption.as_deref(),
        ) {
            self.encryption_key = Some(key);
            log::info!("Successfully authenticated with user password");
            return Ok(true);
        }

        if let Some(key) = algorithms::authenticate_owner_password(
            password,
            &self.dict.user_password,
            &self.dict.owner_password,
            self.dict.permissions,
            &self.file_id,
            self.dict.revision,
            self.dict.key_length_bytes(),
            self.dict.encrypt_metadata,
            self.dict.owner_encryption.as_deref(),
        )? {
            self.encryption_key = Some(key);
            log::info!("Successfully authenticated with owner password");
            return Ok(true);
        }

        log::warn!("Password authentication failed");
        Ok(false)
    }

    pub fn is_authenticated(&self) -> bool {
        self.encryption_key.is_some()
    }

    pub fn encryption_key(&self) -> Option<&[u8]> {
        self.encryption_key.as_deref()
    }

    pub fn permissions(&self) -> Permissions {
        Permissions::from_bits(self.dict.permissions)
    }

    pub fn raw_permissions(&self) -> i32 {
        self.dict.permissions
    }

    pub fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    pub fn decrypt_stream(&self, data: &[u8], obj_num: u32, gen_num: u32) -> Result<Vec<u8>> {
        let key = self
            .encryption_key
            .as_ref()
            .ok_or_else(|| Error::InvalidPdf("Not authenticated".to_string()))?;

        match self.algorithm {
            Algorithm::None => return Ok(data.to_vec()),
            Algorithm::Aes256 => {
                if key.len() < 32 {
                    return Err(Error::InvalidPdf(format!(
                        "AES-256 file key too short: {} bytes (need 32)",
                        key.len()
                    )));
                }
                if data.len() < 16 {
                    return Err(Error::InvalidPdf(
                        "AES encrypted data too short".to_string(),
                    ));
                }
                let (iv, ciphertext) = data.split_at(16);
                return super::aes::aes256_decrypt(&key[..32], iv, ciphertext)
                    .map_err(|e| Error::InvalidPdf(format!("AES-256 decryption failed: {}", e)));
            }
            _ => {}
        }

        let obj_key = self.compute_object_key(key, obj_num, gen_num)?;

        match self.algorithm {
            Algorithm::RC4_40 | Algorithm::Rc4_128 => super::rc4::rc4_crypt(&obj_key, data),
            Algorithm::Aes128 => {
                if obj_key.len() < 16 {
                    return Err(Error::InvalidPdf(format!(
                        "AES-128 object key too short: {} bytes (need 16)",
                        obj_key.len()
                    )));
                }
                if data.len() < 16 {
                    return Err(Error::InvalidPdf(
                        "AES encrypted data too short".to_string(),
                    ));
                }
                let (iv, ciphertext) = data.split_at(16);
                super::aes::aes128_decrypt(&obj_key[..16], iv, ciphertext)
                    .map_err(|e| Error::InvalidPdf(format!("AES-128 decryption failed: {}", e)))
            }
            Algorithm::None | Algorithm::Aes256 => unreachable!("handled above"),
        }
    }

    pub fn decrypt_string(&self, data: &[u8], obj_num: u32, gen_num: u32) -> Result<Vec<u8>> {
        self.decrypt_stream(data, obj_num, gen_num)
    }

    #[cfg_attr(not(feature = "legacy-crypto"), allow(unused_variables))]
    fn compute_object_key(&self, base_key: &[u8], obj_num: u32, gen_num: u32) -> Result<Vec<u8>> {
        #[cfg(not(feature = "legacy-crypto"))]
        return Err(Error::InvalidPdf(
            "compute_object_key requires legacy-crypto feature (MD5)".to_string(),
        ));

        #[cfg(feature = "legacy-crypto")]
        {
            let mut hasher = super::md5_kdf_hasher()?;

            hasher.update(base_key);
            hasher.update(&obj_num.to_le_bytes()[..3]);
            hasher.update(&gen_num.to_le_bytes()[..2]);

            if self.algorithm.is_aes() {
                hasher.update(b"sAlT");
            }

            let hash = hasher.finalize();

            let key_len = (base_key.len() + 5).min(16);
            Ok(hash[..key_len].to_vec())
        }
    }
}
