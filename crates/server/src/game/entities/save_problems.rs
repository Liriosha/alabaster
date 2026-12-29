use super::Entity;
use super::mob::{self, MobKind, mannequin};
use super::mob_problems::POSES;
use crate::game::Problems;

pub fn report_save(entity: &Entity, problems: &mut Problems) {
    if !mob::state(entity).is_some_and(|mob| matches!(mob.kind, MobKind::Mannequin(_))) {
        return;
    }
    let pose = entity.data.pose();
    if mannequin::saves_pose(pose) {
        return;
    }
    if let Some(name) = usize::try_from(pose).ok().and_then(|pose| POSES.get(pose)) {
        problems.report(format!(
            "Failed to encode value '{}' to field 'pose': Invalid pose: {name}",
            name.to_uppercase()
        ));
    }
}
