use calcite_loot::{EntityFacts, EntityParams, ResolvedText};

use super::PlayListener;
use super::body::Footstep;
use super::pose::Pose;
use super::save::Attached;
use crate::game::Shared;
use crate::game::entities::Dismounted;
use crate::physics::Aabb;

#[derive(Default)]
pub struct StoreFacts {
    pub attached: Attached,
    pub vehicle: Option<Box<EntityFacts>>,
    pub looking_at: Option<Box<EntityFacts>>,
    pub texts: Vec<ResolvedText>,
    pub hard_colliders: Vec<Aabb>,
    pub leaving: Option<Box<Leaving>>,
}

pub struct Leaving {
    pub vehicle: i32,
    pub vehicle_at: [f64; 3],
    pub effects: Vec<i32>,
    pub passengers: Vec<u8>,
    pub dismounted: Dismounted<Pose>,
    pub goggles: Option<Footstep>,
}

pub struct TeleportFacts {
    pub hard_colliders: Vec<Aabb>,
    pub leaving: Option<Box<Leaving>>,
}

impl PlayListener {
    pub fn set_store_facts(&mut self, facts: StoreFacts) {
        self.store_facts = facts;
    }

    pub fn set_teleport_facts(&mut self, facts: TeleportFacts) -> TeleportFacts {
        let hard_colliders =
            std::mem::replace(&mut self.store_facts.hard_colliders, facts.hard_colliders);
        let leaving = std::mem::replace(&mut self.store_facts.leaving, facts.leaving);
        TeleportFacts {
            hard_colliders,
            leaving,
        }
    }

    pub(super) fn loot_user(&self, shared: &Shared) -> EntityParams {
        EntityParams {
            this: self.loot_facts(shared),
            texts: self.store_facts.texts.clone(),
            ..EntityParams::default()
        }
    }
}
