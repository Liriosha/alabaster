use std::net::SocketAddr;

use calcite_bot::Client;
use calcite_bot::encryption;
use calcite_protocol::crypto::server_hash;
use calcite_protocol::login;

use super::login::{Scenario, compare_scenarios, hello};
use super::services::{
    CROWDED, GARBLED, GHOST, MISFILED, MockServices, NAMELESS, OUTAGE, PREMIUM, TWICE,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyAnswer {
    Valid,
    WrongChallenge,
    ShortSecret,
    Twice,
}

#[derive(Clone, Copy)]
pub struct Key<'a> {
    account: &'a str,
    answer: KeyAnswer,
}

impl Key<'_> {
    pub fn valid(account: &str) -> Key<'_> {
        Key {
            account,
            answer: KeyAnswer::Valid,
        }
    }
}

fn answered(name: &'static str, account: &'static str, answer: KeyAnswer) -> Scenario {
    Scenario {
        key: Some(Key { account, answer }),
        ..Scenario::new(name, vec![hello(account)])
    }
}

fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            reaches_registries: true,
            ..answered("premium player", PREMIUM, KeyAnswer::Valid)
        },
        answered("unknown session", GHOST, KeyAnswer::Valid),
        answered("services down", OUTAGE, KeyAnswer::Valid),
        answered("garbled session", GARBLED, KeyAnswer::Valid),
        answered("profile without id", NAMELESS, KeyAnswer::Valid),
        answered("profile id with a bad digit", MISFILED, KeyAnswer::Valid),
        answered("profile id one digit too long", CROWDED, KeyAnswer::Valid),
        answered("wrong challenge", "Fumbler", KeyAnswer::WrongChallenge),
        answered("short secret", "Shorty", KeyAnswer::ShortSecret),
        answered("key twice", TWICE, KeyAnswer::Twice),
        Scenario::new(
            "hello twice before the key",
            vec![hello("Echo"), hello("Echo")],
        ),
        Scenario::new(
            "acknowledged before the key",
            vec![hello("Eager"), login::login_acknowledged()],
        ),
    ]
}

pub fn answer(
    client: &mut Client,
    packet: &[u8],
    key: Option<Key>,
    services: Option<&MockServices>,
) -> String {
    let request = login::read_encryption_request(packet).expect("vanilla's encryption request");
    let shown = format!(
        "encryption request id {:?} key {} bytes challenge {} bytes authenticate {}",
        request.server_id,
        request.public_key.len(),
        request.challenge.len(),
        request.authenticate
    );
    let (Some(key), Some(services)) = (key, services) else {
        return shown;
    };
    let secret = encryption::new_secret();
    let (secret, challenge) = match key.answer {
        KeyAnswer::Valid | KeyAnswer::Twice => {
            services.expect_join(key.account, &server_hash(&secret, &request.public_key));
            (secret, request.challenge.clone())
        }
        KeyAnswer::WrongChallenge => (secret, request.challenge.iter().map(|byte| !byte).collect()),
        KeyAnswer::ShortSecret => (secret[1..].to_vec(), request.challenge.clone()),
    };
    let answer = encryption::answer(&request, secret, &challenge).expect("the server key encrypts");
    let mut sent = vec![answer.packet];
    if key.answer == KeyAnswer::Twice {
        sent.push(login::key(&[], &[]));
    }
    client.send_together(&sent).expect("key sent");
    if matches!(key.answer, KeyAnswer::Valid | KeyAnswer::Twice) {
        client
            .enable_encryption(&answer.secret)
            .expect("valid secrets are 16 bytes");
    }
    shown
}

pub fn compare(
    vanilla: SocketAddr,
    vanilla_services: &MockServices,
    ours: SocketAddr,
    our_services: &MockServices,
) -> Vec<String> {
    compare_scenarios(
        &scenarios(),
        (vanilla, Some(vanilla_services)),
        (ours, Some(our_services)),
    )
}
