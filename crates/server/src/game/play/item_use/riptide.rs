use calcite_data::{SoundHolder, enchantment_attributes};
use calcite_items::{EquipmentSlot, ItemStack, SoundRef};

use super::super::PlayListener;
use super::super::menu::Acting;
use super::UseContext;
use super::sounds::holder_ref;
use crate::game::entities::projectile::aim;
use crate::game::entities::{Behavior, Entities, Member, Rival};
use crate::physics::Aabb;

const SPIN_TICKS: i32 = 20;
const SPIN_DAMAGE: f32 = 8.0;
const GROUND_LIFT: f32 = 1.199_999_9;
const BOUNCE: f64 = -0.2;
const PLAYERS: i32 = 7;
const THROW_SOUND: SoundHolder = SoundHolder::Registered("minecraft:item.trident.throw");

pub struct SpinStrike {
    pub target: i32,
    pub damage: f32,
    pub weapon: Option<ItemStack>,
    pub slot: EquipmentSlot,
}

#[derive(Default)]
pub struct Spin {
    ticks: i32,
    damage: f32,
    item: Option<ItemStack>,
    slot: EquipmentSlot,
}

pub fn trident_sound(trident: &ItemStack) -> SoundRef<'static> {
    let mut found: Option<(&'static [SoundHolder], i32)> = None;
    for (enchantment, level) in trident.enchantments() {
        let sounds = enchantment_attributes(enchantment).trident_sounds;
        if found.is_none_or(|(_, best)| best < level) && !sounds.is_empty() {
            found = Some((sounds, level));
        }
    }
    holder_ref(match found {
        Some((sounds, level)) => sounds[(level as usize).min(sounds.len()) - 1],
        None => THROW_SOUND,
    })
}

fn launch_vector([y_rot, x_rot]: [f32; 2], strength: f32) -> [f64; 3] {
    let [x, y, z] = aim(x_rot, y_rot, 0.0).map(|axis| axis as f32);
    let distance = (x * x + y * y + z * z).sqrt();
    [x, y, z].map(|axis| f64::from(axis * (strength / distance)))
}

impl PlayListener {
    pub fn spinning(&self) -> bool {
        self.item_use.spin.ticks > 0
    }

    pub(super) fn launch_riptide(
        &mut self,
        stack: &ItemStack,
        strength: f32,
        sound: SoundRef<'static>,
        acting: &mut Acting,
    ) {
        let push = launch_vector(self.movement.body.rotation, strength);
        let body = &mut self.movement.body;
        body.delta = [0, 1, 2].map(|axis| body.delta[axis] + push[axis]);
        body.needs_sync = true;
        self.item_use.spin = Spin {
            ticks: SPIN_TICKS,
            damage: SPIN_DAMAGE,
            item: Some(stack.clone()),
            slot: self.used_item_hand(),
        };
        self.remove_entities_on_shoulder(acting.shared);
        self.entity_data.set_spin_attack(true);
        if self.movement.body.on_ground {
            self.situated_loading(acting.shared, acting.commands, |movement, situation| {
                movement.body.move_by(
                    &situation.place,
                    &situation.physique,
                    [0.0, f64::from(GROUND_LIFT), 0.0],
                );
            });
        }
        let spot = (self.entity_id, self.movement.body.position);
        let mut context = UseContext {
            commands: acting.commands,
            shared: acting.shared,
            scores: acting.scores,
            announcements: &mut acting.others,
            hearing: None,
            entities: None,
        };
        self.entity_sound_for_all(sound, PLAYERS, spot, &mut context);
    }

    pub(in crate::game::play) fn tick_spin(
        &mut self,
        before: &Aabb,
        after: &Aabb,
        (entities, rivals): (&Entities, &[Rival]),
    ) -> Option<SpinStrike> {
        if self.item_use.spin.ticks <= 0 {
            return None;
        }
        self.item_use.spin.ticks -= 1;
        let touched = entities.search_touching(&before.minmax(after), rivals);
        let living = |member: &Member| match member {
            Member::Player(_) => true,
            Member::Entity(id) => entities
                .get(*id)
                .is_some_and(|entity| matches!(entity.behavior, Behavior::Mob(_))),
        };
        let struck = touched
            .iter()
            .find(|member| living(member))
            .and_then(|member| match member {
                Member::Player(connection) => rivals
                    .iter()
                    .find(|rival| rival.connection == *connection)
                    .map(|rival| rival.entity_id),
                Member::Entity(id) => Some(*id),
            });
        let spin = &mut self.item_use.spin;
        let strike = struck.map(|target| SpinStrike {
            target,
            damage: spin.damage,
            weapon: spin.item.clone(),
            slot: spin.slot,
        });
        if strike.is_some() {
            spin.ticks = 0;
            self.movement.body.delta = self.movement.body.delta.map(|axis| axis * BOUNCE);
        } else if touched.is_empty() && self.movement.body.collisions()[1] {
            spin.ticks = 0;
        }
        if self.item_use.spin.ticks <= 0 {
            self.entity_data.set_spin_attack(false);
            self.item_use.spin = Spin::default();
        }
        strike
    }
}
