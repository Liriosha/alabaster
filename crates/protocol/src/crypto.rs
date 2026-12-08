use aes::Aes128;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use sha1::{Digest, Sha1};

pub const SECRET_BYTES: usize = 16;

pub struct Cipher {
    encryptor: cfb8::Encryptor<Aes128>,
    decryptor: cfb8::Decryptor<Aes128>,
}

impl Cipher {
    pub fn new(secret: &[u8]) -> Option<Cipher> {
        if secret.len() != SECRET_BYTES {
            return None;
        }
        Some(Cipher {
            encryptor: cfb8::Encryptor::new_from_slices(secret, secret).ok()?,
            decryptor: cfb8::Decryptor::new_from_slices(secret, secret).ok()?,
        })
    }

    pub fn encrypt(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            self.encryptor
                .encrypt_block_mut(GenericArray::from_mut_slice(std::slice::from_mut(byte)));
        }
    }

    pub fn decrypt(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            self.decryptor
                .decrypt_block_mut(GenericArray::from_mut_slice(std::slice::from_mut(byte)));
        }
    }
}

pub fn server_hash(secret: &[u8], public_key: &[u8]) -> String {
    let digest: [u8; 20] = Sha1::new()
        .chain_update(secret)
        .chain_update(public_key)
        .finalize()
        .into();
    java_signed_hex(&digest)
}

fn java_signed_hex(bytes: &[u8]) -> String {
    let negative = bytes.first().is_some_and(|byte| byte & 0x80 != 0);
    let mut magnitude = bytes.to_vec();
    if negative {
        let mut carry = true;
        for byte in magnitude.iter_mut().rev() {
            *byte = !*byte;
            if carry {
                let (sum, overflow) = byte.overflowing_add(1);
                *byte = sum;
                carry = overflow;
            }
        }
    }
    let hex: String = magnitude.iter().map(|byte| format!("{byte:02x}")).collect();
    let digits = match hex.trim_start_matches('0') {
        "" => "0",
        digits => digits,
    };
    if negative {
        format!("-{digits}")
    } else {
        digits.to_owned()
    }
}
