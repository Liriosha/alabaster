use getrandom::SysRng;
use rsa::PrivateKey;
use rsa::pkcs8::EncodePublicKey;

pub struct ServerKey {
    private: PrivateKey,
    public_der: Vec<u8>,
}

impl ServerKey {
    pub fn generate(bits: usize) -> Result<ServerKey, String> {
        let private = PrivateKey::new(&mut SysRng, bits).map_err(|error| error.to_string())?;
        let public_der = private
            .to_public_key()
            .to_public_key_der()
            .map_err(|error| error.to_string())?
            .into_vec();
        Ok(ServerKey {
            private,
            public_der,
        })
    }

    pub fn public_der(&self) -> &[u8] {
        &self.public_der
    }

    pub fn decrypt(&self, data: &[u8]) -> Option<Vec<u8>> {
        self.private.pkcs1v15_decrypt(data).ok()
    }
}
