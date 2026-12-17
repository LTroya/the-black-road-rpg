/// Lightweight deterministic PRNG owned by each `RoomSim` (zero lock contention, reproducible tests).
#[derive(Debug, Clone)]
pub struct RoomRng {
    state: u64,
}

impl RoomRng {
    pub fn from_seed(seed: u64) -> Self {
        // Avoid the zero absorbing state of xorshift64*.
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Returns a uniform float in `[0.0, 1.0)`.
    pub fn next_unit_f32(&mut self) -> f32 {
        // Use the top 24 bits for exact IEEE-754 f32 mantissa precision.
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) / ((1u32 << 24) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_deterministic_unit_floats() {
        let mut a = RoomRng::from_seed(42);
        let mut b = RoomRng::from_seed(42);
        for _ in 0..100 {
            let va = a.next_unit_f32();
            let vb = b.next_unit_f32();
            assert_eq!(va, vb);
            assert!((0.0..1.0).contains(&va));
        }
    }
}
