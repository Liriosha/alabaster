use calcite_ai::{CaravanView, Caravaner, Glimpse, body_box, boxes_intersect};

use super::world::World;

pub const LLAMA_SIZE: [f32; 2] = [0.9, 1.87];
const LLAMA_EYE: f64 = 1.7765f32 as f64;

pub struct Llama {
    pub id: i32,
    pub position: [f64; 3],
    pub leashed: bool,
    pub alive: bool,
    pub head: Option<i32>,
    pub tail: Option<i32>,
}

impl Llama {
    pub fn new(id: i32, position: [f64; 3]) -> Llama {
        Llama {
            id,
            position,
            leashed: false,
            alive: true,
            head: None,
            tail: None,
        }
    }

    fn glimpse(&self) -> Glimpse {
        Glimpse {
            id: self.id,
            position: self.position,
            eye_y: self.position[1] + LLAMA_EYE,
            rotation: [0.0; 2],
            alive: self.alive,
            size: LLAMA_SIZE,
        }
    }

    fn caravaner(&self) -> Caravaner {
        Caravaner {
            glimpse: self.glimpse(),
            head: self.head,
            has_tail: self.tail.is_some(),
            leashed: self.leashed,
        }
    }
}

#[derive(Default)]
pub struct Herd {
    pub llamas: Vec<Llama>,
    pub head: Option<i32>,
    pub tail: Option<i32>,
    pub fenced: bool,
}

impl Herd {
    pub fn llama(&self, id: i32) -> Option<&Llama> {
        self.llamas.iter().find(|llama| llama.id == id)
    }

    pub fn glimpse(&self, id: i32) -> Option<Glimpse> {
        self.llama(id).map(Llama::glimpse)
    }

    pub fn set_tail(&mut self, own: i32, head: i32, tail: Option<i32>) {
        if head == own {
            self.tail = tail;
        } else if let Some(llama) = self.llamas.iter_mut().find(|llama| llama.id == head) {
            llama.tail = tail;
        }
    }

    pub fn leave(&mut self, own: i32, index: usize) {
        if let Some(head) = self.llamas[index].head.take() {
            self.set_tail(own, head, None);
        }
    }

    pub fn join(&mut self, own: i32, index: usize, head: i32) {
        self.llamas[index].head = Some(head);
        let id = self.llamas[index].id;
        self.set_tail(own, head, Some(id));
    }
}

impl CaravanView for World {
    fn llamas_nearby(&self, inflate: [f64; 3]) -> Vec<Caravaner> {
        let [low, high] = body_box(self.body.position, LLAMA_SIZE);
        let area = [
            [0, 1, 2].map(|axis| low[axis] - inflate[axis]),
            [0, 1, 2].map(|axis| high[axis] + inflate[axis]),
        ];
        self.hunt
            .herd
            .llamas
            .iter()
            .filter(|llama| boxes_intersect(area, body_box(llama.position, LLAMA_SIZE)))
            .map(Llama::caravaner)
            .collect()
    }

    fn caravaner(&self, id: i32) -> Option<Caravaner> {
        if id == self.id {
            let glimpse = Glimpse {
                id,
                position: self.body.position,
                eye_y: self.body.position[1] + LLAMA_EYE,
                rotation: [0.0; 2],
                alive: true,
                size: LLAMA_SIZE,
            };
            let herd = &self.hunt.herd;
            return Some(Caravaner {
                glimpse,
                head: herd.head,
                has_tail: herd.tail.is_some(),
                leashed: self.hunt.den.leashed,
            });
        }
        self.hunt.herd.llama(id).map(Llama::caravaner)
    }

    fn caravan_head(&self) -> Option<i32> {
        self.hunt.herd.head
    }

    fn join_caravan(&mut self, head: i32) {
        self.hunt.herd.head = Some(head);
        let own = self.id;
        self.hunt.herd.set_tail(own, head, Some(own));
    }

    fn leave_caravan(&mut self) {
        let own = self.id;
        if let Some(head) = self.hunt.herd.head.take() {
            self.hunt.herd.set_tail(own, head, None);
        }
    }

    fn leashed_to_fence(&self) -> bool {
        self.hunt.den.leashed && self.hunt.herd.fenced
    }
}
