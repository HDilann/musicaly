use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use parking_lot::Mutex;

use crate::audio::buffer::{create_audio_ringbuf, pop_samples_or_silence, push_samples};
use crate::audio::decoder::AudioDecoder;
use crate::audio::dsp::{DspChain, FadeStateMachine, FadeTransition};
use crate::audio::resampler::StereoResampler;
use crate::config::{EqConfig, WasapiMode};
use crate::error::{MusicalyError, Result};

#[derive(Debug, Clone)]
pub enum EngineEvent {
    TrackLoaded {
        path: PathBuf,
        sample_rate: u32,
        bit_depth: Option<u32>,
        duration_secs: f64,
        codec_label: String,
    },
    TrackEnded,
    PlaybackError(String),
    DeviceChanged(String),
}

#[derive(Debug)]
enum AudioCommand {
    Load {
        path: PathBuf,
        start_secs: f64,
        autoplay: bool,
        replay_gain_db: f32,
        smooth_switch: bool,
    },
    Play,
    Pause,
    Stop,
    Seek(f64),
    SetEq(EqConfig),
    SetFade {
        pause_enabled: bool,
        switch_enabled: bool,
        duration_ms: u32,
    },
    SetDevice(Option<String>, WasapiMode),
    SetFfmpegPath(Option<PathBuf>),
    Shutdown,
}

struct PendingSwitch {
    path: PathBuf,
    decoder: AudioDecoder,
    start_secs: f64,
    autoplay: bool,
    replay_gain_db: f32,
}

pub struct SharedAudioState {
    /// User-visible playback intent (true while playing, immediately false on pause).
    pub playing: AtomicBool,
    /// True while audio callback should pull samples (stays true during fade-outs).
    output_active: AtomicBool,
    /// Set by audio callback once `FadingOutToSwitch` hits gain `0.0`.
    switch_ready: AtomicBool,
    /// Set by worker after swapping decoders at gain `0.0` so callback drains stale old samples.
    flush_ringbuf: AtomicBool,
    pub muted: AtomicBool,
    pub fade_on_pause: AtomicBool,
    pub fade_on_track_switch: AtomicBool,
    pub fade_duration_ms: AtomicU32,
    volume_bits: AtomicU32,
    position_frames: AtomicU64,
    output_sample_rate: AtomicU32,
    pub dsp: Mutex<DspChain>,
    fade: Mutex<FadeStateMachine>,
}

impl SharedAudioState {
    fn new(sample_rate: u32) -> Self {
        Self {
            playing: AtomicBool::new(false),
            output_active: AtomicBool::new(false),
            switch_ready: AtomicBool::new(false),
            flush_ringbuf: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            fade_on_pause: AtomicBool::new(true),
            fade_on_track_switch: AtomicBool::new(true),
            fade_duration_ms: AtomicU32::new(200),
            volume_bits: AtomicU32::new(0.8_f32.to_bits()),
            position_frames: AtomicU64::new(0),
            output_sample_rate: AtomicU32::new(sample_rate),
            dsp: Mutex::new(DspChain::new(sample_rate)),
            fade: Mutex::new(FadeStateMachine::new(false)),
        }
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    pub fn set_volume(&self, v: f32) {
        self.volume_bits
            .store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn position_secs(&self) -> f64 {
        let frames = self.position_frames.load(Ordering::Relaxed);
        let sr = self.output_sample_rate.load(Ordering::Relaxed).max(1);
        frames as f64 / sr as f64
    }
}

pub struct AudioEngine {
    cmd_tx: Sender<AudioCommand>,
    events_rx: Receiver<EngineEvent>,
    shared: Arc<SharedAudioState>,
}

impl AudioEngine {
    pub fn start(
        initial_device: Option<String>,
        wasapi_mode: WasapiMode,
        volume: f32,
        muted: bool,
        eq: EqConfig,
        fade_on_pause: bool,
        fade_on_track_switch: bool,
        fade_duration_ms: u32,
        ffmpeg_path: Option<PathBuf>,
    ) -> Result<Self> {
        let shared = Arc::new(SharedAudioState::new(48000));
        shared.set_volume(volume);
        shared.muted.store(muted, Ordering::Relaxed);
        shared.fade_on_pause.store(fade_on_pause, Ordering::Relaxed);
        shared
            .fade_on_track_switch
            .store(fade_on_track_switch, Ordering::Relaxed);
        shared
            .fade_duration_ms
            .store(fade_duration_ms.clamp(20, 1000), Ordering::Relaxed);
        shared
            .dsp
            .lock()
            .configure(eq.enabled, eq.preamp_db, eq.bands_db);

        let (cmd_tx, cmd_rx) = mpsc::channel::<AudioCommand>();
        let (events_tx, events_rx) = mpsc::channel::<EngineEvent>();
        let shared_thread = Arc::clone(&shared);

        thread::Builder::new()
            .name("musicaly-audio".into())
            .spawn(move || {
                audio_worker(
                    cmd_rx,
                    events_tx,
                    shared_thread,
                    initial_device,
                    wasapi_mode,
                    ffmpeg_path,
                );
            })
            .map_err(|e| MusicalyError::AudioDevice(format!("spawn audio thread failed: {e}")))?;

        Ok(Self {
            cmd_tx,
            events_rx,
            shared,
        })
    }

    pub fn list_output_devices() -> Vec<String> {
        let host = get_windows_host();
        let Ok(devices) = host.output_devices() else {
            return Vec::new();
        };
        devices.filter_map(|d| d.name().ok()).collect()
    }

    pub fn load(
        &self,
        path: PathBuf,
        start_secs: f64,
        autoplay: bool,
        replay_gain_db: f32,
        smooth_switch: bool,
    ) {
        let _ = self.cmd_tx.send(AudioCommand::Load {
            path,
            start_secs,
            autoplay,
            replay_gain_db,
            smooth_switch,
        });
    }

    pub fn set_fade(&self, pause_enabled: bool, switch_enabled: bool, duration_ms: u32) {
        let clamped = duration_ms.clamp(20, 1000);
        self.shared
            .fade_on_pause
            .store(pause_enabled, Ordering::Relaxed);
        self.shared
            .fade_on_track_switch
            .store(switch_enabled, Ordering::Relaxed);
        self.shared
            .fade_duration_ms
            .store(clamped, Ordering::Relaxed);
        let _ = self.cmd_tx.send(AudioCommand::SetFade {
            pause_enabled,
            switch_enabled,
            duration_ms: clamped,
        });
    }

    pub fn play(&self) {
        let _ = self.cmd_tx.send(AudioCommand::Play);
    }

    pub fn pause(&self) {
        let _ = self.cmd_tx.send(AudioCommand::Pause);
    }

    pub fn stop(&self) {
        let _ = self.cmd_tx.send(AudioCommand::Stop);
    }

    pub fn seek(&self, secs: f64) {
        let _ = self.cmd_tx.send(AudioCommand::Seek(secs.max(0.0)));
    }

    pub fn set_volume(&self, vol: f32) {
        self.shared.set_volume(vol);
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_eq(&self, eq: EqConfig) {
        let _ = self.cmd_tx.send(AudioCommand::SetEq(eq));
    }

    pub fn set_device(&self, name: Option<String>, mode: WasapiMode) {
        let _ = self.cmd_tx.send(AudioCommand::SetDevice(name, mode));
    }

    pub fn set_ffmpeg_path(&self, path: Option<PathBuf>) {
        let _ = self.cmd_tx.send(AudioCommand::SetFfmpegPath(path));
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }

    pub fn position_secs(&self) -> f64 {
        self.shared.position_secs()
    }

    pub fn try_recv_event(&self) -> Option<EngineEvent> {
        self.events_rx.try_recv().ok()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(AudioCommand::Shutdown);
    }
}

fn get_windows_host() -> cpal::Host {
    #[cfg(target_os = "windows")]
    {
        cpal::host_from_id(cpal::HostId::Wasapi).unwrap_or_else(|_| cpal::default_host())
    }
    #[cfg(not(target_os = "windows"))]
    {
        cpal::default_host()
    }
}

fn open_output_stream(
    device_name: Option<&str>,
    shared: Arc<SharedAudioState>,
    events_tx: &Sender<EngineEvent>,
) -> Result<(Stream, crate::audio::buffer::AudioProducer, u32, String)> {
    let host = get_windows_host();
    let device = if let Some(target) = device_name {
        host.output_devices()
            .ok()
            .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(target)))
            .or_else(|| host.default_output_device())
    } else {
        host.default_output_device()
    }
    .ok_or_else(|| MusicalyError::AudioDevice("No Windows audio output device found".into()))?;

    let active_name = device.name().unwrap_or_else(|_| "Default Output".into());
    let default_cfg = device
        .default_output_config()
        .map_err(|e| MusicalyError::AudioDevice(format!("default_output_config failed: {e}")))?;

    let out_sr = default_cfg.sample_rate().0;
    let out_channels = default_cfg.channels() as usize;
    let sample_format = default_cfg.sample_format();
    let stream_cfg: StreamConfig = default_cfg.into();

    shared.output_sample_rate.store(out_sr, Ordering::Relaxed);
    shared.dsp.lock().set_sample_rate(out_sr);

    // ~1.0 second stereo lock-free ring buffer.
    let (prod, mut cons) = create_audio_ringbuf((out_sr as usize) * 2);
    let err_tx = events_tx.clone();
    let cb_shared = Arc::clone(&shared);

    let err_fn = move |err| {
        tracing::error!("Audio output stream error: {err}");
        let _ = err_tx.send(EngineEvent::PlaybackError(format!(
            "Audio device error: {err}"
        )));
    };

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &stream_cfg,
            move |data: &mut [f32], _| {
                fill_callback_buffer(data, out_channels, &mut cons, &cb_shared);
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &stream_cfg,
            move |data: &mut [i16], _| {
                let mut tmp = vec![0.0_f32; data.len()];
                fill_callback_buffer(&mut tmp, out_channels, &mut cons, &cb_shared);
                for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                    *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            &stream_cfg,
            move |data: &mut [u16], _| {
                let mut tmp = vec![0.0_f32; data.len()];
                fill_callback_buffer(&mut tmp, out_channels, &mut cons, &cb_shared);
                for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                    *dst = ((src.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16;
                }
            },
            err_fn,
            None,
        ),
        other => {
            return Err(MusicalyError::AudioDevice(format!(
                "Unsupported sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| MusicalyError::AudioDevice(format!("build_output_stream failed: {e}")))?;

    stream
        .play()
        .map_err(|e| MusicalyError::AudioDevice(format!("stream.play failed: {e}")))?;

    Ok((stream, prod, out_sr, active_name))
}

fn fill_callback_buffer(
    out: &mut [f32],
    out_channels: usize,
    cons: &mut crate::audio::buffer::AudioConsumer,
    shared: &SharedAudioState,
) {
    if !shared.output_active.load(Ordering::Relaxed) {
        out.fill(0.0);
        return;
    }

    // Drain any stale old-track samples ONLY after gain has reached 0.0 and worker swapped decoders.
    if shared.flush_ringbuf.swap(false, Ordering::AcqRel) {
        let mut drain_buf = [0.0_f32; 4096];
        while pop_samples_or_silence(cons, &mut drain_buf) > 0 {}
    }

    let ch = out_channels.max(1);
    let frames = out.len() / ch;
    let stereo_needed = frames * 2;

    // Zero-allocation stack buffer for standard callback sizes; heap fallback only if huge.
    let mut stack_buf = [0.0_f32; 4096];
    let mut heap_buf = Vec::new();
    let stereo_buf: &mut [f32] = if stereo_needed <= stack_buf.len() {
        &mut stack_buf[..stereo_needed]
    } else {
        heap_buf.resize(stereo_needed, 0.0);
        &mut heap_buf[..stereo_needed]
    };

    let read = pop_samples_or_silence(cons, stereo_buf);
    let frames_read = (read / 2) as u64;
    shared
        .position_frames
        .fetch_add(frames_read, Ordering::Relaxed);

    let base_gain = if shared.muted.load(Ordering::Relaxed) {
        0.0
    } else {
        shared.volume()
    };

    // Apply per-sample smooth S-curve gain state machine.
    if let Some(mut fade) = shared.fade.try_lock() {
        let mut transition = None;
        for frame in stereo_buf.chunks_exact_mut(2) {
            let (env, tr) = fade.next_sample_gain();
            let g = base_gain * env;
            frame[0] *= g;
            frame[1] *= g;
            if tr.is_some() {
                transition = tr;
            }
        }
        match transition {
            Some(FadeTransition::ReachedPause) => {
                shared.output_active.store(false, Ordering::Release);
            }
            Some(FadeTransition::ReadyToSwitch) => {
                // Signal worker to swap to the pre-opened pending decoder at exact silence.
                shared.switch_ready.store(true, Ordering::Release);
            }
            None => {}
        }
    } else {
        for s in stereo_buf.iter_mut() {
            *s *= base_gain;
        }
    }

    if let Some(mut dsp) = shared.dsp.try_lock() {
        for frame in stereo_buf.chunks_exact_mut(2) {
            let (left, right) = frame.split_at_mut(1);
            dsp.process_stereo(&mut left[0], &mut right[0]);
        }
    }

    if ch == 2 {
        out[..stereo_needed].copy_from_slice(stereo_buf);
    } else if ch == 1 {
        for (i, sample) in out.iter_mut().take(frames).enumerate() {
            *sample = 0.5 * (stereo_buf[i * 2] + stereo_buf[i * 2 + 1]);
        }
    } else {
        for i in 0..frames {
            let l = stereo_buf[i * 2];
            let r = stereo_buf[i * 2 + 1];
            out[i * ch] = l;
            out[i * ch + 1] = r;
            for c in 2..ch {
                out[i * ch + c] = 0.0;
            }
        }
    }
}

fn audio_worker(
    cmd_rx: Receiver<AudioCommand>,
    events_tx: Sender<EngineEvent>,
    shared: Arc<SharedAudioState>,
    initial_device: Option<String>,
    initial_mode: WasapiMode,
    mut ffmpeg_path: Option<PathBuf>,
) {
    let mut current_device = initial_device;
    let mut _current_mode = initial_mode;
    let mut stream_state =
        open_output_stream(current_device.as_deref(), Arc::clone(&shared), &events_tx).ok();

    if let Some((_, _, _, ref name)) = stream_state {
        let _ = events_tx.send(EngineEvent::DeviceChanged(name.clone()));
    }

    let mut decoder: Option<AudioDecoder> = None;
    let mut pending_switch: Option<PendingSwitch> = None;
    let mut resampler: Option<StereoResampler> = None;
    let mut raw_chunk = Vec::<f32>::with_capacity(8192);
    let mut resampled_chunk = Vec::<f32>::with_capacity(8192);
    let mut pending = Vec::<f32>::with_capacity(16384);
    let mut pending_offset = 0usize;
    let mut eof_sent = false;

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                AudioCommand::Load {
                    path,
                    start_secs,
                    autoplay,
                    replay_gain_db,
                    smooth_switch,
                } => {
                    let switch_fade_enabled = shared.fade_on_track_switch.load(Ordering::Relaxed);
                    let fade_ms = shared.fade_duration_ms.load(Ordering::Relaxed);
                    let out_sr = shared.output_sample_rate.load(Ordering::Relaxed);

                    if stream_state.is_none() {
                        stream_state = open_output_stream(
                            current_device.as_deref(),
                            Arc::clone(&shared),
                            &events_tx,
                        )
                        .ok();
                    }

                    // Pre-open the new decoder off the audio thread immediately so switching
                    // at gain 0.0 is seamless even while the old track is fading out.
                    let opened = match AudioDecoder::open(&path, ffmpeg_path.as_deref()) {
                        Ok(mut dec) => {
                            if start_secs > 0.1 {
                                let _ = dec.seek(start_secs);
                            }
                            dec
                        }
                        Err(err) => {
                            tracing::error!("{err}");
                            let _ = events_tx.send(EngineEvent::PlaybackError(err.to_string()));
                            continue;
                        }
                    };

                    // If audible and manual smooth switch is enabled, ask the callback to fade
                    // out to 0.0 WITHOUT flushing the ring buffer or jumping gain back up.
                    let wait_for_fade = if smooth_switch
                        && switch_fade_enabled
                        && shared.output_active.load(Ordering::Relaxed)
                    {
                        shared.fade.lock().request_switch(out_sr, fade_ms, true)
                    } else {
                        false
                    };

                    if wait_for_fade {
                        // Replace any earlier pending target seamlessly (rapid-click safe).
                        pending_switch = Some(PendingSwitch {
                            path,
                            decoder: opened,
                            start_secs,
                            autoplay,
                            replay_gain_db,
                        });
                    } else {
                        pending_switch = None;
                        shared.switch_ready.store(false, Ordering::Release);
                        let info = opened.info().clone();
                        let cur_sr = shared.output_sample_rate.load(Ordering::Relaxed);
                        pending.clear();
                        pending_offset = 0;
                        eof_sent = false;
                        shared.dsp.lock().set_replay_gain_db(replay_gain_db);
                        shared.dsp.lock().reset();
                        shared
                            .position_frames
                            .store((start_secs.max(0.0) * cur_sr as f64) as u64, Ordering::Relaxed);
                        resampler = Some(StereoResampler::new(info.sample_rate, cur_sr));
                        decoder = Some(opened);
                        shared.flush_ringbuf.store(true, Ordering::Release);

                        if autoplay {
                            shared
                                .fade
                                .lock()
                                .begin_switch_fade_in(cur_sr, fade_ms, switch_fade_enabled);
                        } else {
                            shared.fade.lock().snap_stopped();
                        }
                        shared.playing.store(autoplay, Ordering::Relaxed);
                        shared.output_active.store(autoplay, Ordering::Release);

                        let _ = events_tx.send(EngineEvent::TrackLoaded {
                            path,
                            sample_rate: info.sample_rate,
                            bit_depth: info.bit_depth,
                            duration_secs: info.duration_secs,
                            codec_label: info.codec_label,
                        });
                    }
                }
                AudioCommand::Play => {
                    if decoder.is_some() {
                        let fade_enabled = shared.fade_on_pause.load(Ordering::Relaxed);
                        let fade_ms = shared.fade_duration_ms.load(Ordering::Relaxed);
                        let sr = shared.output_sample_rate.load(Ordering::Relaxed);
                        shared.fade.lock().request_play(sr, fade_ms, fade_enabled);
                        shared.playing.store(true, Ordering::Relaxed);
                        shared.output_active.store(true, Ordering::Release);
                    }
                }
                AudioCommand::Pause => {
                    shared.playing.store(false, Ordering::Relaxed);
                    let fade_enabled = shared.fade_on_pause.load(Ordering::Relaxed);
                    let fade_ms = shared.fade_duration_ms.load(Ordering::Relaxed);
                    let sr = shared.output_sample_rate.load(Ordering::Relaxed);
                    if fade_enabled && shared.output_active.load(Ordering::Relaxed) {
                        shared.fade.lock().request_pause(sr, fade_ms, true);
                    } else {
                        shared.fade.lock().snap_stopped();
                        shared.output_active.store(false, Ordering::Release);
                    }
                }
                AudioCommand::Stop => {
                    pending_switch = None;
                    shared.switch_ready.store(false, Ordering::Release);
                    shared.playing.store(false, Ordering::Relaxed);
                    shared.output_active.store(false, Ordering::Release);
                    shared.fade.lock().snap_stopped();
                    decoder = None;
                    pending.clear();
                    pending_offset = 0;
                    shared.position_frames.store(0, Ordering::Relaxed);
                }
                AudioCommand::Seek(secs) => {
                    if let Some(dec) = &mut decoder {
                        let was_active = shared.output_active.load(Ordering::Relaxed);
                        let out_sr = shared.output_sample_rate.load(Ordering::Relaxed);

                        // Tiny 30 ms de-click fade-out before seeking.
                        if was_active {
                            shared.fade.lock().ramp_seek_out(out_sr, 30);
                            thread::sleep(Duration::from_millis(32));
                        }

                        if let Err(err) = dec.seek(secs) {
                            tracing::warn!("Seek failed: {err}");
                        } else {
                            pending.clear();
                            pending_offset = 0;
                            eof_sent = false;
                            if let Some(rs) = &mut resampler {
                                rs.reset();
                            }
                            shared.flush_ringbuf.store(true, Ordering::Release);
                            shared
                                .position_frames
                                .store((secs.max(0.0) * out_sr as f64) as u64, Ordering::Relaxed);
                        }

                        if was_active && shared.playing.load(Ordering::Relaxed) {
                            shared.fade.lock().ramp_seek_in(out_sr, 35);
                        }
                    }
                }
                AudioCommand::SetFade {
                    pause_enabled,
                    switch_enabled,
                    duration_ms,
                } => {
                    shared.fade_on_pause.store(pause_enabled, Ordering::Relaxed);
                    shared
                        .fade_on_track_switch
                        .store(switch_enabled, Ordering::Relaxed);
                    shared
                        .fade_duration_ms
                        .store(duration_ms.clamp(20, 1000), Ordering::Relaxed);
                }
                AudioCommand::SetEq(eq) => {
                    shared
                        .dsp
                        .lock()
                        .configure(eq.enabled, eq.preamp_db, eq.bands_db);
                }
                AudioCommand::SetDevice(name, mode) => {
                    current_device = name;
                    _current_mode = mode;
                    match open_output_stream(
                        current_device.as_deref(),
                        Arc::clone(&shared),
                        &events_tx,
                    ) {
                        Ok(new_state) => {
                            let active_name = new_state.3.clone();
                            let new_sr = new_state.2;
                            stream_state = Some(new_state);
                            if let Some(dec) = &decoder {
                                resampler = Some(StereoResampler::new(dec.info().sample_rate, new_sr));
                            }
                            let _ = events_tx.send(EngineEvent::DeviceChanged(active_name));
                        }
                        Err(err) => {
                            let _ = events_tx.send(EngineEvent::PlaybackError(err.to_string()));
                        }
                    }
                }
                AudioCommand::SetFfmpegPath(path) => {
                    ffmpeg_path = path;
                }
                AudioCommand::Shutdown => {
                    shared.playing.store(false, Ordering::Relaxed);
                    shared.output_active.store(false, Ordering::Relaxed);
                    return;
                }
            }
        }

        // Atomic swap to pre-opened pending decoder ONLY after callback confirms gain == 0.0.
        if shared.switch_ready.swap(false, Ordering::AcqRel) {
            if let Some(next) = pending_switch.take() {
                let info = next.decoder.info().clone();
                let cur_sr = shared.output_sample_rate.load(Ordering::Relaxed);
                let switch_fade_enabled = shared.fade_on_track_switch.load(Ordering::Relaxed);
                let fade_ms = shared.fade_duration_ms.load(Ordering::Relaxed);

                pending.clear();
                pending_offset = 0;
                eof_sent = false;
                shared.dsp.lock().set_replay_gain_db(next.replay_gain_db);
                shared.dsp.lock().reset();
                shared
                    .position_frames
                    .store((next.start_secs.max(0.0) * cur_sr as f64) as u64, Ordering::Relaxed);
                resampler = Some(StereoResampler::new(info.sample_rate, cur_sr));
                decoder = Some(next.decoder);
                // Safe to drain stale old-track samples now because gain is confirmed 0.0.
                shared.flush_ringbuf.store(true, Ordering::Release);

                if next.autoplay {
                    shared
                        .fade
                        .lock()
                        .begin_switch_fade_in(cur_sr, fade_ms, switch_fade_enabled);
                } else {
                    shared.fade.lock().snap_stopped();
                }
                shared.playing.store(next.autoplay, Ordering::Relaxed);
                shared.output_active.store(next.autoplay, Ordering::Release);

                let _ = events_tx.send(EngineEvent::TrackLoaded {
                    path: next.path,
                    sample_rate: info.sample_rate,
                    bit_depth: info.bit_depth,
                    duration_secs: info.duration_secs,
                    codec_label: info.codec_label,
                });
            }
        }

        // Feed the lock-free ring buffer while audio output is active (including fade-out tails).
        if shared.output_active.load(Ordering::Relaxed) {
            if let (Some((_, prod, _, _)), Some(dec)) = (&mut stream_state, &mut decoder) {
                if pending_offset < pending.len() {
                    let written = push_samples(prod, &pending[pending_offset..]);
                    pending_offset += written;
                    if pending_offset >= pending.len() {
                        pending.clear();
                        pending_offset = 0;
                    }
                } else {
                    match dec.next_stereo_chunk(&mut raw_chunk) {
                        Ok(Some(_)) => {
                            if let Some(rs) = &mut resampler {
                                rs.process_interleaved(&raw_chunk, &mut resampled_chunk);
                                let written = push_samples(prod, &resampled_chunk);
                                if written < resampled_chunk.len() {
                                    pending.clear();
                                    pending.extend_from_slice(&resampled_chunk[written..]);
                                    pending_offset = 0;
                                }
                            } else {
                                let written = push_samples(prod, &raw_chunk);
                                if written < raw_chunk.len() {
                                    pending.clear();
                                    pending.extend_from_slice(&raw_chunk[written..]);
                                    pending_offset = 0;
                                }
                            }
                        }
                        Ok(None) => {
                            if !eof_sent {
                                eof_sent = true;
                                let _ = events_tx.send(EngineEvent::TrackEnded);
                            }
                            thread::sleep(Duration::from_millis(12));
                        }
                        Err(err) => {
                            let _ = events_tx.send(EngineEvent::PlaybackError(err.to_string()));
                            eof_sent = true;
                            let _ = events_tx.send(EngineEvent::TrackEnded);
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(4));
        } else {
            thread::sleep(Duration::from_millis(20));
        }
    }
}
