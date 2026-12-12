use super::{PlayerAdvancements, Rewards};

impl PlayerAdvancements {
    pub fn grant(&mut self, advancement: u16, rewards: &mut Rewards) -> bool {
        if self.is_done(advancement) {
            return false;
        }
        for criterion in self.progress(advancement).remaining() {
            self.award(advancement, criterion, rewards);
        }
        true
    }

    pub fn revoke(&mut self, advancement: u16) -> bool {
        let completed = self.progress(advancement).completed();
        if completed.is_empty() {
            return false;
        }
        for criterion in completed {
            self.revoke_criterion(advancement, criterion);
        }
        true
    }

    pub fn grant_criterion(
        &mut self,
        advancement: u16,
        criterion: usize,
        rewards: &mut Rewards,
    ) -> bool {
        self.award(advancement, criterion, rewards)
    }

    pub fn revoke_criterion(&mut self, advancement: u16, criterion: usize) -> bool {
        let set = self.set.clone();
        let definition = set.get(advancement);
        let progress = self.progress(advancement);
        let was_done = progress.is_done(definition);
        let revoked = progress.revoke(criterion);
        if revoked {
            self.listeners_stale = true;
            self.grow_listener_maps(advancement);
            self.progress_changed.insert(self.marked(advancement));
        }
        if was_done && !self.is_done(advancement) {
            self.update_root(advancement);
        }
        revoked
    }
}
