use std::io::{self, ErrorKind};

use calcite_protocol::crypto::SECRET_BYTES;
use calcite_protocol::login::{self, EncryptionRequest};
use rsa::PublicKey;
use rsa::pkcs8::DecodePublicKey;

pub struct KeyAnswer {
    pub secret: Vec<u8>,
    pub packet: Vec<u8>,
}

pub fn new_secret() -> Vec<u8> {
    let mut secret = vec![0u8; SECRET_BYTES];
    getrandom::fill(&mut secret).expect("the system random source works");
    secret
}

pub fn answer(
    request: &EncryptionRequest,
    secret: Vec<u8>,
    challenge: &[u8],
) -> io::Result<KeyAnswer> {
    let key = PublicKey::from_public_key_der(&request.public_key)
        .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string()))?;
    let encrypt = |data: &[u8]| {
        key.pkcs1v15_encrypt(data)
            .map_err(|error| io::Error::new(ErrorKind::InvalidInput, error.to_string()))
    };
    let packet = login::key(&encrypt(&secret)?, &encrypt(challenge)?);
    Ok(KeyAnswer { secret, packet })
}
