use std::io;
use std::path::Path;

use calcite_codec::{
    DataResult, Fields, boolean, enum_name, field, int, list, map, optional_field, string,
};
use calcite_nbt::{Compound, Tag};
use calcite_world::{Parsed, decode_entries, map_entry, map_result, write_saved_data};

use super::super::component::{Component, Decoding, NAMED_COLORS, decode, encode};
use super::super::text::compound;
use super::criteria::RENDER_TYPES;
use super::{
    COLLISION_RULES, CollisionRule, Criteria, Key, NumberFormat, Objective, Packets, RenderType,
    SLOT_COUNT, Score, Scoreboard, Team, VISIBILITIES, Visibility, slot_name,
};
use crate::log::{self, SERVER_THREAD};
use crate::world::saved_reads::{MINECRAFT, report_invalid, report_unreadable};

pub const SCOREBOARD_FILE: &str = "scoreboard";
const OBJECTIVES: &str = "Objectives";
const PLAYER_SCORES: &str = "PlayerScores";
const DISPLAY_SLOTS: &str = "DisplaySlots";
const NAME: &str = "Name";
const CRITERIA: &str = "CriteriaName";
const DISPLAY_NAME: &str = "DisplayName";
const RENDER_TYPE: &str = "RenderType";
const AUTO_UPDATE: &str = "display_auto_update";
const FORMAT: &str = "format";
const OBJECTIVE: &str = "Objective";
const SCORE: &str = "Score";
const LOCKED: &str = "Locked";
const DISPLAY: &str = "display";
const TEAMS: &str = "Teams";
const TEAM_COLOR: &str = "TeamColor";
const FRIENDLY_FIRE: &str = "AllowFriendlyFire";
const SEE_INVISIBLES: &str = "SeeFriendlyInvisibles";
const PREFIX: &str = "MemberNamePrefix";
const SUFFIX: &str = "MemberNameSuffix";
const NAME_TAGS: &str = "NameTagVisibility";
const DEATH_MESSAGES: &str = "DeathMessageVisibility";
const COLLISION: &str = "CollisionRule";
const PLAYERS: &str = "Players";

pub struct ScoreboardFile {
    saved: Compound,
    missing: bool,
}

#[derive(Default)]
struct Packed {
    objectives: Vec<Objective>,
    scores: Vec<PackedScore>,
    slots: Vec<(usize, String)>,
    teams: Vec<PackedTeam>,
}

struct PackedScore {
    owner: String,
    objective: String,
    score: Score,
}

struct PackedTeam {
    settings: Team,
    display_name: Option<Component>,
    members: Vec<String>,
}

impl ScoreboardFile {
    pub fn load(stored: Option<&Compound>, board: &mut Scoreboard) -> ScoreboardFile {
        let fresh = ScoreboardFile {
            saved: Compound::new(),
            missing: true,
        };
        let Some(stored) = stored else {
            return fresh;
        };
        let decoding = Decoding::new();
        let decoded = decode_packed(&decoding, stored);
        if let Some(thrown) = decoding.thrown() {
            report_unreadable(SERVER_THREAD, MINECRAFT, SCOREBOARD_FILE, &thrown);
            return fresh;
        }
        let parsed = Parsed::of(decoded, Packed::default);
        if let Some(problem) = parsed.problem {
            report_invalid(SERVER_THREAD, MINECRAFT, SCOREBOARD_FILE, &problem);
        }
        unpack(&parsed.value, board);
        ScoreboardFile {
            saved: pack_read(&parsed.value),
            missing: false,
        }
    }

    pub fn save_if_dirty(&mut self, folder: &Path, board: &mut Scoreboard) -> io::Result<()> {
        let missing = std::mem::take(&mut self.missing);
        if !board.take_dirty() && !missing {
            return Ok(());
        }
        let packed = board.pack();
        if packed == self.saved && !missing {
            return Ok(());
        }
        self.saved = packed.clone();
        write_saved_data(folder, SCOREBOARD_FILE, packed)
    }
}

impl Scoreboard {
    fn pack(&self) -> Compound {
        let mut data = Compound::new();
        let objectives: Vec<Tag> = self
            .objectives
            .stream()
            .map(|(_, objective)| pack_objective(objective))
            .collect();
        let mut scores = Vec::new();
        for (owner, player) in self.players.stream() {
            for (objective, score) in player.iter() {
                scores.push(pack_score(owner, objective, score));
            }
        }
        let mut slots = Compound::new();
        for slot in 0..SLOT_COUNT {
            if let Some(objective) = self.display_objective(slot) {
                slots.insert(slot_name(slot), Tag::String(objective.to_owned()));
            }
        }
        if !objectives.is_empty() {
            data.insert(OBJECTIVES.to_owned(), Tag::List(objectives));
        }
        if !scores.is_empty() {
            data.insert(PLAYER_SCORES.to_owned(), Tag::List(scores));
        }
        if !slots.is_empty() {
            data.insert(
                DISPLAY_SLOTS.to_owned(),
                Tag::Compound(slots.into_java_order()),
            );
        }
        let teams: Vec<Tag> = self
            .teams
            .stream()
            .map(|(_, team)| pack_team(team))
            .collect();
        if !teams.is_empty() {
            data.insert(TEAMS.to_owned(), Tag::List(teams));
        }
        data.into_java_order()
    }
}

fn pack_objective(objective: &Objective) -> Tag {
    let mut fields = vec![
        (NAME, Tag::String(objective.name.clone())),
        (DISPLAY_NAME, encode(&objective.display_name)),
    ];
    if objective.criteria != Criteria::dummy() {
        fields.push((CRITERIA, Tag::String(objective.criteria.name().to_owned())));
    }
    if objective.render_type != RenderType::Integer {
        fields.push((
            RENDER_TYPE,
            Tag::String(objective.render_type.id().to_owned()),
        ));
    }
    if objective.display_auto_update {
        fields.push((AUTO_UPDATE, Tag::Byte(1)));
    }
    if let Some(format) = &objective.number_format {
        fields.push((FORMAT, format.to_nbt()));
    }
    compound(fields)
}

fn pack_score(owner: &str, objective: &str, score: &Score) -> Tag {
    let mut fields = vec![
        (NAME, Tag::String(owner.to_owned())),
        (OBJECTIVE, Tag::String(objective.to_owned())),
    ];
    if score.value != 0 {
        fields.push((SCORE, Tag::Int(score.value)));
    }
    if score.locked {
        fields.push((LOCKED, Tag::Byte(1)));
    }
    if let Some(display) = &score.display {
        fields.push((DISPLAY, encode(display)));
    }
    if let Some(format) = &score.number_format {
        fields.push((FORMAT, format.to_nbt()));
    }
    compound(fields)
}

fn unpack(packed: &Packed, board: &mut Scoreboard) {
    let mut ignored: Packets = Vec::new();
    for objective in &packed.objectives {
        board.add_objective(objective.clone());
    }
    for PackedScore {
        owner,
        objective,
        score,
    } in &packed.scores
    {
        if board.objective(objective).is_none() {
            log::error(&format!(
                "Unknown objective {objective} for name {owner}, ignoring"
            ));
            continue;
        }
        let serial = board.objective_serial(objective).unwrap_or(u64::MAX);
        board
            .mirror
            .set(Key::of(owner).pair(), objective, score.value);
        board
            .players
            .get_or_insert_with(owner.clone(), Default::default)
            .set(objective, serial, score.clone());
    }
    for (slot, objective) in &packed.slots {
        let objective = board
            .objective(objective)
            .map(|objective| objective.name.clone());
        board.set_display_objective(*slot, objective, &mut ignored);
    }
    for PackedTeam {
        settings,
        display_name,
        members,
    } in &packed.teams
    {
        let name = &settings.name;
        let existing = board.team(name).map(|team| team.display_name.clone());
        if existing.is_some() {
            log::warn(&format!("Requested creation of existing team '{name}'"));
        } else {
            board.add_team(Team::new(name), &mut ignored);
        }
        let mut settings = settings.clone();
        if let Some(display_name) = display_name.clone().or(existing) {
            settings.display_name = display_name;
        }
        board.modify_team(name, |team| team.copy_settings(&settings), &mut ignored);
        for member in members {
            board.add_to_team(member, name, &mut ignored);
        }
    }
}

fn pack_read(packed: &Packed) -> Compound {
    let mut out = Compound::new();
    let objectives: Vec<Tag> = packed.objectives.iter().map(pack_objective).collect();
    let scores: Vec<Tag> = packed
        .scores
        .iter()
        .map(|packed| pack_score(&packed.owner, &packed.objective, &packed.score))
        .collect();
    let teams: Vec<Tag> = packed
        .teams
        .iter()
        .map(|team| pack_team_with(&team.settings, &team.members))
        .collect();
    for (key, values) in [
        (OBJECTIVES, objectives),
        (PLAYER_SCORES, scores),
        (TEAMS, teams),
    ] {
        if !values.is_empty() {
            out.insert(key.to_owned(), Tag::List(values));
        }
    }
    let mut slots = Compound::new();
    for (slot, objective) in &packed.slots {
        slots.insert(slot_name(*slot), Tag::String(objective.clone()));
    }
    if !slots.is_empty() {
        out.insert(DISPLAY_SLOTS.to_owned(), Tag::Compound(slots));
    }
    out.into_java_order()
}

fn pack_team(team: &Team) -> Tag {
    let members: Vec<String> = team
        .members()
        .into_iter()
        .map(|member| member.to_owned())
        .collect();
    pack_team_with(team, &members)
}

fn pack_team_with(team: &Team, members: &[String]) -> Tag {
    let mut fields = vec![
        (NAME, Tag::String(team.name.clone())),
        (DISPLAY_NAME, encode(&team.display_name)),
    ];
    if let Some(color) = team.color {
        fields.push((TEAM_COLOR, Tag::String(NAMED_COLORS[color].to_owned())));
    }
    if !team.friendly_fire {
        fields.push((FRIENDLY_FIRE, Tag::Byte(0)));
    }
    if !team.see_invisibles {
        fields.push((SEE_INVISIBLES, Tag::Byte(0)));
    }
    if team.prefix != Component::empty() {
        fields.push((PREFIX, encode(&team.prefix)));
    }
    if team.suffix != Component::empty() {
        fields.push((SUFFIX, encode(&team.suffix)));
    }
    if team.name_tag_visibility != Visibility::Always {
        fields.push((
            NAME_TAGS,
            Tag::String(team.name_tag_visibility.name().to_owned()),
        ));
    }
    if team.death_message_visibility != Visibility::Always {
        fields.push((
            DEATH_MESSAGES,
            Tag::String(team.death_message_visibility.name().to_owned()),
        ));
    }
    if team.collision_rule != CollisionRule::Always {
        fields.push((
            COLLISION,
            Tag::String(team.collision_rule.name().to_owned()),
        ));
    }
    if !members.is_empty() {
        fields.push((
            PLAYERS,
            Tag::List(
                members
                    .iter()
                    .map(|member| Tag::String(member.clone()))
                    .collect(),
            ),
        ));
    }
    compound(fields)
}

fn decode_packed<'a>(decoding: &Decoding, data: &'a Compound) -> DataResult<'a, Packed> {
    let mut fields = Fields::new();
    let objectives = fields.take(optional_field(data, OBJECTIVES, |tag| {
        list(tag, |objective| decode_objective(decoding, objective))
    }));
    let scores = fields.take(optional_field(data, PLAYER_SCORES, |tag| {
        list(tag, |score| decode_score(decoding, score))
    }));
    let slots = fields.take(optional_field(data, DISPLAY_SLOTS, |tag| {
        map(tag).flat_map(|slots| map_result(decode_entries(slots, slot)))
    }));
    let teams = fields.take(optional_field(data, TEAMS, |tag| {
        list(tag, |team| decode_team(decoding, team))
    }));
    fields.finish(|| {
        Some(Packed {
            objectives: objectives?.unwrap_or_default(),
            scores: scores?.unwrap_or_default(),
            slots: slots?.unwrap_or_default(),
            teams: teams?.unwrap_or_default(),
        })
    })
}

fn slot(key: &str, objective: &Tag) -> (Option<(usize, String)>, Option<String>) {
    let names: Vec<String> = (0..SLOT_COUNT).map(slot_name).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let slot = enum_name(&Tag::String(key.to_owned()), &names).into_result();
    map_entry(slot, string(objective))
}

fn decode_objective<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, Objective> {
    map(tag).flat_map(|objective| {
        let mut fields = Fields::new();
        let name = fields.take(field(objective, NAME, string));
        let criteria = fields.take(optional_field(objective, CRITERIA, |tag| {
            decode_criteria(decoding, tag)
        }));
        let display_name = fields.take(field(objective, DISPLAY_NAME, |tag| decode(decoding, tag)));
        let render_type = fields.take(optional_field(objective, RENDER_TYPE, |tag| {
            enum_name(tag, &RENDER_TYPES.map(|(name, _)| name))
        }));
        let display_auto_update = fields.take(optional_field(objective, AUTO_UPDATE, boolean));
        let number_format = fields.take(optional_field(objective, FORMAT, |tag| {
            NumberFormat::decode(decoding, tag)
        }));
        fields.finish(|| {
            Some(Objective {
                name: name?,
                serial: 0,
                criteria: criteria?.unwrap_or_else(Criteria::dummy),
                display_name: display_name?,
                render_type: render_type?
                    .map_or(RenderType::Integer, |index| RENDER_TYPES[index].1),
                display_auto_update: display_auto_update?.unwrap_or(false),
                number_format: number_format?,
            })
        })
    })
}

fn decode_criteria<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, Criteria> {
    string(tag).flat_map(|name| match Criteria::by_name(&name) {
        Ok(Some(criteria)) => DataResult::Success(criteria),
        Ok(None) => DataResult::error(move || format!("No scoreboard criteria with name: {name}")),
        Err(thrown) => decoding.throw(thrown),
    })
}

fn decode_score<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, PackedScore> {
    map(tag).flat_map(|score| {
        let mut fields = Fields::new();
        let owner = fields.take(field(score, NAME, string));
        let objective = fields.take(field(score, OBJECTIVE, string));
        let value = fields.take(optional_field(score, SCORE, int));
        let locked = fields.take(optional_field(score, LOCKED, boolean));
        let display = fields.take(optional_field(score, DISPLAY, |tag| decode(decoding, tag)));
        let number_format = fields.take(optional_field(score, FORMAT, |tag| {
            NumberFormat::decode(decoding, tag)
        }));
        fields.finish(|| {
            Some(PackedScore {
                owner: owner?,
                objective: objective?,
                score: Score {
                    value: value?.unwrap_or(0),
                    locked: locked?.unwrap_or(false),
                    display: display?.map(Box::new),
                    number_format: number_format?.map(Box::new),
                },
            })
        })
    })
}

fn decode_team<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, PackedTeam> {
    map(tag).flat_map(|team| {
        let mut fields = Fields::new();
        let name = fields.take(field(team, NAME, string));
        let display_name = fields.take(optional_field(team, DISPLAY_NAME, |tag| {
            decode(decoding, tag)
        }));
        let color = fields.take(optional_field(team, TEAM_COLOR, |tag| {
            enum_name(tag, &NAMED_COLORS)
        }));
        let friendly_fire = fields.take(optional_field(team, FRIENDLY_FIRE, boolean));
        let see_invisibles = fields.take(optional_field(team, SEE_INVISIBLES, boolean));
        let prefix = fields.take(optional_field(team, PREFIX, |tag| decode(decoding, tag)));
        let suffix = fields.take(optional_field(team, SUFFIX, |tag| decode(decoding, tag)));
        let name_tags = fields.take(optional_field(team, NAME_TAGS, visibility));
        let death_messages = fields.take(optional_field(team, DEATH_MESSAGES, visibility));
        let collision = fields.take(optional_field(team, COLLISION, |tag| {
            enum_name(tag, &COLLISION_RULES.map(|(name, _)| name))
        }));
        let members = fields.take(optional_field(team, PLAYERS, |tag| list(tag, string)));
        fields.finish(|| {
            let mut settings = Team::new(&name?);
            settings.color = color?;
            settings.friendly_fire = friendly_fire?.unwrap_or(true);
            settings.see_invisibles = see_invisibles?.unwrap_or(true);
            settings.prefix = prefix?.unwrap_or_else(Component::empty);
            settings.suffix = suffix?.unwrap_or_else(Component::empty);
            settings.name_tag_visibility =
                name_tags?.map_or(Visibility::Always, |index| VISIBILITIES[index].1);
            settings.death_message_visibility =
                death_messages?.map_or(Visibility::Always, |index| VISIBILITIES[index].1);
            settings.collision_rule =
                collision?.map_or(CollisionRule::Always, |index| COLLISION_RULES[index].1);
            Some(PackedTeam {
                settings,
                display_name: display_name?,
                members: members?.unwrap_or_default(),
            })
        })
    })
}

fn visibility(tag: &Tag) -> DataResult<'_, usize> {
    enum_name(tag, &VISIBILITIES.map(|(name, _)| name))
}
