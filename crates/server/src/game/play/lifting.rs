use super::PlayListener;
use super::relative::Relatives;
use crate::outbox::Outbox;

impl PlayListener {
    pub fn lift_in_geyser(&mut self, limit: f64, speed: f64) {
        self.movement.body.cap_gliding_fall();
        if !self.flying() && self.vehicle().is_none() && self.movement.body.delta[1] < limit {
            self.movement.body.delta[1] += speed;
        }
    }

    pub fn push_up(&mut self, commands: &Outbox, height: f64) {
        let every = Relatives::position([true; 3])
            .union(Relatives::ROTATION)
            .union(Relatives::DELTA);
        self.movement
            .teleport(commands, [0.0, height, 0.0], [0.0, 0.0], every);
    }
}
