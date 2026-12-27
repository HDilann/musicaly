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

/// Zero-allocation raised-cosine (S-curve) gain envelope for click-free
/// pause, resume, track-switch, and seek transitions inside the audio callback.
#[derive(Debug, Clone, Copy)]
pub struct GainEnvelope {
    current: f32,
    start: f32,
    target: f32,
    elapsed_frames: u32,
    total_frames: u32,
    active: bool,
}

impl GainEnvelope {
    pub fn new(initial: f32) -> Self {
        let v = initial.clamp(0.0, 1.0);
        Self {
            current: v,
            start: v,
            target: v,
            elapsed_frames: 0,
            total_frames: 0,
            active: false,
        }
    }

    pub fn snap(&mut self, value: f32) {
        let v = value.clamp(0.0, 1.0);
        self.current = v;
        self.start = v;
        self.target = v;
        self.elapsed_frames = 0;
        self.total_frames = 0;
        self.active = false;
    }

    pub fn ramp_to(&mut self, target: f32, sample_rate: u32, duration_ms: u32) {
        let clamped_target = target.clamp(0.0, 1.0);
        let frames = ((sample_rate as u64 * duration_ms as u64) / 1000) as u32;
        if frames == 0 || (self.current - clamped_target).abs() < 0.0005 {
            self.snap(clamped_target);
            return;
        }
        self.start = self.current;
        self.target = clamped_target;
        self.elapsed_frames = 0;
        self.total_frames = frames;
        self.active = true;
    }

    #[inline]
    pub fn next_gain(&mut self) -> f32 {
        if !self.active {
            return self.current;
        }
        self.elapsed_frames = self.elapsed_frames.saturating_add(1);
        if self.elapsed_frames >= self.total_frames {
            self.current = self.target;
            self.active = false;
            return self.current;
        }
        let t = self.elapsed_frames as f32 / self.total_frames as f32;
        // Smooth raised-cosine S-curve with zero slope at both endpoints.
        let shaped = 0.5 - 0.5 * (PI * t).cos();
        self.current = self.start + (self.target - self.start) * shaped;
        self.current
    }

    #[inline]
    pub fn current(&self) -> f32 {
        self.current
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    pub fn is_faded_out(&self) -> bool {
        !self.active && self.current <= 0.0005
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeState {
    Playing,
    Paused,
    FadingIn,
    FadingOutToPause,
    FadingOutToSwitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeTransition {
    ReachedPause,
    ReadyToSwitch,
}

/// Unified click-free fade state machine for pause, resume, seek, and manual track switching.
#[derive(Debug, Clone, Copy)]
pub struct FadeStateMachine {
    state: FadeState,
    envelope: GainEnvelope,
}

impl FadeStateMachine {
    pub fn new(initially_playing: bool) -> Self {
        let initial = if initially_playing { 1.0 } else { 0.0 };
        Self {
            state: if initially_playing {
                FadeState::Playing
            } else {
                FadeState::Paused
            },
            envelope: GainEnvelope::new(initial),
        }
    }

    pub fn state(&self) -> FadeState {
        self.state
    }

    pub fn current_gain(&self) -> f32 {
        self.envelope.current()
    }

    pub fn snap_stopped(&mut self) {
        self.state = FadeState::Paused;
        self.envelope.snap(0.0);
    }

    pub fn request_play(&mut self, sample_rate: u32, duration_ms: u32, fade_enabled: bool) {
        if fade_enabled {
            self.state = FadeState::FadingIn;
            self.envelope.ramp_to(1.0, sample_rate, duration_ms);
        } else {
            self.state = FadeState::Playing;
            self.envelope.snap(1.0);
        }
    }

    pub fn request_pause(&mut self, sample_rate: u32, duration_ms: u32, fade_enabled: bool) {
        if fade_enabled && self.envelope.current() > 0.0005 {
            self.state = FadeState::FadingOutToPause;
            self.envelope.ramp_to(0.0, sample_rate, duration_ms);
        } else {
            self.state = FadeState::Paused;
            self.envelope.snap(0.0);
        }
    }

    /// Request a manual track switch.
    /// Returns `true` if the audio callback must fade out to `0.0` before swapping decoders.
    /// Rapid re-calls while already in `FadingOutToSwitch` keep fading downward without
    /// jumping gain back up.
    pub fn request_switch(
        &mut self,
        sample_rate: u32,
        duration_ms: u32,
        fade_enabled: bool,
    ) -> bool {
        if !fade_enabled {
            return false;
        }
        if self.state == FadeState::FadingOutToSwitch {
            // Already ramping down to silence — keep the current smooth trajectory.
            return true;
        }
        if self.envelope.current() <= 0.0005 || self.state == FadeState::Paused {
            return false;
        }
        self.state = FadeState::FadingOutToSwitch;
        self.envelope.ramp_to(0.0, sample_rate, duration_ms.max(220));
        true
    }

    pub fn begin_switch_fade_in(
        &mut self,
        sample_rate: u32,
        duration_ms: u32,
        fade_enabled: bool,
    ) {
        if fade_enabled {
            self.envelope.snap(0.0);
            self.state = FadeState::FadingIn;
            self.envelope.ramp_to(1.0, sample_rate, duration_ms.max(180));
        } else {
            self.envelope.snap(1.0);
            self.state = FadeState::Playing;
        }
    }

    pub fn ramp_seek_out(&mut self, sample_rate: u32, duration_ms: u32) {
        self.envelope.ramp_to(0.0, sample_rate, duration_ms);
    }

    pub fn ramp_seek_in(&mut self, sample_rate: u32, duration_ms: u32) {
        self.state = FadeState::FadingIn;
        self.envelope.ramp_to(1.0, sample_rate, duration_ms);
    }

    #[inline]
    pub fn next_sample_gain(&mut self) -> (f32, Option<FadeTransition>) {
        let g = self.envelope.next_gain();
        if !self.envelope.is_active() {
            match self.state {
                FadeState::FadingIn => {
                    self.state = FadeState::Playing;
                }
                FadeState::FadingOutToPause => {
                    self.state = FadeState::Paused;
                    return (0.0, Some(FadeTransition::ReachedPause));
                }
                FadeState::FadingOutToSwitch => {
                    self.state = FadeState::Paused;
                    return (0.0, Some(FadeTransition::ReadyToSwitch));
                }
                FadeState::Playing | FadeState::Paused => {}
            }
        }
        (g, None)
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

    #[test]
    fn gain_envelope_fades_smoothly_down_and_up() {
        let mut env = GainEnvelope::new(1.0);
        env.ramp_to(0.0, 48000, 10);
        let mut last = env.current();
        for _ in 0..480 {
            let g = env.next_gain();
            assert!(g.is_finite());
            assert!(g <= last + 1e-5);
            last = g;
        }
        assert!(env.is_faded_out());
        assert_eq!(env.current(), 0.0);

        env.ramp_to(1.0, 48000, 10);
        let mut prev = env.current();
        for _ in 0..480 {
            let g = env.next_gain();
            assert!(g.is_finite());
            assert!(g + 1e-5 >= prev);
            prev = g;
        }
        assert!((env.current() - 1.0).abs() < 1e-5);
        assert!(!env.is_active());
    }

    #[test]
    fn rapid_retarget_keeps_gain_monotonic_and_switches_once() {
        let mut fsm = FadeStateMachine::new(true);
        assert!(fsm.request_switch(48000, 220, true));
        assert_eq!(fsm.state(), FadeState::FadingOutToSwitch);

        // Advance partway through Track A fade-out.
        let mut last = fsm.current_gain();
        for _ in 0..2400 {
            let (g, tr) = fsm.next_sample_gain();
            assert!(g.is_finite() && g <= last + 1e-5);
            assert!(tr.is_none());
            last = g;
        }
        assert!(last < 1.0 && last > 0.0);

        // Rapidly click Track B mid-fade — gain must NOT jump back up.
        assert!(fsm.request_switch(48000, 220, true));
        assert_eq!(fsm.state(), FadeState::FadingOutToSwitch);

        let mut switched = false;
        for _ in 0..12000 {
            let (g, tr) = fsm.next_sample_gain();
            assert!(g.is_finite() && g <= last + 1e-5);
            last = g;
            if tr == Some(FadeTransition::ReadyToSwitch) {
                switched = true;
                break;
            }
        }
        assert!(switched);
        assert_eq!(last, 0.0);
    }

    #[test]
    fn switch_from_paused_goes_straight_to_fade_in() {
        let mut fsm = FadeStateMachine::new(false);
        assert!(!fsm.request_switch(48000, 220, true));
        fsm.begin_switch_fade_in(48000, 200, true);
        assert_eq!(fsm.state(), FadeState::FadingIn);
        assert_eq!(fsm.current_gain(), 0.0);
        for _ in 0..10000 {
            let _ = fsm.next_sample_gain();
        }
        assert_eq!(fsm.state(), FadeState::Playing);
        assert!((fsm.current_gain() - 1.0).abs() < 1e-5);
    }
}
