use super::kinds::MemoryKind;
use super::memory::{
    Entities, EntityRef, GlobalPos, Hurt, Memory, PositionTracker, Positions, Uuids,
    VisibleEntities, WalkTarget,
};

pub const HOME: Memory<GlobalPos> = Memory::of(MemoryKind::Home);
pub const JOB_SITE: Memory<GlobalPos> = Memory::of(MemoryKind::JobSite);
pub const POTENTIAL_JOB_SITE: Memory<GlobalPos> = Memory::of(MemoryKind::PotentialJobSite);
pub const MEETING_POINT: Memory<GlobalPos> = Memory::of(MemoryKind::MeetingPoint);
pub const SECONDARY_JOB_SITE: Memory<Positions> = Memory::of(MemoryKind::SecondaryJobSite);
pub const NEAREST_LIVING_ENTITIES: Memory<Entities> = Memory::of(MemoryKind::Mobs);
pub const NEAREST_VISIBLE_LIVING_ENTITIES: Memory<VisibleEntities> =
    Memory::of(MemoryKind::VisibleMobs);
pub const VISIBLE_VILLAGER_BABIES: Memory<Entities> = Memory::of(MemoryKind::VisibleVillagerBabies);
pub const NEAREST_PLAYERS: Memory<Entities> = Memory::of(MemoryKind::NearestPlayers);
pub const NEAREST_VISIBLE_PLAYER: Memory<EntityRef> = Memory::of(MemoryKind::NearestVisiblePlayer);
pub const NEAREST_VISIBLE_ATTACKABLE_PLAYER: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestVisibleTargetablePlayer);
pub const NEAREST_VISIBLE_ATTACKABLE_PLAYERS: Memory<Entities> =
    Memory::of(MemoryKind::NearestVisibleTargetablePlayers);
pub const WALK_TARGET: Memory<WalkTarget> = Memory::of(MemoryKind::WalkTarget);
pub const LOOK_TARGET: Memory<PositionTracker> = Memory::of(MemoryKind::LookTarget);
pub const ATTACK_TARGET: Memory<EntityRef> = Memory::of(MemoryKind::AttackTarget);
pub const ATTACK_COOLING_DOWN: Memory<bool> = Memory::of(MemoryKind::AttackCoolingDown);
pub const INTERACTION_TARGET: Memory<EntityRef> = Memory::of(MemoryKind::InteractionTarget);
pub const BREED_TARGET: Memory<EntityRef> = Memory::of(MemoryKind::BreedTarget);
pub const RIDE_TARGET: Memory<EntityRef> = Memory::of(MemoryKind::RideTarget);
pub const PATH: Memory<()> = Memory::of(MemoryKind::Path);
pub const DOORS_TO_CLOSE: Memory<Positions> = Memory::of(MemoryKind::DoorsToClose);
pub const NEAREST_BED: Memory<[i32; 3]> = Memory::of(MemoryKind::NearestBed);
pub const HURT_BY: Memory<Hurt> = Memory::of(MemoryKind::HurtBy);
pub const HURT_BY_ENTITY: Memory<EntityRef> = Memory::of(MemoryKind::HurtByEntity);
pub const AVOID_TARGET: Memory<EntityRef> = Memory::of(MemoryKind::AvoidTarget);
pub const NEAREST_HOSTILE: Memory<EntityRef> = Memory::of(MemoryKind::NearestHostile);
pub const NEAREST_ATTACKABLE: Memory<EntityRef> = Memory::of(MemoryKind::NearestAttackable);
pub const HIDING_PLACE: Memory<GlobalPos> = Memory::of(MemoryKind::HidingPlace);
pub const HEARD_BELL_TIME: Memory<i64> = Memory::of(MemoryKind::HeardBellTime);
pub const CANT_REACH_WALK_TARGET_SINCE: Memory<i64> =
    Memory::of(MemoryKind::CantReachWalkTargetSince);
pub const GOLEM_DETECTED_RECENTLY: Memory<bool> = Memory::of(MemoryKind::GolemDetectedRecently);
pub const DANGER_DETECTED_RECENTLY: Memory<bool> = Memory::of(MemoryKind::DangerDetectedRecently);
pub const LAST_SLEPT: Memory<i64> = Memory::of(MemoryKind::LastSlept);
pub const LAST_WOKEN: Memory<i64> = Memory::of(MemoryKind::LastWoken);
pub const LAST_WORKED_AT_POI: Memory<i64> = Memory::of(MemoryKind::LastWorkedAtPoi);
pub const NEAREST_VISIBLE_ADULT: Memory<EntityRef> = Memory::of(MemoryKind::NearestVisibleAdult);
pub const NEAREST_VISIBLE_WANTED_ITEM: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestVisibleWantedItem);
pub const TEMPTING_PLAYER: Memory<EntityRef> = Memory::of(MemoryKind::TemptingPlayer);
pub const TEMPTATION_COOLDOWN_TICKS: Memory<i32> = Memory::of(MemoryKind::TemptationCooldownTicks);
pub const GAZE_COOLDOWN_TICKS: Memory<i32> = Memory::of(MemoryKind::GazeCooldownTicks);
pub const LONG_JUMP_COOLDOWN_TICKS: Memory<i32> = Memory::of(MemoryKind::LongJumpCoolingDown);
pub const LONG_JUMP_MID_JUMP: Memory<bool> = Memory::of(MemoryKind::LongJumpMidJump);
pub const RAM_COOLDOWN_TICKS: Memory<i32> = Memory::of(MemoryKind::RamCooldownTicks);
pub const RAM_TARGET: Memory<[f64; 3]> = Memory::of(MemoryKind::RamTarget);
pub const CHARGE_COOLDOWN_TICKS: Memory<i32> = Memory::of(MemoryKind::ChargeCooldownTicks);
pub const ATTACK_TARGET_COOLDOWN: Memory<i32> = Memory::of(MemoryKind::AttackTargetCooldown);
pub const IS_IN_WATER: Memory<()> = Memory::of(MemoryKind::IsInWater);
pub const IS_PREGNANT: Memory<()> = Memory::of(MemoryKind::IsPregnant);
pub const IS_PANICKING: Memory<bool> = Memory::of(MemoryKind::IsPanicking);
pub const ANGRY_AT: Memory<u128> = Memory::of(MemoryKind::AngryAt);
pub const UNIVERSAL_ANGER: Memory<bool> = Memory::of(MemoryKind::UniversalAnger);
pub const ITEM_PICKUP_COOLDOWN_TICKS: Memory<i32> = Memory::of(MemoryKind::ItemPickupCooldownTicks);
pub const SNIFFER_SNIFFING_TARGET: Memory<[i32; 3]> = Memory::of(MemoryKind::SnifferSniffingTarget);
pub const SNIFFER_DIGGING: Memory<bool> = Memory::of(MemoryKind::SnifferDigging);
pub const SNIFFER_HAPPY: Memory<bool> = Memory::of(MemoryKind::SnifferHappy);
pub const SNIFF_COOLDOWN: Memory<()> = Memory::of(MemoryKind::SniffCooldown);
pub const SNIFFER_EXPLORED_POSITIONS: Memory<Positions> =
    Memory::of(MemoryKind::SnifferExploredPositions);
pub const VISITED_BLOCK_POSITIONS: Memory<Positions> =
    Memory::of(MemoryKind::VisitedBlockPositions);
pub const UNREACHABLE_TRANSPORT_BLOCK_POSITIONS: Memory<Positions> =
    Memory::of(MemoryKind::UnreachableTransportBlockPositions);
pub const TRANSPORT_ITEMS_COOLDOWN_TICKS: Memory<i32> =
    Memory::of(MemoryKind::TransportItemsCooldownTicks);
pub const PLAY_DEAD_TICKS: Memory<i32> = Memory::of(MemoryKind::PlayDeadTicks);
pub const HAS_HUNTING_COOLDOWN: Memory<bool> = Memory::of(MemoryKind::HasHuntingCooldown);
pub const PACIFIED: Memory<bool> = Memory::of(MemoryKind::Pacified);
pub const NEAREST_REPELLENT: Memory<[i32; 3]> = Memory::of(MemoryKind::NearestRepellent);
pub const NEAREST_VISIBLE_ADULT_PIGLIN: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestVisibleAdultPiglin);
pub const NEAREST_VISIBLE_ADULT_HOGLINS: Memory<Entities> =
    Memory::of(MemoryKind::NearestVisibleAdultHoglins);
pub const VISIBLE_ADULT_PIGLIN_COUNT: Memory<i32> = Memory::of(MemoryKind::VisibleAdultPiglinCount);
pub const VISIBLE_ADULT_HOGLIN_COUNT: Memory<i32> = Memory::of(MemoryKind::VisibleAdultHoglinCount);
pub const UNREACHABLE_TONGUE_TARGETS: Memory<Uuids> =
    Memory::of(MemoryKind::UnreachableTongueTargets);
pub const LIKED_PLAYER: Memory<u128> = Memory::of(MemoryKind::LikedPlayer);
pub const LIKED_NOTEBLOCK: Memory<GlobalPos> = Memory::of(MemoryKind::LikedNoteblock);
pub const LIKED_NOTEBLOCK_COOLDOWN_TICKS: Memory<i32> =
    Memory::of(MemoryKind::LikedNoteblockCooldownTicks);
pub const BREEZE_JUMP_COOLDOWN: Memory<()> = Memory::of(MemoryKind::BreezeJumpCooldown);
pub const BREEZE_SHOOT: Memory<()> = Memory::of(MemoryKind::BreezeShoot);
pub const BREEZE_SHOOT_CHARGING: Memory<()> = Memory::of(MemoryKind::BreezeShootCharging);
pub const BREEZE_SHOOT_RECOVERING: Memory<()> = Memory::of(MemoryKind::BreezeShootRecover);
pub const BREEZE_SHOOT_COOLDOWN: Memory<()> = Memory::of(MemoryKind::BreezeShootCooldown);
pub const BREEZE_JUMP_INHALING: Memory<()> = Memory::of(MemoryKind::BreezeJumpInhaling);
pub const BREEZE_JUMP_TARGET: Memory<[i32; 3]> = Memory::of(MemoryKind::BreezeJumpTarget);
pub const BREEZE_LEAVING_WATER: Memory<()> = Memory::of(MemoryKind::BreezeLeavingWater);
pub const ROAR_TARGET: Memory<EntityRef> = Memory::of(MemoryKind::RoarTarget);
pub const DISTURBANCE_LOCATION: Memory<[i32; 3]> = Memory::of(MemoryKind::DisturbanceLocation);
pub const RECENT_PROJECTILE: Memory<()> = Memory::of(MemoryKind::RecentProjectile);
pub const IS_SNIFFING: Memory<()> = Memory::of(MemoryKind::IsSniffing);
pub const IS_EMERGING: Memory<()> = Memory::of(MemoryKind::IsEmerging);
pub const ROAR_SOUND_DELAY: Memory<()> = Memory::of(MemoryKind::RoarSoundDelay);
pub const DIG_COOLDOWN: Memory<()> = Memory::of(MemoryKind::DigCooldown);
pub const ROAR_SOUND_COOLDOWN: Memory<()> = Memory::of(MemoryKind::RoarSoundCooldown);
pub const TOUCH_COOLDOWN: Memory<()> = Memory::of(MemoryKind::TouchCooldown);
pub const VIBRATION_COOLDOWN: Memory<()> = Memory::of(MemoryKind::VibrationCooldown);
pub const SONIC_BOOM_COOLDOWN: Memory<()> = Memory::of(MemoryKind::SonicBoomCooldown);
pub const SONIC_BOOM_SOUND_COOLDOWN: Memory<()> = Memory::of(MemoryKind::SonicBoomSoundCooldown);
pub const SONIC_BOOM_SOUND_DELAY: Memory<()> = Memory::of(MemoryKind::SonicBoomSoundDelay);
