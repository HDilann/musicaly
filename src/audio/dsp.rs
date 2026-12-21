use std::f32::consts::PI;

pub const EQ_BANDS_HZ: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    /// RBJ Audio EQ Cookbook peaking filter.
    fn peaking(freq_hz: f32, sample_rate: f32, gain_db: f32, q: f32) -> Self {
        if gain_db.abs() < 0.05 || sample_rate <= 0.0 || freq_hz >= sample_rate * 0.49 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * freq_hz / sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f32, c: BiquadCoeffs) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Real-time stereo 10-band graphic EQ with preamp, ReplayGain, and soft limiter.
pub struct DspChain {
    enabled: bool,
    sample_rate: f32,
    preamp_linear: f32,
    replay_gain_linear: f32,
    bands_db: [f32; 10],
    coeffs: [BiquadCoeffs; 10],
    left: [BiquadState; 10],
    right: [BiquadState; 10],
}

impl DspChain {
    pub fn new(sample_rate: u32) -> Self {
        let mut chain = Self {
            enabled: false,
            sample_rate: sample_rate.max(8000) as f32,
            preamp_linear: 1.0,
            replay_gain_linear: 1.0,
            bands_db: [0.0; 10],
            coeffs: [BiquadCoeffs::identity(); 10],
            left: [BiquadState::default(); 10],
            right: [BiquadState::default(); 10],
        };
        chain.recompute();
        chain
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let sr = sample_rate.max(8000) as f32;
        if (sr - self.sample_rate).abs() > 1.0 {
            self.sample_rate = sr;
            self.recompute();
            self.reset();
        }
    }

    pub fn configure(&mut self, enabled: bool, preamp_db: f32, bands_db: [f32; 10]) {
        self.enabled = enabled;
        self.preamp_linear = db_to_linear(preamp_db.clamp(-12.0, 12.0));
        for (dst, src) in self.bands_db.iter_mut().zip(bands_db.iter()) {
            *dst = src.clamp(-12.0, 12.0);
        }
        self.recompute();
    }

    pub fn set_replay_gain_db(&mut self, rg_db: f32) {
        self.replay_gain_linear = db_to_linear(rg_db.clamp(-18.0, 12.0));
    }

    pub fn reset(&mut self) {
        for s in &mut self.left {
            s.reset();
        }
        for s in &mut self.right {
            s.reset();
        }
    }

    fn recompute(&mut self) {
        for (i, freq) in EQ_BANDS_HZ.iter().enumerate() {
            self.coeffs[i] = BiquadCoeffs::peaking(*freq, self.sample_rate, self.bands_db[i], 1.41);
        }
    }

    /// Process an interleaved stereo frame pair in-place.
    #[inline]
    pub fn process_stereo(&mut self, l: &mut f32, r: &mut f32) {
        let mut sl = *l * self.replay_gain_linear;
        let mut sr = *r * self.replay_gain_linear;

        if self.enabled {
            sl *= self.preamp_linear;
            sr *= self.preamp_linear;
            for i in 0..10 {
                sl = self.left[i].process(sl, self.coeffs[i]);
                sr = self.right[i].process(sr, self.coeffs[i]);
            }
        }

        // Gentle transparent soft limiter to prevent harsh digital clipping.
        *l = soft_limit(sl);
        *r = soft_limit(sr);
    }
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[inline]
pub fn soft_limit(x: f32) -> f32 {
    if x.abs() <= 0.96 {
        x
    } else {
        let sign = x.signum();
        let excess = x.abs() - 0.96;
        sign * (0.96 + 0.04 * excess.tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_conversion_matches_expected_values() {
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-5);
        assert!((db_to_linear(-6.0) - 0.501187).abs() < 1e-3);
        assert!((db_to_linear(6.0) - 1.995262).abs() < 1e-3);
    }

    #[test]
    fn soft_limiter_bounds_peaks() {
        assert_eq!(soft_limit(0.5), 0.5);
        assert!(soft_limit(5.0) <= 1.0);
        assert!(soft_limit(-5.0) >= -1.0);
    }

    #[test]
    fn eq_bypass_preserves_unity_signal() {
        let mut dsp = DspChain::new(48000);
        let mut l = 0.25_f32;
        let mut r = -0.25_f32;
        dsp.process_stereo(&mut l, &mut r);
        assert!((l - 0.25).abs() < 1e-5);
        assert!((r + 0.25).abs() < 1e-5);
    }
}
