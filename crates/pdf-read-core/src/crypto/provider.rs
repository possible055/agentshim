use super::error::Result;
use super::types::{AesKeySize, HashAlgorithm, Padding};

pub trait Hasher: Send {
    fn update(&mut self, data: &[u8]);

    fn finalize(self: Box<Self>) -> Vec<u8>;

    fn algorithm(&self) -> HashAlgorithm;
}

pub trait SymmetricCipher: Send + Sync {
    fn aes_cbc_encrypt(
        &self,
        key_size: AesKeySize,
        key: &[u8],
        iv: &[u8],
        data: &[u8],
        padding: Padding,
    ) -> Result<Vec<u8>>;

    fn aes_cbc_decrypt(
        &self,
        key_size: AesKeySize,
        key: &[u8],
        iv: &[u8],
        data: &[u8],
        padding: Padding,
    ) -> Result<Vec<u8>>;

    fn rc4(&self, key: &[u8], data: &[u8]) -> Result<Vec<u8>>;
}
