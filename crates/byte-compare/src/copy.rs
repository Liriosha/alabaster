use std::arch::x86_64::{__m128i, _mm_loadu_si128, _mm_storeu_si128};
use std::ffi::c_void;

const LANE: usize = 16;
const STRIDE: usize = 64;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(
    destination: *mut c_void,
    source: *const c_void,
    length: usize,
) -> *mut c_void {
    unsafe { copy_forward(destination.cast(), source.cast(), length) };
    destination
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memmove(
    destination: *mut c_void,
    source: *const c_void,
    length: usize,
) -> *mut c_void {
    let (to, from) = (destination.cast::<u8>(), source.cast::<u8>());
    if (to as usize).wrapping_sub(from as usize) >= length {
        unsafe { copy_forward(to, from, length) };
    } else {
        unsafe { copy_backward(to, from, length) };
    }
    destination
}

#[inline(always)]
unsafe fn copy_forward(to: *mut u8, from: *const u8, length: usize) {
    unsafe {
        if length <= STRIDE {
            return copy_short(to, from, length);
        }
        let tail = load_stride(from.add(length - STRIDE));
        let mut at = 0;
        while at + STRIDE < length {
            store_stride(to.add(at), load_stride(from.add(at)));
            at += STRIDE;
        }
        store_stride(to.add(length - STRIDE), tail);
    }
}

#[inline(always)]
unsafe fn copy_backward(to: *mut u8, from: *const u8, length: usize) {
    unsafe {
        if length <= STRIDE {
            return copy_short(to, from, length);
        }
        let head = load_stride(from);
        let mut end = length;
        while end > 2 * STRIDE {
            end -= STRIDE;
            store_stride(to.add(end), load_stride(from.add(end)));
        }
        store_stride(to.add(end - STRIDE), load_stride(from.add(end - STRIDE)));
        store_stride(to, head);
    }
}

#[inline(always)]
unsafe fn copy_short(to: *mut u8, from: *const u8, length: usize) {
    unsafe {
        if length >= 2 * LANE {
            let lanes = [
                load(from),
                load(from.add(LANE)),
                load(from.add(length - 2 * LANE)),
                load(from.add(length - LANE)),
            ];
            store(to, lanes[0]);
            store(to.add(LANE), lanes[1]);
            store(to.add(length - 2 * LANE), lanes[2]);
            store(to.add(length - LANE), lanes[3]);
        } else if length >= LANE {
            let (head, tail) = (load(from), load(from.add(length - LANE)));
            store(to, head);
            store(to.add(length - LANE), tail);
        } else if length >= 8 {
            let (head, tail) = (
                from.cast::<u64>().read_unaligned(),
                from.add(length - 8).cast::<u64>().read_unaligned(),
            );
            to.cast::<u64>().write_unaligned(head);
            to.add(length - 8).cast::<u64>().write_unaligned(tail);
        } else if length >= 4 {
            let (head, tail) = (
                from.cast::<u32>().read_unaligned(),
                from.add(length - 4).cast::<u32>().read_unaligned(),
            );
            to.cast::<u32>().write_unaligned(head);
            to.add(length - 4).cast::<u32>().write_unaligned(tail);
        } else if length >= 2 {
            let (head, tail) = (
                from.cast::<u16>().read_unaligned(),
                from.add(length - 2).cast::<u16>().read_unaligned(),
            );
            to.cast::<u16>().write_unaligned(head);
            to.add(length - 2).cast::<u16>().write_unaligned(tail);
        } else if length == 1 {
            *to = *from;
        }
    }
}

#[inline(always)]
unsafe fn load(at: *const u8) -> __m128i {
    unsafe { _mm_loadu_si128(at.cast()) }
}

#[inline(always)]
unsafe fn store(at: *mut u8, value: __m128i) {
    unsafe { _mm_storeu_si128(at.cast(), value) }
}

#[inline(always)]
unsafe fn load_stride(at: *const u8) -> [__m128i; 4] {
    unsafe {
        [
            load(at),
            load(at.add(LANE)),
            load(at.add(2 * LANE)),
            load(at.add(3 * LANE)),
        ]
    }
}

#[inline(always)]
unsafe fn store_stride(at: *mut u8, lanes: [__m128i; 4]) {
    unsafe {
        store(at, lanes[0]);
        store(at.add(LANE), lanes[1]);
        store(at.add(2 * LANE), lanes[2]);
        store(at.add(3 * LANE), lanes[3]);
    }
}
