use rubato::{FftFixedInOut, Resampler};

/// High-quality stereo streaming resampler backed by `rubato` when sample rates differ.
pub struct StereoResampler {
    in_rate: u32,
    out_rate: u32,
    inner: Option<FftFixedInOut<f32>>,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
}

impl StereoResampler {
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        let inner = if in_rate != out_rate && in_rate > 0 && out_rate > 0 {
            FftFixedInOut::<f32>::new(in_rate as usize, out_rate as usize, 1024, 2).ok()
        } else {
            None
        };

        Self {
            in_rate,
            out_rate,
            inner,
            in_l: Vec::with_capacity(2048),
            in_r: Vec::with_capacity(2048),
        }
    }

    pub fn needs_resampling(&self) -> bool {
        self.in_rate != self.out_rate
    }

    pub fn reset(&mut self) {
        self.in_l.clear();
        self.in_r.clear();
        if let Some(r) = &mut self.inner {
            r.reset();
        }
    }

    /// Convert interleaved stereo input samples into interleaved stereo output samples.
    pub fn process_interleaved(&mut self, input: &[f32], output: &mut Vec<f32>) {
        output.clear();
        if !self.needs_resampling() {
            output.extend_from_slice(input);
            return;
        }

        if let Some(resampler) = &mut self.inner {
            for frame in input.chunks_exact(2) {
                self.in_l.push(frame[0]);
                self.in_r.push(frame[1]);
            }

            let needed = resampler.input_frames_next();
            while self.in_l.len() >= needed {
                let chunk_l: Vec<f32> = self.in_l.drain(..needed).collect();
                let chunk_r: Vec<f32> = self.in_r.drain(..needed).collect();
                let waves_in = vec![chunk_l, chunk_r];
                if let Ok(waves_out) = resampler.process(&waves_in, None) {
                    if waves_out.len() >= 2 {
                        let frames = waves_out[0].len().min(waves_out[1].len());
                        output.reserve(frames * 2);
                        for i in 0..frames {
                            output.push(waves_out[0][i]);
                            output.push(waves_out[1][i]);
                        }
                    }
                }
            }
        } else {
            // Linear fallback if FFT setup fails for an unusual rate ratio.
            let ratio = self.in_rate as f64 / self.out_rate as f64;
            let in_frames = input.len() / 2;
            let out_frames = ((in_frames as f64) / ratio).round() as usize;
            output.reserve(out_frames * 2);
            for i in 0..out_frames {
                let pos = (i as f64 * ratio).min((in_frames.saturating_sub(1)) as f64);
                let idx = pos as usize;
                let frac = (pos - idx as f64) as f32;
                let next = (idx + 1).min(in_frames.saturating_sub(1));
                let l = input[idx * 2] * (1.0 - frac) + input[next * 2] * frac;
                let r = input[idx * 2 + 1] * (1.0 - frac) + input[next * 2 + 1] * frac;
                output.push(l);
                output.push(r);
            }
        }
    }
}
