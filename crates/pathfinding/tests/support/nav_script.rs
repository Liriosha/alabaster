use std::collections::HashMap;

use calcite_pathfinding::{PathNavigation, PathType, PathfinderMob};

use super::level::Level;
use super::mob::profile;
use super::navigation::{NavLevel, NavMob, Navigator, kind};
use super::script::{bits, number, position, print};

#[derive(Default)]
pub struct NavState {
    pub navigators: HashMap<String, Navigator>,
    pub game_time: i64,
}

fn navigator(words: &[&str]) -> Navigator {
    let navigation_kind = kind(words[2]);
    let mut mob_words: Vec<&str> = vec!["mob", words[1], "walk", words[3], words[4]];
    let mut nav_words = Vec::new();
    for word in &words[5..] {
        let shared = ["step=", "fall=", "malus.", "seed="]
            .iter()
            .any(|prefix| word.starts_with(prefix))
            || ["ground", "water", "floatable", "lava_walker"].contains(word);
        if shared {
            mob_words.push(word)
        } else {
            nav_words.push(*word)
        }
    }
    let mob = profile(&mob_words).mob;
    let mut nav_mob = NavMob {
        mob,
        liquid: false,
        passenger: false,
        follow_range: 16.0,
        speed: 0.25,
        wanted: [0.0; 3],
        wanted_speed: 0.0,
    };
    for word in &nav_words {
        if let Some(value) = word.strip_prefix("follow=") {
            nav_mob.follow_range = number(value);
        } else if let Some(value) = word.strip_prefix("speed=") {
            nav_mob.speed = number(value);
        }
    }
    let mut navigation = PathNavigation::new(navigation_kind, nav_mob.follow_range);
    for word in &nav_words {
        match *word {
            "liquid" => nav_mob.liquid = true,
            "passenger" => nav_mob.passenger = true,
            "open_doors" => navigation.set_can_open_doors(true),
            "float" => navigation.set_can_float(true),
            "fences" => navigation.set_can_walk_over_fences(true),
            "avoid_sun" => navigation.set_avoid_sun(true),
            "below_surface" => navigation.set_can_path_to_targets_below_surface(true),
            other => {
                if let Some(value) = other.strip_prefix("required=") {
                    navigation.set_required_path_length(number(value), &nav_mob);
                } else if !other.starts_with("follow=") && !other.starts_with("speed=") {
                    panic!("unknown navigation option {other}");
                }
            }
        }
    }
    Navigator {
        mob: nav_mob,
        navigation,
    }
}

fn print_path(out: &mut Vec<String>, label: &str, navigator: &Navigator) {
    print(out, label, navigator.navigation.path());
    if let Some(path) = navigator.navigation.path() {
        out.push(format!("{label} index={}", path.next_node_index()));
    }
}

fn print_tick(out: &mut Vec<String>, name: &str, step: u32, navigator: &Navigator) {
    let navigation = &navigator.navigation;
    let (index, nodes) = navigation.path().map_or((-1, -1), |path| {
        (path.next_node_index() as i64, path.node_count() as i64)
    });
    let [x, y, z] = navigator.mob.wanted.map(|value| value.to_bits() as i64);
    out.push(format!(
        "tick {name} {step} done={} index={index} nodes={nodes} wanted={x},{y},{z},{} stuck={} waypoint={}",
        navigation.is_done(),
        navigator.mob.wanted_speed.to_bits() as i64,
        navigation.is_stuck(),
        bits(navigation.max_distance_to_waypoint())
    ));
}

pub fn run_nav_command(
    words: &[&str],
    level: &mut Level,
    state: &mut NavState,
    out: &mut Vec<String>,
) -> bool {
    let nav_level = NavLevel {
        layout: &level.layout,
        game_time: state.game_time,
    };
    let cache = &mut level.cache;
    match words[0] {
        "navmob" => {
            state
                .navigators
                .insert(words[1].to_owned(), navigator(words));
        }
        "time" => state.game_time = number(words[1]),
        _ => {
            let Some(navigator) = state.navigators.get_mut(words[1]) else {
                return false;
            };
            match words[0] {
                "at" => {
                    navigator.mob.mob.position = [2, 3, 4].map(|index| number::<f64>(words[index]))
                }
                "flags" => {
                    for word in &words[2..] {
                        let (key, value) = word.split_once('=').expect("a flag is key=value");
                        let value = value == "1";
                        let mob = &mut navigator.mob;
                        match key {
                            "ground" => mob.mob.ground = value,
                            "water" => mob.mob.water = value,
                            "floatable" => mob.mob.floatable = value,
                            "liquid" => mob.liquid = value,
                            "passenger" => mob.passenger = value,
                            _ => panic!("unknown flag {key}"),
                        }
                    }
                }
                "moveto" => {
                    let point = [2, 3, 4].map(|index| number::<f64>(words[index]));
                    let moved = navigator.navigation.move_to_point(
                        &nav_level,
                        Some(cache),
                        &mut navigator.mob,
                        point,
                        number(words[5]),
                        number(words[6]),
                    );
                    out.push(format!("moveto {}={moved}", words[1]));
                    print_path(out, &format!("navpath {}", words[1]), navigator);
                }
                "movetoentity" => {
                    let target = [2, 3, 4].map(|index| number::<i32>(words[index]));
                    let moved = navigator.navigation.move_to_entity(
                        &nav_level,
                        Some(cache),
                        &mut navigator.mob,
                        target,
                        number(words[5]),
                    );
                    out.push(format!("movetoentity {}={moved}", words[1]));
                    print_path(out, &format!("navpath {}", words[1]), navigator);
                }
                "movetoany" => {
                    let targets: Vec<[i32; 3]> =
                        words[4..].iter().map(|word| position(word)).collect();
                    let path = navigator.navigation.create_path_to_any(
                        &nav_level,
                        Some(cache),
                        &mut navigator.mob,
                        &targets,
                        number(words[2]),
                    );
                    let moved = navigator.navigation.move_to(
                        &nav_level,
                        &mut navigator.mob,
                        path,
                        number(words[3]),
                    );
                    out.push(format!("movetoany {}={moved}", words[1]));
                    print_path(out, &format!("navpath {}", words[1]), navigator);
                }
                "tick" => {
                    for step in 0..number::<u32>(words[2]) {
                        navigator.navigation.tick(
                            &nav_level,
                            Some(&mut *cache),
                            &mut navigator.mob,
                        );
                        print_tick(out, words[1], step, navigator);
                    }
                }
                "recompute" => {
                    navigator.navigation.recompute_path(
                        &nav_level,
                        Some(cache),
                        &mut navigator.mob,
                    );
                    print_path(out, &format!("navpath {}", words[1]), navigator);
                }
                "stop" => navigator.navigation.stop(),
                "travel" => navigator.navigation.set_travelling(words[2] == "1"),
                "cancut" => {
                    let flags: Vec<&str> = PathType::ALL
                        .iter()
                        .map(|&path_type| {
                            if navigator.navigation.can_cut_corner(path_type) {
                                "1"
                            } else {
                                "0"
                            }
                        })
                        .collect();
                    out.push(format!("cancut {} {}", words[1], flags.join(" ")));
                }
                "stable" => {
                    let target = [2, 3, 4].map(|index| number::<i32>(words[index]));
                    out.push(format!(
                        "stable {} {}={}",
                        words[1],
                        words[2..5].join(","),
                        navigator.navigation.is_stable_destination(
                            &nav_level,
                            &navigator.mob.path_body().collision_context(),
                            target
                        )
                    ));
                }
                "shouldrecompute" => {
                    let target = [2, 3, 4].map(|index| number::<i32>(words[index]));
                    let answer = navigator
                        .navigation
                        .should_recompute_path(&navigator.mob, target);
                    out.push(format!(
                        "shouldrecompute {} {}={answer}",
                        words[1],
                        words[2..5].join(",")
                    ));
                }
                "navpath" => print_path(out, &format!("navpath {}", words[1]), navigator),
                _ => return false,
            }
        }
    }
    true
}
