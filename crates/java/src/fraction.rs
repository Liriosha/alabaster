use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
    numerator: i32,
    denominator: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overflow;

fn gcd(u: i32, v: i32) -> Result<i32, Overflow> {
    if u == 0 || v == 0 {
        if u == i32::MIN || v == i32::MIN {
            return Err(Overflow);
        }
        return Ok(u.abs() + v.abs());
    }
    let (mut a, mut b) = (i64::from(u).abs(), i64::from(v).abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    i32::try_from(a).map_err(|_| Overflow)
}

fn checked(value: i64) -> Result<i32, Overflow> {
    i32::try_from(value).map_err(|_| Overflow)
}

fn positive(value: i64) -> Result<i32, Overflow> {
    if value > i64::from(i32::MAX) {
        return Err(Overflow);
    }
    Ok(value as i32)
}

impl Fraction {
    pub const ZERO: Fraction = Fraction {
        numerator: 0,
        denominator: 1,
    };
    pub const ONE: Fraction = Fraction {
        numerator: 1,
        denominator: 1,
    };

    pub const fn new(numerator: i32, denominator: i32) -> Fraction {
        assert!(denominator > 0, "a fraction's denominator is positive");
        Fraction {
            numerator,
            denominator,
        }
    }

    fn reduced(mut numerator: i32, mut denominator: i32) -> Result<Fraction, Overflow> {
        if numerator == 0 {
            return Ok(Fraction::ZERO);
        }
        if denominator == i32::MIN && numerator & 1 == 0 {
            numerator /= 2;
            denominator /= 2;
        }
        if denominator < 0 {
            if numerator == i32::MIN || denominator == i32::MIN {
                return Err(Overflow);
            }
            numerator = -numerator;
            denominator = -denominator;
        }
        let gcd = gcd(numerator, denominator)?;
        Ok(Fraction {
            numerator: numerator / gcd,
            denominator: denominator / gcd,
        })
    }

    fn negate(self) -> Result<Fraction, Overflow> {
        if self.numerator == i32::MIN {
            return Err(Overflow);
        }
        Ok(Fraction {
            numerator: -self.numerator,
            denominator: self.denominator,
        })
    }

    fn add_sub(self, other: Fraction, add: bool) -> Result<Fraction, Overflow> {
        if self.numerator == 0 {
            return if add { Ok(other) } else { other.negate() };
        }
        if other.numerator == 0 {
            return Ok(self);
        }
        let d1 = gcd(self.denominator, other.denominator)?;
        if d1 == 1 {
            let uvp = checked(i64::from(self.numerator) * i64::from(other.denominator))?;
            let upv = checked(i64::from(other.numerator) * i64::from(self.denominator))?;
            let numerator = if add {
                checked(i64::from(uvp) + i64::from(upv))?
            } else {
                checked(i64::from(uvp) - i64::from(upv))?
            };
            let denominator = positive(i64::from(self.denominator) * i64::from(other.denominator))?;
            return Ok(Fraction {
                numerator,
                denominator,
            });
        }
        let uvp = i128::from(self.numerator) * i128::from(other.denominator / d1);
        let upv = i128::from(other.numerator) * i128::from(self.denominator / d1);
        let t = if add { uvp + upv } else { uvp - upv };
        let t_mod_d1 = t.rem_euclid(i128::from(d1)) as i32;
        let d2 = if t_mod_d1 == 0 {
            d1
        } else {
            gcd(t_mod_d1, d1)?
        };
        let numerator = i32::try_from(t / i128::from(d2)).map_err(|_| Overflow)?;
        let denominator =
            positive(i64::from(self.denominator / d1) * i64::from(other.denominator / d2))?;
        Ok(Fraction {
            numerator,
            denominator,
        })
    }

    pub fn plus(self, other: Fraction) -> Result<Fraction, Overflow> {
        self.add_sub(other, true)
    }

    pub fn minus(self, other: Fraction) -> Result<Fraction, Overflow> {
        self.add_sub(other, false)
    }

    pub fn multiply_by(self, other: Fraction) -> Result<Fraction, Overflow> {
        if self.numerator == 0 || other.numerator == 0 {
            return Ok(Fraction::ZERO);
        }
        let d1 = gcd(self.numerator, other.denominator)?;
        let d2 = gcd(other.numerator, self.denominator)?;
        let numerator = checked(i64::from(self.numerator / d1) * i64::from(other.numerator / d2))?;
        let denominator =
            positive(i64::from(self.denominator / d2) * i64::from(other.denominator / d1))?;
        Fraction::reduced(numerator, denominator)
    }

    pub fn divide_by(self, other: Fraction) -> Result<Fraction, Overflow> {
        if other.numerator == 0 || other.numerator == i32::MIN {
            return Err(Overflow);
        }
        let inverted = if other.numerator < 0 {
            Fraction {
                numerator: -other.denominator,
                denominator: -other.numerator,
            }
        } else {
            Fraction {
                numerator: other.denominator,
                denominator: other.numerator,
            }
        };
        self.multiply_by(inverted)
    }

    pub fn int_value(self) -> i32 {
        self.numerator / self.denominator
    }

    pub fn float_value(self) -> f32 {
        self.numerator as f32 / self.denominator as f32
    }

    pub fn compare(self, other: Fraction) -> Ordering {
        let first = i64::from(self.numerator) * i64::from(other.denominator);
        let second = i64::from(other.numerator) * i64::from(self.denominator);
        first.cmp(&second)
    }
}
