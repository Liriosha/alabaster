use super::chat::{ChatSession, SIGNATURE_BYTES, encoded_key};

const MESSAGE_VERSION: i32 = 1;
const MILLIS_PER_SECOND: i64 = 1000;
const EMPTY_CHECKSUM: i8 = 1;

pub struct MessageLink {
    pub index: i32,
    pub sender: u128,
    pub session: u128,
}

pub fn message_payload<'a>(
    link: &MessageLink,
    content: &str,
    timestamp: i64,
    salt: i64,
    last_seen: impl ExactSizeIterator<Item = &'a [u8; SIGNATURE_BYTES]>,
) -> Vec<u8> {
    let content = content.as_bytes();
    let mut payload = Vec::with_capacity(64 + content.len() + last_seen.len() * SIGNATURE_BYTES);
    payload.extend_from_slice(&MESSAGE_VERSION.to_be_bytes());
    payload.extend_from_slice(&link.sender.to_be_bytes());
    payload.extend_from_slice(&link.session.to_be_bytes());
    payload.extend_from_slice(&link.index.to_be_bytes());
    payload.extend_from_slice(&salt.to_be_bytes());
    payload.extend_from_slice(&timestamp.div_euclid(MILLIS_PER_SECOND).to_be_bytes());
    payload.extend_from_slice(&(content.len() as i32).to_be_bytes());
    payload.extend_from_slice(content);
    payload.extend_from_slice(&(last_seen.len() as i32).to_be_bytes());
    for signature in last_seen {
        payload.extend_from_slice(signature);
    }
    payload
}

pub fn key_payload(profile_id: u128, session: &ChatSession) -> Vec<u8> {
    let key = encoded_key(&session.public_key);
    let mut payload = Vec::with_capacity(24 + key.len());
    payload.extend_from_slice(&profile_id.to_be_bytes());
    payload.extend_from_slice(&session.expires_at.to_be_bytes());
    payload.extend_from_slice(&key);
    payload
}

pub fn last_seen_checksum<'a>(last_seen: impl Iterator<Item = &'a [u8; SIGNATURE_BYTES]>) -> i8 {
    let sum = last_seen.fold(1i32, |sum, signature| {
        let hash = signature.iter().fold(1i32, |hash, &byte| {
            hash.wrapping_mul(31).wrapping_add(i32::from(byte as i8))
        });
        sum.wrapping_mul(31).wrapping_add(hash)
    });
    match sum as i8 {
        0 => EMPTY_CHECKSUM,
        byte => byte,
    }
}
