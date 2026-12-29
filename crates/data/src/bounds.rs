pub struct IntBounds {
    pub min: Option<i32>,
    pub max: Option<i32>,
}

impl IntBounds {
    pub const ANY: IntBounds = IntBounds {
        min: None,
        max: None,
    };

    pub fn matches(&self, value: i32) -> bool {
        self.min.is_none_or(|min| min <= value) && self.max.is_none_or(|max| value <= max)
    }
}

pub struct DoubleBounds {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl DoubleBounds {
    pub const ANY: DoubleBounds = DoubleBounds {
        min: None,
        max: None,
    };

    pub fn matches(&self, value: f64) -> bool {
        self.min.is_none_or(|min| min <= value) && self.max.is_none_or(|max| max >= value)
    }

    pub fn matches_sqr(&self, value_sqr: f64) -> bool {
        self.min.is_none_or(|min| min * min <= value_sqr)
            && self.max.is_none_or(|max| max * max >= value_sqr)
    }
}
