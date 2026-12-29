#[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
mod imp {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    pub struct Vec8 {
        lo: v128,
        hi: v128,
    }

    impl Vec8 {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {
            let v = f32x4_splat(value);
            Self { lo: v, hi: v }
        }

        #[inline(always)]
        pub unsafe fn scaled_add_ptr(self, scale: *const f32, other: Self) -> Self {
            let s = v128_load32_splat(scale as *const u32);
            Self {
                lo: f32x4_relaxed_madd(other.lo, s, self.lo),
                hi: f32x4_relaxed_madd(other.hi, s, self.hi),
            }
        }

        #[inline(always)]
        pub fn load(data: &[f32], offset: usize) -> Self {
            unsafe {
                let ptr = data.as_ptr().add(offset) as *const v128;
                Self {
                    lo: v128_load(ptr),
                    hi: v128_load(ptr.add(1)),
                }
            }
        }

        #[inline(always)]
        pub fn store(self, data: &mut [f32], offset: usize) {
            unsafe {
                let ptr = data.as_mut_ptr().add(offset) as *mut v128;
                v128_store(ptr, self.lo);
                v128_store(ptr.add(1), self.hi);
            }
        }

        #[inline(always)]
        pub fn scaled_add(self, scale: f32, other: Self) -> Self {
            let s = f32x4_splat(scale);
            Self {
                lo: f32x4_relaxed_madd(other.lo, s, self.lo),
                hi: f32x4_relaxed_madd(other.hi, s, self.hi),
            }
        }

        #[inline(always)]
        pub fn add(self, other: Self) -> Self {
            Self {
                lo: f32x4_add(self.lo, other.lo),
                hi: f32x4_add(self.hi, other.hi),
            }
        }

        #[inline(always)]
        pub fn mul_add(self, a: Self, b: Self) -> Self {
            Self {
                lo: f32x4_relaxed_madd(a.lo, b.lo, self.lo),
                hi: f32x4_relaxed_madd(a.hi, b.hi, self.hi),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn abs(self) -> Self {
            Self {
                lo: f32x4_abs(self.lo),
                hi: f32x4_abs(self.hi),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn max(self, other: Self) -> Self {
            Self {
                lo: f32x4_max(self.lo, other.lo),
                hi: f32x4_max(self.hi, other.hi),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn min(self, other: Self) -> Self {
            Self {
                lo: f32x4_min(self.lo, other.lo),
                hi: f32x4_min(self.hi, other.hi),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn round(self) -> Self {
            Self {
                lo: f32x4_nearest(self.lo),
                hi: f32x4_nearest(self.hi),
            }
        }

        #[inline(always)]
        pub fn sum_lanes(self) -> f32 {
            let lo = self.lo;
            let hi = self.hi;
            unsafe {
                f32x4_extract_lane::<0>(lo)
                    + f32x4_extract_lane::<1>(lo)
                    + f32x4_extract_lane::<2>(lo)
                    + f32x4_extract_lane::<3>(lo)
                    + f32x4_extract_lane::<0>(hi)
                    + f32x4_extract_lane::<1>(hi)
                    + f32x4_extract_lane::<2>(hi)
                    + f32x4_extract_lane::<3>(hi)
            }
        }
    }
}

#[cfg(all(
    target_arch = "wasm32",
    target_feature = "simd128",
    not(target_feature = "relaxed-simd")
))]
mod imp {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    pub struct Vec8 {
        lo: v128,
        hi: v128,
    }

    impl Vec8 {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {
            let v = f32x4_splat(value);
            Self { lo: v, hi: v }
        }

        #[inline(always)]
        pub unsafe fn scaled_add_ptr(self, scale: *const f32, other: Self) -> Self {
            let s = v128_load32_splat(scale as *const u32);
            Self {
                lo: f32x4_add(self.lo, f32x4_mul(other.lo, s)),
                hi: f32x4_add(self.hi, f32x4_mul(other.hi, s)),
            }
        }

        #[inline(always)]
        pub fn load(data: &[f32], offset: usize) -> Self {
            unsafe {
                let ptr = data.as_ptr().add(offset) as *const v128;
                Self {
                    lo: v128_load(ptr),
                    hi: v128_load(ptr.add(1)),
                }
            }
        }

        #[inline(always)]
        pub fn store(self, data: &mut [f32], offset: usize) {
            unsafe {
                let ptr = data.as_mut_ptr().add(offset) as *mut v128;
                v128_store(ptr, self.lo);
                v128_store(ptr.add(1), self.hi);
            }
        }

        #[inline(always)]
        pub fn scaled_add(self, scale: f32, other: Self) -> Self {
            let s = f32x4_splat(scale);
            Self {
                lo: f32x4_add(self.lo, f32x4_mul(other.lo, s)),
                hi: f32x4_add(self.hi, f32x4_mul(other.hi, s)),
            }
        }

        #[inline(always)]
        pub fn add(self, other: Self) -> Self {
            Self {
                lo: f32x4_add(self.lo, other.lo),
                hi: f32x4_add(self.hi, other.hi),
            }
        }

        #[inline(always)]
        pub fn mul_add(self, a: Self, b: Self) -> Self {
            Self {
                lo: f32x4_add(self.lo, f32x4_mul(a.lo, b.lo)),
                hi: f32x4_add(self.hi, f32x4_mul(a.hi, b.hi)),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn abs(self) -> Self {
            Self {
                lo: f32x4_abs(self.lo),
                hi: f32x4_abs(self.hi),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn max(self, other: Self) -> Self {
            Self {
                lo: f32x4_max(self.lo, other.lo),
                hi: f32x4_max(self.hi, other.hi),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn min(self, other: Self) -> Self {
            Self {
                lo: f32x4_min(self.lo, other.lo),
                hi: f32x4_min(self.hi, other.hi),
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn round(self) -> Self {
            Self {
                lo: f32x4_nearest(self.lo),
                hi: f32x4_nearest(self.hi),
            }
        }

        #[inline(always)]
        pub fn sum_lanes(self) -> f32 {
            let lo = self.lo;
            let hi = self.hi;
            unsafe {
                f32x4_extract_lane::<0>(lo)
                    + f32x4_extract_lane::<1>(lo)
                    + f32x4_extract_lane::<2>(lo)
                    + f32x4_extract_lane::<3>(lo)
                    + f32x4_extract_lane::<0>(hi)
                    + f32x4_extract_lane::<1>(hi)
                    + f32x4_extract_lane::<2>(hi)
                    + f32x4_extract_lane::<3>(hi)
            }
        }
    }
}

#[cfg(all(target_arch = "x86_64", not(target_arch = "wasm32")))]
mod imp {
    use std::arch::x86_64::*;

    #[derive(Clone, Copy)]
    pub struct Vec8 {
        lo: __m128,
        hi: __m128,
    }

    impl Vec8 {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {
            let v = unsafe { _mm_set1_ps(value) };
            Self { lo: v, hi: v }
        }

        #[inline(always)]
        pub unsafe fn scaled_add_ptr(self, scale: *const f32, other: Self) -> Self {
            let s = _mm_set1_ps(*scale);
            Self {
                lo: _mm_add_ps(self.lo, _mm_mul_ps(other.lo, s)),
                hi: _mm_add_ps(self.hi, _mm_mul_ps(other.hi, s)),
            }
        }

        #[inline(always)]
        pub fn load(data: &[f32], offset: usize) -> Self {
            unsafe {
                let ptr = data.as_ptr().add(offset);
                Self {
                    lo: _mm_loadu_ps(ptr),
                    hi: _mm_loadu_ps(ptr.add(4)),
                }
            }
        }

        #[inline(always)]
        pub fn store(self, data: &mut [f32], offset: usize) {
            unsafe {
                let ptr = data.as_mut_ptr().add(offset);
                _mm_storeu_ps(ptr, self.lo);
                _mm_storeu_ps(ptr.add(4), self.hi);
            }
        }

        #[inline(always)]
        pub fn scaled_add(self, scale: f32, other: Self) -> Self {
            unsafe {
                let s = _mm_set1_ps(scale);
                Self {
                    lo: _mm_add_ps(self.lo, _mm_mul_ps(other.lo, s)),
                    hi: _mm_add_ps(self.hi, _mm_mul_ps(other.hi, s)),
                }
            }
        }

        #[inline(always)]
        pub fn add(self, other: Self) -> Self {
            unsafe {
                Self {
                    lo: _mm_add_ps(self.lo, other.lo),
                    hi: _mm_add_ps(self.hi, other.hi),
                }
            }
        }

        #[inline(always)]
        pub fn mul_add(self, a: Self, b: Self) -> Self {
            unsafe {
                Self {
                    lo: _mm_add_ps(self.lo, _mm_mul_ps(a.lo, b.lo)),
                    hi: _mm_add_ps(self.hi, _mm_mul_ps(a.hi, b.hi)),
                }
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn abs(self) -> Self {
            unsafe {
                let mask = _mm_castsi128_ps(_mm_set1_epi32(0x7fff_ffff));
                Self {
                    lo: _mm_and_ps(self.lo, mask),
                    hi: _mm_and_ps(self.hi, mask),
                }
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn max(self, other: Self) -> Self {
            unsafe {
                Self {
                    lo: _mm_max_ps(self.lo, other.lo),
                    hi: _mm_max_ps(self.hi, other.hi),
                }
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn min(self, other: Self) -> Self {
            unsafe {
                Self {
                    lo: _mm_min_ps(self.lo, other.lo),
                    hi: _mm_min_ps(self.hi, other.hi),
                }
            }
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn round(self) -> Self {
            unsafe {
                Self {
                    lo: _mm_cvtepi32_ps(_mm_cvtps_epi32(self.lo)),
                    hi: _mm_cvtepi32_ps(_mm_cvtps_epi32(self.hi)),
                }
            }
        }

        #[inline(always)]
        pub fn sum_lanes(self) -> f32 {
            unsafe {
                let mut lanes = [0.0f32; 8];
                _mm_storeu_ps(lanes.as_mut_ptr(), self.lo);
                _mm_storeu_ps(lanes.as_mut_ptr().add(4), self.hi);
                (lanes[0] + lanes[1] + lanes[2] + lanes[3])
                    + (lanes[4] + lanes[5] + lanes[6] + lanes[7])
            }
        }
    }
}

#[cfg(not(any(target_arch = "wasm32", target_arch = "x86_64")))]
mod imp {
    #[derive(Clone, Copy)]
    pub struct Vec8(pub [f32; 8]);

    impl Vec8 {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {
            Self([value; 8])
        }

        #[inline(always)]
        pub unsafe fn scaled_add_ptr(self, scale: *const f32, other: Self) -> Self {
            self.scaled_add(*scale, other)
        }

        #[inline(always)]
        pub fn load(data: &[f32], offset: usize) -> Self {
            let mut out = [0.0f32; 8];
            for i in 0..8 {
                out[i] = data[offset + i];
            }
            Self(out)
        }

        #[inline(always)]
        pub fn store(self, data: &mut [f32], offset: usize) {
            for i in 0..8 {
                data[offset + i] = self.0[i];
            }
        }

        #[inline(always)]
        pub fn scaled_add(self, scale: f32, other: Self) -> Self {
            let mut out = self.0;
            for i in 0..8 {
                out[i] += scale * other.0[i];
            }
            Self(out)
        }

        #[inline(always)]
        pub fn add(self, other: Self) -> Self {
            let mut out = self.0;
            for i in 0..8 {
                out[i] += other.0[i];
            }
            Self(out)
        }

        #[inline(always)]
        pub fn mul_add(self, a: Self, b: Self) -> Self {
            let mut out = self.0;
            for i in 0..8 {
                out[i] += a.0[i] * b.0[i];
            }
            Self(out)
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn abs(self) -> Self {
            let mut out = self.0;
            for i in 0..8 {
                out[i] = out[i].abs();
            }
            Self(out)
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn max(self, other: Self) -> Self {
            let mut out = self.0;
            for i in 0..8 {
                if other.0[i] > out[i] {
                    out[i] = other.0[i];
                }
            }
            Self(out)
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn min(self, other: Self) -> Self {
            let mut out = self.0;
            for i in 0..8 {
                if other.0[i] < out[i] {
                    out[i] = other.0[i];
                }
            }
            Self(out)
        }

        #[inline(always)]
        #[allow(dead_code)]
        pub fn round(self) -> Self {
            let mut out = self.0;
            for i in 0..8 {
                out[i] = out[i].round();
            }
            Self(out)
        }

        #[inline(always)]
        pub fn sum_lanes(self) -> f32 {
            (self.0[0] + self.0[1] + self.0[2] + self.0[3])
                + (self.0[4] + self.0[5] + self.0[6] + self.0[7])
        }
    }
}

pub use imp::Vec8;
