use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};

const SEQUENCE: u8 = 0x30;
const SET: u8 = 0x31;
const INTEGER: u8 = 0x02;
const OCTET_STRING: u8 = 0x04;
const OID: u8 = 0x06;
const EXPLICIT_ZERO: u8 = 0xa0;
const IMPLICIT_ZERO: u8 = 0x80;
const DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01];
const ENCRYPTED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x06];
const KEY_BAG: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x01,
];
const SHROUDED_KEY_BAG: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x02,
];
const CERT_BAG: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x03,
];
const LOCAL_KEY_ID: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x15];
const PBES2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d];
const PBKDF2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0c];
const HMAC_SHA1: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x07];
const HMAC_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x09];
const AES128_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x02];
const AES256_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a];
const SHA1_DIGEST: &[u8] = &[0x2b, 0x0e, 0x03, 0x02, 0x1a];
const SHA256_DIGEST: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const MAC_KEY_ID: u8 = 3;
const HASH_BLOCK: usize = 64;
const BAD_PADDING: &str = "java.security.UnrecoverableKeyException: failed to decrypt safe contents entry: javax.crypto.BadPaddingException: Given final block not properly padded. Such issues can arise if a bad key is used during decryption.";
const MAC_FAILED: &str =
    "java.security.UnrecoverableKeyException: Failed PKCS12 integrity checking";

pub struct KeyEntry {
    pub key: Vec<u8>,
    pub certificates: Vec<Vec<u8>>,
}

pub enum KeystoreError {
    WrongPassword(String),
    Invalid(String),
}

type Found<'a> = Result<(&'a [u8], &'a [u8]), KeystoreError>;

fn invalid(what: &str) -> KeystoreError {
    KeystoreError::Invalid(format!("DerInputStream.getLength(): {what}"))
}

fn element(bytes: &[u8], tag: u8) -> Found<'_> {
    let (&found, rest) = bytes
        .split_first()
        .ok_or_else(|| invalid("lengthTag=0, too big."))?;
    if found != tag {
        return Err(invalid("unexpected tag"));
    }
    let (&first, rest) = rest.split_first().ok_or_else(|| invalid("short"))?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        let digits = rest.get(..count).ok_or_else(|| invalid("short"))?;
        (
            digits
                .iter()
                .fold(0usize, |length, digit| length << 8 | usize::from(*digit)),
            &rest[count..],
        )
    };
    let content = rest.get(..length).ok_or_else(|| invalid("short"))?;
    Ok((content, &rest[length..]))
}

fn elements(mut bytes: &[u8]) -> Result<Vec<(u8, &[u8])>, KeystoreError> {
    let mut found = Vec::new();
    while let Some(&tag) = bytes.first() {
        let (content, rest) = element(bytes, tag)?;
        found.push((tag, content));
        bytes = rest;
    }
    Ok(found)
}

fn integer(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0u32, |value, digit| value << 8 | u32::from(*digit))
}

pub fn read(bytes: &[u8], password: &str) -> Result<KeyEntry, KeystoreError> {
    let (pfx, _) = element(bytes, SEQUENCE)?;
    let parts = elements(pfx)?;
    let Some(&(SEQUENCE, auth_safe)) = parts.get(1) else {
        return Err(invalid("missing authSafe"));
    };
    let content = data_content(auth_safe)?;
    let mut keys = Vec::new();
    let mut certificates = Vec::new();
    let (safes, _) = element(content, SEQUENCE)?;
    for (_, info) in elements(safes)? {
        let (oid, rest) = element(info, OID)?;
        let (wrapped, _) = element(rest, EXPLICIT_ZERO)?;
        let contents = if oid == ENCRYPTED_DATA {
            decrypt_data(wrapped, password)?
        } else {
            element(wrapped, OCTET_STRING)?.0.to_vec()
        };
        read_bags(&contents, password, &mut keys, &mut certificates)?;
    }
    if let Some(&(SEQUENCE, mac)) = parts.get(2) {
        verify_mac(mac, content, password)?;
    }
    let Some((key_id, key)) = keys.into_iter().next() else {
        return Err(KeystoreError::Invalid(
            "the keystore holds no private key".to_owned(),
        ));
    };
    certificates.sort_by_key(|(id, _)| *id != key_id);
    Ok(KeyEntry {
        key,
        certificates: certificates
            .into_iter()
            .map(|(_, certificate)| certificate)
            .collect(),
    })
}

fn data_content(info: &[u8]) -> Result<&[u8], KeystoreError> {
    let (oid, rest) = element(info, OID)?;
    if oid != DATA {
        return Err(KeystoreError::Invalid("authSafe is not data".to_owned()));
    }
    let (wrapped, _) = element(rest, EXPLICIT_ZERO)?;
    Ok(element(wrapped, OCTET_STRING)?.0)
}

type Bag = (Vec<u8>, Vec<u8>);

fn read_bags(
    contents: &[u8],
    password: &str,
    keys: &mut Vec<Bag>,
    certificates: &mut Vec<Bag>,
) -> Result<(), KeystoreError> {
    let (bags, _) = element(contents, SEQUENCE)?;
    for (_, bag) in elements(bags)? {
        let (oid, rest) = element(bag, OID)?;
        let (value, rest) = element(rest, EXPLICIT_ZERO)?;
        let key_id = local_key_id(rest)?;
        if oid == KEY_BAG {
            keys.push((key_id, value.to_vec()));
        } else if oid == SHROUDED_KEY_BAG {
            let (shrouded, _) = element(value, SEQUENCE)?;
            let (algorithm, rest) = element(shrouded, SEQUENCE)?;
            let (encrypted, _) = element(rest, OCTET_STRING)?;
            keys.push((key_id, decrypt(algorithm, encrypted, password)?));
        } else if oid == CERT_BAG {
            let (cert_bag, _) = element(value, SEQUENCE)?;
            let (_, rest) = element(cert_bag, OID)?;
            let (wrapped, _) = element(rest, EXPLICIT_ZERO)?;
            certificates.push((key_id, element(wrapped, OCTET_STRING)?.0.to_vec()));
        }
    }
    Ok(())
}

fn local_key_id(attributes: &[u8]) -> Result<Vec<u8>, KeystoreError> {
    if attributes.first() != Some(&SET) {
        return Ok(Vec::new());
    }
    let (set, _) = element(attributes, SET)?;
    for (_, attribute) in elements(set)? {
        let (oid, rest) = element(attribute, OID)?;
        if oid == LOCAL_KEY_ID {
            let (values, _) = element(rest, SET)?;
            return Ok(element(values, OCTET_STRING)?.0.to_vec());
        }
    }
    Ok(Vec::new())
}

fn decrypt_data(wrapped: &[u8], password: &str) -> Result<Vec<u8>, KeystoreError> {
    let (encrypted_data, _) = element(wrapped, SEQUENCE)?;
    let (_, rest) = element(encrypted_data, INTEGER)?;
    let (content_info, _) = element(rest, SEQUENCE)?;
    let (_, rest) = element(content_info, OID)?;
    let (algorithm, rest) = element(rest, SEQUENCE)?;
    let (encrypted, _) = element(rest, IMPLICIT_ZERO)?;
    decrypt(algorithm, encrypted, password)
}

fn decrypt(algorithm: &[u8], encrypted: &[u8], password: &str) -> Result<Vec<u8>, KeystoreError> {
    let (oid, rest) = element(algorithm, OID)?;
    if oid != PBES2 {
        return Err(KeystoreError::Invalid(
            "only PBES2 keystores are supported".to_owned(),
        ));
    }
    let (parameters, _) = element(rest, SEQUENCE)?;
    let (derivation, rest) = element(parameters, SEQUENCE)?;
    let (scheme, _) = element(rest, SEQUENCE)?;
    let (kdf, rest) = element(derivation, OID)?;
    if kdf != PBKDF2 {
        return Err(KeystoreError::Invalid(
            "only PBKDF2 keys are supported".to_owned(),
        ));
    }
    let (kdf_parameters, _) = element(rest, SEQUENCE)?;
    let (salt, rest) = element(kdf_parameters, OCTET_STRING)?;
    let (iterations, rest) = element(rest, INTEGER)?;
    let rest = if rest.first() == Some(&INTEGER) {
        element(rest, INTEGER)?.1
    } else {
        rest
    };
    let prf = if rest.first() == Some(&SEQUENCE) {
        element(element(rest, SEQUENCE)?.0, OID)?.0
    } else {
        HMAC_SHA1
    };
    let (cipher, rest) = element(scheme, OID)?;
    let (iv, _) = element(rest, OCTET_STRING)?;
    let key_length = match cipher {
        AES128_CBC => 16,
        AES256_CBC => 32,
        _ => {
            return Err(KeystoreError::Invalid(
                "only AES-CBC keystores are supported".to_owned(),
            ));
        }
    };
    let mut key = vec![0u8; key_length];
    let rounds = integer(iterations);
    match prf {
        HMAC_SHA256 => pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, rounds, &mut key),
        _ => pbkdf2::pbkdf2_hmac::<Sha1>(password.as_bytes(), salt, rounds, &mut key),
    }
    let mut buffer = encrypted.to_vec();
    let plain = if key_length == 16 {
        cbc::Decryptor::<aes::Aes128>::new_from_slices(&key, iv)
            .ok()
            .and_then(|cipher| {
                cipher
                    .decrypt_padded_mut::<Pkcs7>(&mut buffer)
                    .ok()
                    .map(<[u8]>::to_vec)
            })
    } else {
        cbc::Decryptor::<aes::Aes256>::new_from_slices(&key, iv)
            .ok()
            .and_then(|cipher| {
                cipher
                    .decrypt_padded_mut::<Pkcs7>(&mut buffer)
                    .ok()
                    .map(<[u8]>::to_vec)
            })
    };
    plain.ok_or_else(|| KeystoreError::WrongPassword(BAD_PADDING.to_owned()))
}

fn verify_mac(mac_data: &[u8], content: &[u8], password: &str) -> Result<(), KeystoreError> {
    let (digest_info, rest) = element(mac_data, SEQUENCE)?;
    let (salt, rest) = element(rest, OCTET_STRING)?;
    let iterations = if rest.first() == Some(&INTEGER) {
        integer(element(rest, INTEGER)?.0)
    } else {
        1
    };
    let (algorithm, rest) = element(digest_info, SEQUENCE)?;
    let (expected, _) = element(rest, OCTET_STRING)?;
    let (digest, _) = element(algorithm, OID)?;
    let secret = bmp_password(password);
    let matches = match digest {
        SHA256_DIGEST => {
            mac_matches::<Sha256, Hmac<Sha256>>(&secret, salt, iterations, content, expected)
        }
        SHA1_DIGEST => {
            mac_matches::<Sha1, Hmac<Sha1>>(&secret, salt, iterations, content, expected)
        }
        _ => {
            return Err(KeystoreError::Invalid(
                "unsupported keystore MAC".to_owned(),
            ));
        }
    };
    if matches {
        Ok(())
    } else {
        Err(KeystoreError::WrongPassword(MAC_FAILED.to_owned()))
    }
}

fn mac_matches<D: Digest, M: Mac + hmac::digest::KeyInit>(
    secret: &[u8],
    salt: &[u8],
    iterations: u32,
    content: &[u8],
    expected: &[u8],
) -> bool {
    let key = pkcs12_key::<D>(secret, salt, iterations, <D as Digest>::output_size());
    let Ok(mut mac) = <M as hmac::digest::KeyInit>::new_from_slice(&key) else {
        return false;
    };
    mac.update(content);
    mac.verify_slice(expected).is_ok()
}

fn bmp_password(password: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = password.encode_utf16().flat_map(u16::to_be_bytes).collect();
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

fn pkcs12_key<D: Digest>(password: &[u8], salt: &[u8], iterations: u32, length: usize) -> Vec<u8> {
    let repeat = |source: &[u8]| -> Vec<u8> {
        let size = source.len().div_ceil(HASH_BLOCK) * HASH_BLOCK;
        (0..size)
            .map(|index| source[index % source.len()])
            .collect()
    };
    let mut input = if salt.is_empty() {
        Vec::new()
    } else {
        repeat(salt)
    };
    if !password.is_empty() {
        input.extend(repeat(password));
    }
    let mut out = Vec::new();
    while out.len() < length {
        let mut hash = D::new()
            .chain_update([MAC_KEY_ID; HASH_BLOCK])
            .chain_update(&input)
            .finalize()
            .to_vec();
        for _ in 1..iterations {
            hash = D::digest(&hash).to_vec();
        }
        out.extend_from_slice(&hash);
        let block: Vec<u8> = (0..HASH_BLOCK)
            .map(|index| hash[index % hash.len()])
            .collect();
        for chunk in input.chunks_mut(HASH_BLOCK) {
            let mut carry = 1u16;
            for (byte, add) in chunk.iter_mut().zip(&block).rev() {
                let sum = u16::from(*byte) + u16::from(*add) + carry;
                *byte = sum as u8;
                carry = sum >> 8;
            }
        }
    }
    out.truncate(length);
    out
}
