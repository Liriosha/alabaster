use calcite_java::JavaHashSet;
use calcite_protocol::play;

use super::super::component::{Component, HoverEvent, NAMED_COLORS, Style, TextColor, encode};
use super::{Packets, Scoreboard};

const FRIENDLY_FIRE: u8 = 1;
const SEE_INVISIBLES: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Visibility {
    #[default]
    Always,
    Never,
    HideForOtherTeams,
    HideForOwnTeam,
}

pub const VISIBILITIES: [(&str, Visibility); 4] = [
    ("always", Visibility::Always),
    ("never", Visibility::Never),
    ("hideForOtherTeams", Visibility::HideForOtherTeams),
    ("hideForOwnTeam", Visibility::HideForOwnTeam),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CollisionRule {
    #[default]
    Always,
    Never,
    PushOtherTeams,
    PushOwnTeam,
}

pub const COLLISION_RULES: [(&str, CollisionRule); 4] = [
    ("always", CollisionRule::Always),
    ("never", CollisionRule::Never),
    ("pushOtherTeams", CollisionRule::PushOtherTeams),
    ("pushOwnTeam", CollisionRule::PushOwnTeam),
];

impl Visibility {
    pub fn name(self) -> &'static str {
        VISIBILITIES[self as usize].0
    }
}

impl CollisionRule {
    pub fn name(self) -> &'static str {
        COLLISION_RULES[self as usize].0
    }
}

pub fn teams_allow_damage(team: Option<&Team>, other: Option<&str>) -> bool {
    crate::world::loot_world::damage_allowed(
        team.map(|team| (team.name.as_str(), team.friendly_fire)),
        other,
    )
}

#[derive(Clone, Debug)]
pub struct Team {
    pub name: String,
    pub display_name: Component,
    pub prefix: Component,
    pub suffix: Component,
    pub friendly_fire: bool,
    pub see_invisibles: bool,
    pub name_tag_visibility: Visibility,
    pub death_message_visibility: Visibility,
    pub color: Option<usize>,
    pub collision_rule: CollisionRule,
    members: JavaHashSet<String>,
}

impl Team {
    pub fn new(name: &str) -> Team {
        Team {
            name: name.to_owned(),
            display_name: Component::literal(name.to_owned()),
            prefix: Component::empty(),
            suffix: Component::empty(),
            friendly_fire: true,
            see_invisibles: true,
            name_tag_visibility: Visibility::Always,
            death_message_visibility: Visibility::Always,
            color: None,
            collision_rule: CollisionRule::Always,
            members: JavaHashSet::default(),
        }
    }

    pub fn copy_settings(&mut self, other: &Team) {
        self.display_name = other.display_name.clone();
        self.prefix = other.prefix.clone();
        self.suffix = other.suffix.clone();
        self.friendly_fire = other.friendly_fire;
        self.see_invisibles = other.see_invisibles;
        self.name_tag_visibility = other.name_tag_visibility;
        self.death_message_visibility = other.death_message_visibility;
        self.color = other.color;
        self.collision_rule = other.collision_rule;
    }

    pub fn members(&self) -> Vec<&str> {
        self.members.iter().map(String::as_str).collect()
    }

    pub fn formatted_display_name(&self) -> Component {
        let style = Style {
            insertion: Some(self.name.clone()),
            hover_event: Some(Box::new(HoverEvent::Text(Component::literal(
                self.name.clone(),
            )))),
            ..Style::default()
        };
        let name = self.display_name.clone().with_style(&style);
        self.colored(name.in_square_brackets())
    }

    pub fn format_name(&self, member: Component) -> Component {
        let mut name = Component::empty();
        name.siblings = vec![self.prefix.clone(), member, self.suffix.clone()];
        self.colored(name)
    }

    fn colored(&self, component: Component) -> Component {
        match self.color {
            Some(color) => component.with_style(&Style {
                color: Some(TextColor::Named(NAMED_COLORS[color])),
                ..Style::default()
            }),
            None => component,
        }
    }

    fn add_member(&mut self, player: &str) -> bool {
        self.members.insert(player.to_owned())
    }

    fn remove_member(&mut self, player: &str) {
        self.members.remove(player);
    }

    fn display(&self) -> play::TeamDisplay {
        let mut options = 0;
        if self.friendly_fire {
            options |= FRIENDLY_FIRE;
        }
        if self.see_invisibles {
            options |= SEE_INVISIBLES;
        }
        play::TeamDisplay {
            display_name: encode(&self.display_name),
            prefix: encode(&self.prefix),
            suffix: encode(&self.suffix),
            name_tag_visibility: self.name_tag_visibility as i32,
            collision_rule: self.collision_rule as i32,
            color: self.color.map(|color| color as i32),
            options,
        }
    }

    pub fn add_packet(&self) -> Vec<u8> {
        play::add_team(&self.name, &self.display(), &self.members())
    }
}

impl Scoreboard {
    pub fn team(&self, name: &str) -> Option<&Team> {
        self.teams.get(name)
    }

    pub fn teams(&self) -> impl Iterator<Item = &Team> {
        self.teams.values()
    }

    pub fn team_count(&self) -> usize {
        self.teams.len()
    }

    pub fn team_of(&self, player: &str) -> Option<&Team> {
        self.teams.get(self.teams_by_player.get(player)?)
    }

    pub fn add_team(&mut self, team: Team, out: &mut Packets) {
        out.push(team.add_packet());
        self.teams.insert(team.name.clone(), team);
        self.dirty = true;
    }

    pub fn modify_team(&mut self, name: &str, change: impl FnOnce(&mut Team), out: &mut Packets) {
        let Some(team) = self.teams.get_mut(name) else {
            return;
        };
        change(team);
        self.mirror.set_friendly_fire(name, team.friendly_fire);
        out.push(play::change_team(name, &team.display()));
        self.dirty = true;
    }

    pub fn remove_team(&mut self, name: &str, out: &mut Packets) {
        let Some(team) = self.teams.remove(name) else {
            return;
        };
        for member in team.members.iter() {
            self.teams_by_player.remove(member);
            self.mirror.leave_team(member);
        }
        self.mirror.set_friendly_fire(name, true);
        out.push(play::remove_team(name));
        self.dirty = true;
    }

    pub fn add_to_team(&mut self, player: &str, team: &str, out: &mut Packets) -> bool {
        self.remove_from_team(player, out);
        let Some(joined) = self.teams.get_mut(team) else {
            return false;
        };
        self.teams_by_player
            .insert(player.to_owned(), team.to_owned());
        self.mirror.join_team(player, team);
        if !joined.add_member(player) {
            return false;
        }
        out.push(play::join_team(team, player));
        self.dirty = true;
        true
    }

    pub fn remove_from_team(&mut self, player: &str, out: &mut Packets) -> bool {
        let Some(name) = self.teams_by_player.remove(player) else {
            return false;
        };
        self.mirror.leave_team(player);
        if let Some(team) = self.teams.get_mut(&name) {
            team.remove_member(player);
        }
        out.push(play::leave_team(&name, player));
        self.dirty = true;
        true
    }
}
