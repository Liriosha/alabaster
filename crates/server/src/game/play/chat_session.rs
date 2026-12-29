use calcite_protocol::play::{ChatSession, MessageLink, message_payload};
use sha2::{Digest, Sha256};

use super::last_seen::SignatureBytes;

pub fn same_key(old: &ChatSession, new: &ChatSession) -> bool {
    old.expires_at == new.expires_at
        && old.public_key == new.public_key
        && old.key_signature == new.key_signature
}

pub fn expired(session: &ChatSession, now: i64) -> bool {
    session.expires_at < now
}

pub struct Body<'a> {
    pub content: &'a str,
    pub timestamp: i64,
    pub salt: i64,
    pub last_seen: &'a [SignatureBytes],
}

pub enum ChainProblem {
    MissingProfileKey,
    ChainBroken,
    ExpiredProfileKey,
    InvalidSignature,
    OutOfOrderChat,
    InvalidCommandSignature,
}

impl ChainProblem {
    pub fn key(&self) -> &'static str {
        match self {
            ChainProblem::MissingProfileKey => "chat.disabled.missingProfileKey",
            ChainProblem::ChainBroken => "chat.disabled.chain_broken",
            ChainProblem::ExpiredProfileKey => "chat.disabled.expiredProfileKey",
            ChainProblem::InvalidSignature => "chat.disabled.invalid_signature",
            ChainProblem::OutOfOrderChat => "chat.disabled.out_of_order_chat",
            ChainProblem::InvalidCommandSignature => "chat.disabled.invalid_command_signature",
        }
    }
}

pub struct MessageChain {
    sender: u128,
    session: u128,
    next_index: Option<i32>,
    last_timestamp: i64,
}

impl MessageChain {
    pub fn new(sender: u128, session: u128) -> MessageChain {
        MessageChain {
            sender,
            session,
            next_index: Some(0),
            last_timestamp: 0,
        }
    }

    pub fn set_broken(&mut self) {
        self.next_index = None;
    }

    pub fn unpack(
        &mut self,
        session: &ChatSession,
        signature: Option<&SignatureBytes>,
        body: &Body,
        now: i64,
    ) -> Result<i32, ChainProblem> {
        let signature = signature.ok_or(ChainProblem::MissingProfileKey)?;
        if expired(session, now) {
            return Err(ChainProblem::ExpiredProfileKey);
        }
        let index = self.next_index.ok_or(ChainProblem::ChainBroken)?;
        if body.timestamp < self.last_timestamp {
            self.next_index = None;
            return Err(ChainProblem::OutOfOrderChat);
        }
        self.last_timestamp = body.timestamp;
        let link = MessageLink {
            index,
            sender: self.sender,
            session: self.session,
        };
        let payload = message_payload(
            &link,
            body.content,
            body.timestamp,
            body.salt,
            body.last_seen.iter().map(|signature| &**signature),
        );
        let digest = Sha256::digest(&payload);
        if session
            .public_key
            .pkcs1v15_verify_prehash::<Sha256>(&digest, signature.as_slice())
            .is_err()
        {
            self.next_index = None;
            return Err(ChainProblem::InvalidSignature);
        }
        self.next_index = index.checked_add(1);
        Ok(index)
    }
}
