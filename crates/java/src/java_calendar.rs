const MILLIS_PER_DAY: i64 = 86_400_000;
const SECONDS_PER_DAY: i64 = 86_400;
const EPOCH_FIXED_DATE: i64 = 719_163;
const GREGORIAN_CUTOVER_FIXED_DATE: i64 = 577_736;
const GREGORIAN_CUTOVER_YEAR: i32 = 1582;
const JULIAN_EPOCH: i64 = -1;
const FEBRUARY: i64 = 2;
const DAYS_IN_400_YEARS: i64 = 146_097;
const DAYS_IN_100_YEARS: i64 = 36_524;
const DAYS_IN_4_YEARS: i64 = 1_461;
const DAYS_IN_YEAR: i64 = 365;

pub(crate) struct Fields {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
}

pub(crate) struct Civil {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

impl Civil {
    pub fn year_of_era(&self) -> i64 {
        if self.year <= 0 {
            1 - self.year
        } else {
            self.year
        }
    }
}

pub(crate) fn wall_millis(fields: &Fields) -> i64 {
    let mut time_of_day = i64::from(fields.hour);
    time_of_day = time_of_day * 60 + i64::from(fields.minute);
    time_of_day = time_of_day * 60 + i64::from(fields.second);
    time_of_day *= 1000;
    let mut fixed_date = time_of_day / MILLIS_PER_DAY;
    time_of_day %= MILLIS_PER_DAY;
    while time_of_day < 0 {
        time_of_day += MILLIS_PER_DAY;
        fixed_date -= 1;
    }
    let fixed_date = calendar_fixed_date(fields, fixed_date);
    (fixed_date - EPOCH_FIXED_DATE)
        .wrapping_mul(MILLIS_PER_DAY)
        .wrapping_add(time_of_day)
}

pub(crate) fn civil(millis: i64, offset: i64) -> Civil {
    let (fixed, of_day) = local_day(millis, offset);
    let (year, month, day) = if fixed >= GREGORIAN_CUTOVER_FIXED_DATE {
        gregorian_date(fixed)
    } else {
        julian_date(fixed)
    };
    time_of(year, month, day, of_day)
}

pub(crate) fn proleptic_civil(seconds: i64) -> Civil {
    let fixed = seconds.div_euclid(SECONDS_PER_DAY) + EPOCH_FIXED_DATE;
    let (year, month, day) = gregorian_date(fixed);
    time_of(year, month, day, seconds.rem_euclid(SECONDS_PER_DAY) * 1000)
}

fn local_day(millis: i64, offset: i64) -> (i64, i64) {
    let of_day = millis.rem_euclid(MILLIS_PER_DAY) + offset.rem_euclid(MILLIS_PER_DAY);
    let days = millis.div_euclid(MILLIS_PER_DAY)
        + offset.div_euclid(MILLIS_PER_DAY)
        + of_day.div_euclid(MILLIS_PER_DAY);
    (days + EPOCH_FIXED_DATE, of_day.rem_euclid(MILLIS_PER_DAY))
}

fn time_of(year: i64, month: i64, day: i64, of_day: i64) -> Civil {
    Civil {
        year,
        month,
        day,
        hour: of_day / 3_600_000,
        minute: of_day / 60_000 % 60,
        second: of_day / 1000 % 60,
    }
}

fn gregorian_date(fixed: i64) -> (i64, i64, i64) {
    let before = fixed - 1;
    let (centuries4, rest) = (
        before.div_euclid(DAYS_IN_400_YEARS),
        before.rem_euclid(DAYS_IN_400_YEARS),
    );
    let (centuries, rest) = (rest / DAYS_IN_100_YEARS, rest % DAYS_IN_100_YEARS);
    let (olympiads, rest) = (rest / DAYS_IN_4_YEARS, rest % DAYS_IN_4_YEARS);
    let years = rest / DAYS_IN_YEAR;
    let mut year = 400 * centuries4 + 100 * centuries + 4 * olympiads + years;
    if centuries != 4 && years != 4 {
        year += 1;
    }
    month_and_day(year, fixed, gregorian_first_of_month, gregorian_leap)
}

fn julian_date(fixed: i64) -> (i64, i64, i64) {
    let year = (4 * (fixed - JULIAN_EPOCH) + 1464).div_euclid(1461);
    month_and_day(year, fixed, julian_first_of_month, julian_leap)
}

fn month_and_day(
    year: i64,
    fixed: i64,
    first_of_month: fn(i64, i64) -> i64,
    leap: fn(i64) -> bool,
) -> (i64, i64, i64) {
    let prior = fixed - first_of_month(year, 1);
    let correction = if fixed < first_of_month(year, 3) {
        0
    } else if leap(year) {
        1
    } else {
        2
    };
    let month = (12 * (prior + correction) + 373).div_euclid(367);
    (year, month, fixed - first_of_month(year, month) + 1)
}

fn calendar_fixed_date(fields: &Fields, days: i64) -> i64 {
    let gregorian = || days + month_fixed_date(fields, gregorian_first_of_month);
    let julian = || days + month_fixed_date(fields, julian_first_of_month);
    if fields.year > GREGORIAN_CUTOVER_YEAR {
        let date = gregorian();
        if date >= GREGORIAN_CUTOVER_FIXED_DATE {
            return date;
        }
        return cutover_choice(date, julian());
    }
    if fields.year < GREGORIAN_CUTOVER_YEAR {
        let date = julian();
        if date < GREGORIAN_CUTOVER_FIXED_DATE {
            return date;
        }
        return cutover_choice(date, date);
    }
    cutover_choice(gregorian(), julian())
}

fn cutover_choice(gregorian: i64, julian: i64) -> i64 {
    if gregorian >= GREGORIAN_CUTOVER_FIXED_DATE {
        gregorian
    } else {
        julian
    }
}

fn month_fixed_date(fields: &Fields, first_of_month: fn(i64, i64) -> i64) -> i64 {
    let mut year = fields.year;
    let mut month = fields.month;
    if month > 11 {
        year = year.wrapping_add(month / 12);
        month %= 12;
    } else if month < 0 {
        year = year.wrapping_add(month.div_euclid(12));
        month = month.rem_euclid(12);
    }
    first_of_month(i64::from(year), i64::from(month) + 1) + i64::from(fields.day) - 1
}

fn gregorian_leap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

fn julian_leap(year: i64) -> bool {
    year.rem_euclid(4) == 0
}

fn gregorian_first_of_month(year: i64, month: i64) -> i64 {
    let previous = year - 1;
    let mut days = 1 + 365 * previous + previous.div_euclid(4) - previous.div_euclid(100)
        + previous.div_euclid(400)
        + (367 * month - 362).div_euclid(12);
    if month > FEBRUARY {
        days -= if gregorian_leap(year) { 1 } else { 2 };
    }
    days
}

fn julian_first_of_month(year: i64, month: i64) -> i64 {
    let mut days = JULIAN_EPOCH - 1
        + 365 * (year - 1)
        + 1
        + (year - 1).div_euclid(4)
        + (367 * month - 362).div_euclid(12);
    if month > FEBRUARY {
        days -= if julian_leap(year) { 1 } else { 2 };
    }
    days
}
