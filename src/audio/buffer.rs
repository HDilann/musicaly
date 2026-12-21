use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;

pub type AudioProducer = ringbuf::HeapProd<f32>;
pub type AudioConsumer = ringbuf::HeapCons<f32>;

/// Create a lock-free SPSC ring buffer storing interleaved stereo `f32` samples.
pub fn create_audio_ringbuf(capacity_samples: usize) -> (AudioProducer, AudioConsumer) {
    let rb = HeapRb::<f32>::new(capacity_samples.max(4096));
    rb.split()
}

/// Push interleaved samples into the producer, returning how many were written.
#[inline]
pub fn push_samples(prod: &mut AudioProducer, samples: &[f32]) -> usize {
    prod.push_slice(samples)
}

/// Pop interleaved samples into `out`, filling any underrun tail with silence.
#[inline]
pub fn pop_samples_or_silence(cons: &mut AudioConsumer, out: &mut [f32]) -> usize {
    let read = cons.pop_slice(out);
    if read < out.len() {
        out[read..].fill(0.0);
    }
    read
}

/// Current number of buffered samples waiting for the audio callback.
#[inline]
pub fn buffered_samples(cons: &AudioConsumer) -> usize {
    cons.occupied_len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ringbuf_preserves_sample_order() {
        let (mut prod, mut cons) = create_audio_ringbuf(4096);
        let input = [0.1_f32, -0.2, 0.3, -0.4, 0.5, -0.6];
        assert_eq!(push_samples(&mut prod, &input), 6);

        let mut out = [1.0_f32; 8];
        let got = pop_samples_or_silence(&mut cons, &mut out);
        assert_eq!(got, 6);
        assert_eq!(&out[..6], &input);
        assert_eq!(&out[6..], &[0.0, 0.0]);
    }
}
