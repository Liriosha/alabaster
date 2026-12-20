use calcite_ai::brain::mobs::piglin::{
    brute_update_activity, brute_was_hurt_by, maybe_play_activity_sound,
};

use super::super::view::MobCtx;
use super::NetherCtx;
use super::brute::CONVERTED;
use super::piglin_view::{conversion_due, zombify};

pub fn seeing(ctx: &MobCtx<'_>) -> bool {
    matches!(ctx.nether, Some(NetherCtx::Brute(_)))
}

pub fn hurt_by(ctx: &mut MobCtx<'_>, attacker: i32) {
    if seeing(ctx) {
        brute_was_hurt_by(ctx, attacker);
    }
}

pub fn after_brute_brain(ctx: &mut MobCtx<'_>) {
    brute_update_activity(ctx);
    maybe_play_activity_sound(ctx);
    if conversion_due(ctx, CONVERTED) {
        zombify(ctx);
    }
}
