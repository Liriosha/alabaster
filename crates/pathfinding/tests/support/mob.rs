use calcite_pathfinding::{
    Aabb, EvaluatorKind, MobBody, NodeEvaluator, PathFinder, PathType, PathfinderMob,
    PathfindingMalus,
};
use calcite_random::{LegacyRandom, RandomSource};

pub struct TestMob {
    pub position: [f64; 3],
    pub width: f32,
    pub height: f32,
    pub step: f32,
    pub fall: i32,
    pub ground: bool,
    pub water: bool,
    pub floatable: bool,
    pub lava_walker: bool,
    pub home: Option<[i32; 3]>,
    pub malus: PathfindingMalus,
    pub random: LegacyRandom,
}

impl PathfinderMob for TestMob {
    fn path_body(&self) -> MobBody {
        MobBody {
            position: self.position,
            bounding_box: Aabb::of_body(self.position, self.width, self.height),
            width: self.width,
            height: self.height,
            on_ground: self.ground,
            in_water: self.water,
            in_floatable_fluid: self.floatable,
            stands_on_lava: self.lava_walker,
            walks_on_powder_snow: false,
            fall_distance: 0.0,
            max_up_step: self.step,
            max_fall_distance: self.fall,
        }
    }

    fn pathfinding_malus(&self, path_type: PathType) -> f32 {
        self.malus.get(path_type)
    }

    fn set_pathfinding_malus(&mut self, path_type: PathType, malus: f32) {
        self.malus.set(path_type, malus);
    }

    fn next_int(&mut self, bound: i32) -> i32 {
        self.random.next_int_bounded(bound)
    }

    fn creaking_home(&self) -> Option<[i32; 3]> {
        self.home
    }
}

pub struct Profile {
    pub mob: TestMob,
    pub finder: PathFinder,
}

fn evaluator(kind: &str) -> EvaluatorKind {
    match kind {
        "walk" => EvaluatorKind::Walk,
        "swim" => EvaluatorKind::Swim {
            allow_breaching: false,
        },
        "swim_breach" => EvaluatorKind::Swim {
            allow_breaching: true,
        },
        "fly" => EvaluatorKind::Fly,
        "amphibious" => EvaluatorKind::Amphibious {
            prefers_shallow_swimming: false,
        },
        "amphibious_shallow" => EvaluatorKind::Amphibious {
            prefers_shallow_swimming: true,
        },
        "frog" => EvaluatorKind::Frog,
        "creaking" => EvaluatorKind::CreakingHome,
        "warden" => EvaluatorKind::Walk,
        _ => panic!("unknown evaluator {kind}"),
    }
}

pub fn profile(words: &[&str]) -> Profile {
    let mut seed = 0;
    for word in &words[5..] {
        if let Some(value) = word.strip_prefix("seed=") {
            seed = value.parse().expect("a seed is a number");
        }
    }
    let mut mob = TestMob {
        position: [0.0; 3],
        width: words[3].parse().expect("a width is a number"),
        height: words[4].parse().expect("a height is a number"),
        step: 0.6,
        fall: 3,
        ground: false,
        water: false,
        floatable: false,
        lava_walker: false,
        home: None,
        malus: PathfindingMalus::default(),
        random: LegacyRandom::new(seed),
    };
    let mut evaluator = NodeEvaluator::new(evaluator(words[2]));
    for word in &words[5..] {
        if let Some(value) = word.strip_prefix("step=") {
            mob.step = value.parse().expect("a step is a number");
        } else if let Some(value) = word.strip_prefix("fall=") {
            mob.fall = value.parse().expect("a fall distance is a number");
        } else if let Some(value) = word.strip_prefix("malus.") {
            let (name, malus) = value.split_once('=').expect("a malus is type=value");
            let path_type =
                PathType::from_name(name).unwrap_or_else(|| panic!("unknown path type {name}"));
            mob.malus
                .set(path_type, malus.parse().expect("a malus is a number"));
        } else if let Some(value) = word.strip_prefix("home=") {
            let mut parts = value
                .split(',')
                .map(|part| part.parse().expect("a home is x,y,z"));
            mob.home = Some([0; 3].map(|_| parts.next().expect("a home has three coordinates")));
        } else if word.starts_with("seed=") {
            continue;
        } else {
            match *word {
                "open_doors" => evaluator.set_can_open_doors(true),
                "no_pass_doors" => evaluator.set_can_pass_doors(false),
                "float" => evaluator.set_can_float(true),
                "fences" => evaluator.set_can_walk_over_fences(true),
                "ground" => mob.ground = true,
                "water" => mob.water = true,
                "floatable" => mob.floatable = true,
                "lava_walker" => mob.lava_walker = true,
                _ => panic!("unknown mob option {word}"),
            }
        }
    }
    let mut finder = PathFinder::new(evaluator, 256);
    finder.set_xz_distance(words[2] == "warden");
    Profile { mob, finder }
}
