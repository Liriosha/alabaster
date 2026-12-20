use std::path::Path;
use std::process::{Command, Stdio};

use calcite_vanilla::Vanilla;

pub const KEYSTORE: &str = "management.p12";
pub const PASSWORD: &str = "keystore-pass";

pub fn create_keystore(manifest_dir: &str, dir: &Path) {
    let java = Vanilla::locate(Path::new(manifest_dir)).java();
    let keytool = java.with_file_name("keytool");
    let status = Command::new(keytool)
        .args([
            "-genkeypair",
            "-alias",
            "management",
            "-keyalg",
            "RSA",
            "-keysize",
            "2048",
            "-validity",
            "3650",
        ])
        .args([
            "-dname",
            "CN=localhost",
            "-storetype",
            "PKCS12",
            "-keystore",
            KEYSTORE,
            "-storepass",
            PASSWORD,
            "-keypass",
            PASSWORD,
        ])
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("keytool runs");
    assert!(status.success(), "keytool makes the keystore");
}
