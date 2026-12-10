#![cfg(all(target_arch = "x86_64", target_os = "linux"))]

use std::arch::x86_64::{_mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8};
use std::ffi::c_void;

mod copy;

const BLOCK: usize = 16;
const ALL_EQUAL: u32 = 0xffff;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bcmp(left: *const c_void, right: *const c_void, length: usize) -> i32 {
    i32::from(unsafe { first_difference(left.cast(), right.cast(), length) }.is_some())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(left: *const c_void, right: *const c_void, length: usize) -> i32 {
    let (left, right) = (left.cast::<u8>(), right.cast::<u8>());
    match unsafe { first_difference(left, right, length) } {
        Some(index) => unsafe { i32::from(*left.add(index)) - i32::from(*right.add(index)) },
        None => 0,
    }
}

#[inline(always)]
unsafe fn first_difference(left: *const u8, right: *const u8, length: usize) -> Option<usize> {
    unsafe {
        if length >= BLOCK {
            let mut at = 0;
            while at + BLOCK <= length {
                if let Some(index) = block_difference(left.add(at), right.add(at)) {
                    return Some(at + index);
                }
                at += BLOCK;
            }
            if at == length {
                return None;
            }
            let start = length - BLOCK;
            return block_difference(left.add(start), right.add(start)).map(|index| start + index);
        }
        if length >= 8 {
            let start = length - 8;
            return word_difference(read_u64(left), read_u64(right)).or_else(|| {
                word_difference(read_u64(left.add(start)), read_u64(right.add(start)))
                    .map(|index| start + index)
            });
        }
        if length >= 4 {
            let start = length - 4;
            return word_difference(u64::from(read_u32(left)), u64::from(read_u32(right))).or_else(
                || {
                    word_difference(
                        u64::from(read_u32(left.add(start))),
                        u64::from(read_u32(right.add(start))),
                    )
                    .map(|index| start + index)
                },
            );
        }
        for index in [0, 1, 2] {
            if index >= length {
                return None;
            }
            if *left.add(index) != *right.add(index) {
                return Some(index);
            }
        }
        None
    }
}

#[inline(always)]
unsafe fn block_difference(left: *const u8, right: *const u8) -> Option<usize> {
    let mask = unsafe {
        let equal = _mm_cmpeq_epi8(_mm_loadu_si128(left.cast()), _mm_loadu_si128(right.cast()));
        _mm_movemask_epi8(equal) as u32
    };
    (mask != ALL_EQUAL).then(|| (!mask).trailing_zeros() as usize)
}

#[inline(always)]
fn word_difference(left: u64, right: u64) -> Option<usize> {
    let different = left ^ right;
    (different != 0).then(|| (different.trailing_zeros() / 8) as usize)
}

#[inline(always)]
unsafe fn read_u64(at: *const u8) -> u64 {
    unsafe { at.cast::<u64>().read_unaligned() }
}

#[inline(always)]
unsafe fn read_u32(at: *const u8) -> u32 {
    unsafe { at.cast::<u32>().read_unaligned() }
}
