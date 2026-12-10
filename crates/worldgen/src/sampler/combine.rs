use crate::context::SamplerContext;
use crate::mth::lerp;
use crate::sampler::point::select;
use crate::sampler::{Node, NodeId, Program};
use crate::volume::Volume;

type Wanted<'m> = Option<&'m [bool]>;

impl Program {
    pub(crate) fn combine_volume(
        &self,
        ctx: &mut SamplerContext,
        id: NodeId,
        out: &mut [f32],
        volume: &Volume,
        mask: Wanted,
    ) {
        match &self.nodes[id as usize] {
            Node::Zip(left, right, op) => {
                self.zip_volume(ctx, [*left, *right], out, (volume, mask), |value, right| {
                    op.apply(value, right)
                })
            }
            Node::Add(left, right) => {
                self.zip_volume(ctx, [*left, *right], out, (volume, mask), |value, right| {
                    value + right
                })
            }
            Node::Sub(left, right) => {
                self.zip_volume(ctx, [*left, *right], out, (volume, mask), |value, right| {
                    value + -right
                })
            }
            Node::Mul(left, right) => {
                self.zip_volume(ctx, [*left, *right], out, (volume, mask), |value, right| {
                    value * right
                })
            }
            Node::Div(left, right) => {
                self.zip_volume(ctx, [*left, *right], out, (volume, mask), |value, right| {
                    value / right
                })
            }
            Node::Min(left, right, _) => {
                self.zip_volume(ctx, [*left, *right], out, (volume, mask), |value, right| {
                    if right < value { right } else { value }
                })
            }
            Node::Max(left, right, _) => {
                self.zip_volume(ctx, [*left, *right], out, (volume, mask), |value, right| {
                    if right > value { right } else { value }
                })
            }
            Node::LerpConstFirst(alpha, first, second) => {
                self.sample_wanted(ctx, *alpha, out, volume, mask);
                let mut seconds = ctx.take(volume.len());
                self.sample_branch(
                    ctx,
                    *second,
                    &mut seconds,
                    (volume, mask),
                    (&*out, |alpha| alpha != 0.0),
                );
                for (value, second) in out.iter_mut().zip(&seconds) {
                    *value = choose_lerp(*value, *first, *second);
                }
                ctx.give(seconds);
            }
            Node::LerpConstSecond(alpha, first, second) => {
                self.sample_wanted(ctx, *alpha, out, volume, mask);
                let mut firsts = ctx.take(volume.len());
                self.sample_branch(
                    ctx,
                    *first,
                    &mut firsts,
                    (volume, mask),
                    (&*out, |alpha| alpha != 1.0),
                );
                for (value, first) in out.iter_mut().zip(&firsts) {
                    *value = choose_lerp(*value, *first, *second);
                }
                ctx.give(firsts);
            }
            Node::Lerp(alpha, first, second) => {
                self.sample_wanted(ctx, *alpha, out, volume, mask);
                let mut firsts = ctx.take(volume.len());
                self.sample_branch(
                    ctx,
                    *first,
                    &mut firsts,
                    (volume, mask),
                    (&*out, |alpha| alpha != 1.0),
                );
                let mut seconds = ctx.take(volume.len());
                self.sample_branch(
                    ctx,
                    *second,
                    &mut seconds,
                    (volume, mask),
                    (&*out, |alpha| alpha != 0.0),
                );
                for ((value, first), second) in out.iter_mut().zip(&firsts).zip(&seconds) {
                    *value = choose_lerp(*value, *first, *second);
                }
                ctx.give(seconds);
                ctx.give(firsts);
            }
            Node::RangeChoice {
                input,
                min,
                max,
                in_range,
                out_of_range,
            } => {
                let inside = |input: f32| input >= *min && input < *max;
                let mut inputs = ctx.take(volume.len());
                if self.maskable(*in_range) && (self.pure(*in_range) || self.pure(*input)) {
                    self.sample_wanted(ctx, *input, &mut inputs, volume, mask);
                    self.sample_branch(ctx, *in_range, out, (volume, mask), (&inputs, inside));
                } else {
                    self.sample_wanted(ctx, *in_range, out, volume, mask);
                    self.sample_wanted(ctx, *input, &mut inputs, volume, mask);
                }
                let mut outside = ctx.take(volume.len());
                let chosen = |input: f32| !inside(input);
                self.sample_branch(
                    ctx,
                    *out_of_range,
                    &mut outside,
                    (volume, mask),
                    (&inputs, chosen),
                );
                for ((value, input), outside) in out.iter_mut().zip(&inputs).zip(&outside) {
                    if !inside(*input) {
                        *value = *outside;
                    }
                }
                ctx.give(outside);
                ctx.give(inputs);
            }
            Node::IntervalSelectSingle {
                input,
                threshold,
                below,
                above,
            } => {
                self.sample_wanted(ctx, *input, out, volume, mask);
                let mut belows = ctx.take(volume.len());
                self.sample_branch(
                    ctx,
                    *below,
                    &mut belows,
                    (volume, mask),
                    (&*out, |value| value < *threshold),
                );
                let mut aboves = ctx.take(volume.len());
                let chosen = |value: f32| value >= *threshold || value.is_nan();
                self.sample_branch(ctx, *above, &mut aboves, (volume, mask), (&*out, chosen));
                for ((value, below), above) in out.iter_mut().zip(&belows).zip(&aboves) {
                    *value = if *value < *threshold { *below } else { *above };
                }
                ctx.give(aboves);
                ctx.give(belows);
            }
            Node::IntervalSelect {
                input,
                thresholds,
                functions,
            } => {
                self.sample_wanted(ctx, *input, out, volume, mask);
                let mut buffers = Vec::with_capacity(functions.len());
                for (index, function) in functions.iter().enumerate() {
                    let mut buffer = ctx.take(volume.len());
                    let chosen = |value: f32| select(thresholds, value) == index;
                    self.sample_branch(
                        ctx,
                        *function,
                        &mut buffer,
                        (volume, mask),
                        (&*out, chosen),
                    );
                    buffers.push(buffer);
                }
                for (index, value) in out.iter_mut().enumerate() {
                    *value = buffers[select(thresholds, *value)][index];
                }
                for buffer in buffers.into_iter().rev() {
                    ctx.give(buffer);
                }
            }
            node => unreachable!("{node:?} is not a combining sampler"),
        }
    }

    fn sample_branch(
        &self,
        ctx: &mut SamplerContext,
        branch: NodeId,
        out: &mut [f32],
        (volume, mask): (&Volume, Wanted),
        (selector, chosen): (&[f32], impl Fn(f32) -> bool),
    ) {
        if !self.maskable(branch) {
            return self.sample_volume(ctx, branch, out, volume);
        }
        let mut wanted = ctx.take_mask(volume.len());
        match mask {
            None => {
                for (wanted, value) in wanted.iter_mut().zip(selector) {
                    *wanted = chosen(*value);
                }
            }
            Some(mask) => {
                for ((wanted, value), parent) in wanted.iter_mut().zip(selector).zip(mask) {
                    *wanted = *parent && chosen(*value);
                }
            }
        }
        self.sample_wanted(ctx, branch, out, volume, Some(&wanted));
        ctx.give_mask(wanted);
    }

    fn zip_volume(
        &self,
        ctx: &mut SamplerContext,
        [first, second]: [NodeId; 2],
        out: &mut [f32],
        (volume, mask): (&Volume, Wanted),
        op: impl Fn(f32, f32) -> f32,
    ) {
        self.sample_wanted(ctx, first, out, volume, mask);
        let mut seconds = ctx.take(volume.len());
        self.sample_wanted(ctx, second, &mut seconds, volume, mask);
        for (value, second) in out.iter_mut().zip(&seconds) {
            *value = op(*value, *second);
        }
        ctx.give(seconds);
    }
}

fn choose_lerp(alpha: f32, first: f32, second: f32) -> f32 {
    if alpha == 0.0 {
        first
    } else if alpha == 1.0 {
        second
    } else {
        lerp(alpha, first, second)
    }
}
