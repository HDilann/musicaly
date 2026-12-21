use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::audio::formats::{locate_ffmpeg, sniff_format, DetectedFormat};
use crate::error::{MusicalyError, Result};

#[derive(Debug, Clone)]
pub struct DecodedStreamInfo {
    pub sample_rate: u32,
    pub channels: usize,
    pub duration_secs: f64,
    pub bit_depth: Option<u32>,
    pub codec_label: String,
    pub used_fallback: bool,
}

pub enum AudioDecoder {
    Symphonia(SymphoniaDecoder),
    Ffmpeg(FfmpegDecoder),
}

impl AudioDecoder {
    pub fn open(path: &Path, ffmpeg_path: Option<&Path>) -> Result<Self> {
        match SymphoniaDecoder::open(path) {
            Ok(dec) => Ok(AudioDecoder::Symphonia(dec)),
            Err(symph_err) => {
                if let Some(ffmpeg) = locate_ffmpeg(ffmpeg_path) {
                    tracing::info!(
                        "Symphonia could not open '{}' ({symph_err}); trying optional ffmpeg fallback",
                        path.display()
                    );
                    Ok(AudioDecoder::Ffmpeg(FfmpegDecoder::open(path, &ffmpeg)?))
                } else {
                    Err(symph_err)
                }
            }
        }
    }

    pub fn info(&self) -> &DecodedStreamInfo {
        match self {
            AudioDecoder::Symphonia(d) => &d.info,
            AudioDecoder::Ffmpeg(d) => &d.info,
        }
    }

    /// Decode the next chunk into interleaved stereo `f32` samples.
    /// Returns `Ok(None)` at EOF.
    pub fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<Option<usize>> {
        match self {
            AudioDecoder::Symphonia(d) => d.next_stereo_chunk(out),
            AudioDecoder::Ffmpeg(d) => d.next_stereo_chunk(out),
        }
    }

    pub fn seek(&mut self, secs: f64) -> Result<()> {
        match self {
            AudioDecoder::Symphonia(d) => d.seek(secs),
            AudioDecoder::Ffmpeg(d) => d.seek(secs),
        }
    }
}

pub struct SymphoniaDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    sample_buf: Option<SampleBuffer<f32>>,
    pub info: DecodedStreamInfo,
}

impl SymphoniaDecoder {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|e| MusicalyError::Decode {
            path: path.to_path_buf(),
            reason: format!("open failed: {e}"),
        })?;

        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        } else {
            let detected = sniff_format(path);
            let hint_ext = match detected {
                DetectedFormat::Flac => Some("flac"),
                DetectedFormat::Wav => Some("wav"),
                DetectedFormat::Aiff => Some("aiff"),
                DetectedFormat::Mp3 => Some("mp3"),
                DetectedFormat::Ogg => Some("ogg"),
                DetectedFormat::AlacOrMp4 => Some("m4a"),
                DetectedFormat::Caf => Some("caf"),
                DetectedFormat::MkvOrWebm => Some("mka"),
                _ => None,
            };
            if let Some(e) = hint_ext {
                hint.with_extension(e);
            }
        }

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| MusicalyError::Decode {
                path: path.to_path_buf(),
                reason: format!("probe failed: {e}"),
            })?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| MusicalyError::Decode {
                path: path.to_path_buf(),
                reason: "no supported audio track found".into(),
            })?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();
        let sample_rate = codec_params.sample_rate.unwrap_or(44100);
        let channels = codec_params.channels.map(|c| c.count()).unwrap_or(2);
        let bit_depth = codec_params.bits_per_sample;

        let duration_secs = match (codec_params.n_frames, codec_params.time_base) {
            (Some(frames), Some(tb)) => {
                let t = tb.calc_time(frames);
                t.seconds as f64 + t.frac
            }
            (Some(frames), None) => frames as f64 / sample_rate.max(1) as f64,
            _ => 0.0,
        };

        let codec_label = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or_else(|| "AUDIO".into());

        let decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| MusicalyError::Decode {
                path: path.to_path_buf(),
                reason: format!("decoder init failed: {e}"),
            })?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_buf: None,
            info: DecodedStreamInfo {
                sample_rate,
                channels,
                duration_secs,
                bit_depth,
                codec_label,
                used_fallback: false,
            },
        })
    }

    pub fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<Option<usize>> {
        out.clear();
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(ref err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(MusicalyError::Decode {
                        path: PathBuf::new(),
                        reason: err.to_string(),
                    });
                }
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let decoded = match self.decoder.decode(&packet) {
                Ok(d) => d,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(err) => {
                    return Err(MusicalyError::Decode {
                        path: PathBuf::new(),
                        reason: err.to_string(),
                    });
                }
            };

            let spec = *decoded.spec();
            let duration = decoded.capacity() as u64;
            let buf = self
                .sample_buf
                .get_or_insert_with(|| SampleBuffer::<f32>::new(duration, spec));
            buf.copy_interleaved_ref(decoded);

            let samples = buf.samples();
            let ch = spec.channels.count().max(1);
            if ch == 1 {
                out.reserve(samples.len() * 2);
                for &s in samples {
                    out.push(s);
                    out.push(s);
                }
            } else if ch == 2 {
                out.extend_from_slice(samples);
            } else {
                out.reserve((samples.len() / ch) * 2);
                for frame in samples.chunks_exact(ch) {
                    out.push(frame[0]);
                    out.push(frame[1]);
                }
            }

            return Ok(Some(out.len()));
        }
    }

    pub fn seek(&mut self, secs: f64) -> Result<()> {
        let clamped = secs.max(0.0);
        let time = Time::new(clamped.trunc() as u64, clamped.fract());
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| MusicalyError::Decode {
                path: PathBuf::new(),
                reason: format!("seek failed: {e}"),
            })?;
        self.decoder.reset();
        Ok(())
    }
}

/// Optional fallback decoder piping stereo 48 kHz f32le PCM from user-installed `ffmpeg.exe`.
pub struct FfmpegDecoder {
    path: PathBuf,
    ffmpeg_exe: PathBuf,
    child: Child,
    stdout: ChildStdout,
    pub info: DecodedStreamInfo,
}

impl FfmpegDecoder {
    pub fn open(path: &Path, ffmpeg_exe: &Path) -> Result<Self> {
        let (child, stdout) = spawn_ffmpeg(ffmpeg_exe, path, 0.0)?;
        let codec_label = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or_else(|| "AUDIO".into());

        Ok(Self {
            path: path.to_path_buf(),
            ffmpeg_exe: ffmpeg_exe.to_path_buf(),
            child,
            stdout,
            info: DecodedStreamInfo {
                sample_rate: 48000,
                channels: 2,
                duration_secs: 0.0,
                bit_depth: Some(32),
                codec_label,
                used_fallback: true,
            },
        })
    }

    pub fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<Option<usize>> {
        out.clear();
        let mut raw = [0u8; 4096 * 4];
        match self.stdout.read(&mut raw) {
            Ok(0) => Ok(None),
            Ok(n) => {
                let usable = n - (n % 8);
                out.reserve(usable / 4);
                for bytes in raw[..usable].chunks_exact(4) {
                    out.push(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
                }
                Ok(Some(out.len()))
            }
            Err(e) => Err(MusicalyError::Decode {
                path: self.path.clone(),
                reason: format!("ffmpeg read failed: {e}"),
            }),
        }
    }

    pub fn seek(&mut self, secs: f64) -> Result<()> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let (child, stdout) = spawn_ffmpeg(&self.ffmpeg_exe, &self.path, secs.max(0.0))?;
        self.child = child;
        self.stdout = stdout;
        Ok(())
    }
}

impl Drop for FfmpegDecoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spawn_ffmpeg(ffmpeg_exe: &Path, path: &Path, start_secs: f64) -> Result<(Child, ChildStdout)> {
    let mut cmd = Command::new(ffmpeg_exe);
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if start_secs > 0.05 {
        cmd.args(["-ss", &format!("{start_secs:.3}")]);
    }
    cmd.arg("-i")
        .arg(path)
        .args([
            "-vn",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| MusicalyError::Decode {
        path: path.to_path_buf(),
        reason: format!("failed to spawn ffmpeg: {e}"),
    })?;
    let stdout = child.stdout.take().ok_or_else(|| MusicalyError::Decode {
        path: path.to_path_buf(),
        reason: "ffmpeg stdout unavailable".into(),
    })?;
    Ok((child, stdout))
}
