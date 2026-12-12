use super::PlayListener;

impl PlayListener {
    pub fn give_experience_points(&mut self, points: i32) -> Option<f32> {
        self.vitals
            .give_experience_points(points, &mut self.entity_data, self.timers.age)
    }

    pub fn give_experience_levels(&mut self, levels: i32) -> Option<f32> {
        self.vitals.give_experience_levels(levels, self.timers.age)
    }

    pub fn set_experience_points(&mut self, points: i32) -> bool {
        self.vitals.set_experience_points(points)
    }

    pub fn set_experience_levels(&mut self, levels: i32) {
        self.vitals.set_experience_levels(levels);
    }

    pub fn experience_points(&self) -> i32 {
        self.vitals.experience_points()
    }
}
