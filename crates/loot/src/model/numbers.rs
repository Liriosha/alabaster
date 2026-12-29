use super::tables::{EntityTarget, IntProvider, LootCondition, LootFloat};

pub enum IntExpr {
    Uniform(IntProvider, IntProvider),
    Binomial(IntProvider, LootFloat),
    Abs(IntProvider),
    Negate(IntProvider),
    FromFloat(LootFloat),
    Average(Box<[IntProvider]>),
    Max(Box<[IntProvider]>),
    Min(Box<[IntProvider]>),
    Product(Box<[IntProvider]>),
    Sum(Box<[IntProvider]>),
    Difference(IntProvider, IntProvider),
    FloorMod(IntProvider, IntProvider),
    FloorDiv(IntProvider, IntProvider),
    Mod(IntProvider, IntProvider),
    Quotient(IntProvider, IntProvider),
    Power(IntProvider, IntProvider),
    Conditional {
        condition: Box<LootCondition>,
        on_true: IntProvider,
        on_false: IntProvider,
    },
    Dispatch {
        cases: Box<[(LootCondition, IntProvider)]>,
        default: IntProvider,
    },
    Weighted(Box<[(IntProvider, i32)]>),
    Reference(Box<str>),
    Score {
        holder: ScoreHolder,
        objective: Box<str>,
        fallback: IntProvider,
    },
    Storage {
        access: StoredNumber,
        fallback: IntProvider,
    },
    EnvironmentAttribute(usize),
}

pub enum ScoreHolder {
    Fixed(Box<str>),
    Context(EntityTarget),
}

pub struct StoredNumber {
    pub storage: Box<str>,
    pub path: Box<str>,
}

pub enum FloatExpr {
    Uniform(LootFloat, LootFloat),
    Abs(LootFloat),
    Ceil(LootFloat),
    Cos(LootFloat),
    Floor(LootFloat),
    FromInt(IntProvider),
    Negate(LootFloat),
    Round(LootFloat),
    Sin(LootFloat),
    Sqrt(LootFloat),
    Truncate(LootFloat),
    Average(Box<[LootFloat]>),
    Length(Box<[LootFloat]>),
    Max(Box<[LootFloat]>),
    Min(Box<[LootFloat]>),
    Product(Box<[LootFloat]>),
    Sum(Box<[LootFloat]>),
    Difference(LootFloat, LootFloat),
    Mod(LootFloat, LootFloat),
    Quotient(LootFloat, LootFloat),
    Power(LootFloat, LootFloat),
    Conditional {
        condition: Box<LootCondition>,
        on_true: LootFloat,
        on_false: LootFloat,
    },
    Dispatch {
        cases: Box<[(LootCondition, LootFloat)]>,
        default: LootFloat,
    },
    Weighted(Box<[(LootFloat, i32)]>),
    Reference(Box<str>),
    Storage {
        access: StoredNumber,
        fallback: LootFloat,
    },
    EnvironmentAttribute(usize),
    EnchantmentLevel(calcite_registries::value::Value),
}
