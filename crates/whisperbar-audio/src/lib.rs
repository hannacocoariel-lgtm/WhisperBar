//! Mikrofoneingabe für WhisperBar. Unter Windows werden ausschließlich reale
//! CPAL-Eingabedaten aufgezeichnet; es gibt keine synthetische Audioquelle.

use std::fmt;
use std::io::Write;
use std::path::Path;

pub const ASR_SAMPLE_RATE: u32 = 16_000;
pub const WAVEFORM_BARS: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    UnsupportedPlatform,
    NoInputDevice,
    NoSupportedFormat,
    Backend(String),
    EmptyRecording,
}

impl fmt::Display for AudioError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPlatform => {
                formatter.write_str("Mikrofonaufnahme ist nur für Windows implementiert.")
            }
            Self::NoInputDevice => formatter.write_str("Kein Mikrofoneingabegerät gefunden."),
            Self::NoSupportedFormat => {
                formatter.write_str("Das Mikrofon bietet kein unterstütztes PCM-Eingabeformat an.")
            }
            Self::Backend(message) => write!(formatter, "Mikrofonfehler: {message}"),
            Self::EmptyRecording => formatter.write_str("Die Aufnahme enthält keine Audiodaten."),
        }
    }
}

impl std::error::Error for AudioError {}

pub struct AudioRecording {
    samples_16khz_mono: Vec<f32>,
}

impl AudioRecording {
    pub fn samples(&self) -> &[f32] {
        &self.samples_16khz_mono
    }

    pub fn sample_rate(&self) -> u32 {
        ASR_SAMPLE_RATE
    }

    pub fn duration_seconds(&self) -> f64 {
        self.samples_16khz_mono.len() as f64 / f64::from(ASR_SAMPLE_RATE)
    }

    /// Schreibt eine unkomprimierte PCM-16-WAV-Sicherung für lokale Verarbeitung.
    pub fn write_wav(&self, path: &Path) -> Result<(), AudioError> {
        let data_length = self
            .samples_16khz_mono
            .len()
            .checked_mul(2)
            .and_then(|length| u32::try_from(length).ok())
            .ok_or_else(|| {
                AudioError::Backend("WAV-Aufnahme überschreitet das RIFF-Formatlimit".into())
            })?;
        let riff_length = data_length
            .checked_add(36)
            .ok_or_else(|| AudioError::Backend("WAV-Datei ist zu groß".into()))?;
        let mut file = std::fs::File::create(path).map_err(|error| {
            AudioError::Backend(format!(
                "WAV-Sicherung konnte nicht angelegt werden: {error}"
            ))
        })?;
        file.write_all(b"RIFF")
            .and_then(|()| file.write_all(&riff_length.to_le_bytes()))
            .and_then(|()| file.write_all(b"WAVEfmt "))
            .and_then(|()| file.write_all(&16u32.to_le_bytes()))
            .and_then(|()| file.write_all(&1u16.to_le_bytes()))
            .and_then(|()| file.write_all(&1u16.to_le_bytes()))
            .and_then(|()| file.write_all(&ASR_SAMPLE_RATE.to_le_bytes()))
            .and_then(|()| file.write_all(&(ASR_SAMPLE_RATE * 2).to_le_bytes()))
            .and_then(|()| file.write_all(&2u16.to_le_bytes()))
            .and_then(|()| file.write_all(&16u16.to_le_bytes()))
            .and_then(|()| file.write_all(b"data"))
            .and_then(|()| file.write_all(&data_length.to_le_bytes()))
            .map_err(|error| {
                AudioError::Backend(format!(
                    "WAV-Header konnte nicht geschrieben werden: {error}"
                ))
            })?;
        for sample in &self.samples_16khz_mono {
            let pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            file.write_all(&pcm.to_le_bytes()).map_err(|error| {
                AudioError::Backend(format!(
                    "WAV-Audiodaten konnten nicht geschrieben werden: {error}"
                ))
            })?;
        }
        file.flush().map_err(|error| {
            AudioError::Backend(format!(
                "WAV-Datei konnte nicht abgeschlossen werden: {error}"
            ))
        })
    }
}

pub struct AudioCapture {
    #[cfg(target_os = "windows")]
    inner: windows_capture::Capture,
}

impl AudioCapture {
    /// Startet einen echten Audio-Input-Stream. Windows öffnet das Standardgerät
    /// mit CPAL/WASAPI; falls das nicht gelingt, wird ein Fehler zurückgegeben.
    pub fn start() -> Result<Self, AudioError> {
        #[cfg(target_os = "windows")]
        {
            Ok(Self {
                inner: windows_capture::Capture::start()?,
            })
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err(AudioError::UnsupportedPlatform)
        }
    }

    /// Momentane, aus echten Mikrofonblöcken berechnete RMS-Hüllkurve.
    pub fn waveform(&self) -> [f32; WAVEFORM_BARS] {
        #[cfg(target_os = "windows")]
        {
            self.inner.waveform.snapshot()
        }
        #[cfg(not(target_os = "windows"))]
        {
            [0.0; WAVEFORM_BARS]
        }
    }

    /// Beendet den Stream und gibt auf 16 kHz resampelte Mono-Audiodaten zurück.
    pub fn stop(self) -> Result<AudioRecording, AudioError> {
        #[cfg(target_os = "windows")]
        {
            self.inner.stop()
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err(AudioError::UnsupportedPlatform)
        }
    }
}

#[cfg(target_os = "windows")]
mod windows_capture {
    use super::{ASR_SAMPLE_RATE, AudioError, AudioRecording, WAVEFORM_BARS, resample_mono};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Device, SampleFormat, Stream, StreamConfig};
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    pub(super) struct Capture {
        stream: Stream,
        native_samples: Arc<Mutex<Vec<f32>>>,
        sample_rate: u32,
        pub(super) waveform: Arc<Waveform>,
        callback_error: Arc<Mutex<Option<String>>>,
    }

    pub(super) struct Waveform {
        bars: [AtomicU32; WAVEFORM_BARS],
        written: AtomicUsize,
    }

    impl Waveform {
        fn new() -> Self {
            Self {
                bars: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
                written: AtomicUsize::new(0),
            }
        }

        fn push(&self, value: f32) {
            let index = self.written.fetch_add(1, Ordering::Relaxed);
            self.bars[index % WAVEFORM_BARS].store(value.to_bits(), Ordering::Relaxed);
        }

        pub(super) fn snapshot(&self) -> [f32; WAVEFORM_BARS] {
            let end = self.written.load(Ordering::Acquire);
            let count = end.min(WAVEFORM_BARS);
            let start = end.saturating_sub(count);
            let mut result = [0.0; WAVEFORM_BARS];
            for offset in 0..count {
                let source = (start + offset) % WAVEFORM_BARS;
                result[WAVEFORM_BARS - count + offset] =
                    f32::from_bits(self.bars[source].load(Ordering::Relaxed));
            }
            result
        }
    }

    impl Capture {
        pub(super) fn start() -> Result<Self, AudioError> {
            let host = cpal::default_host();
            let device = host
                .default_input_device()
                .ok_or(AudioError::NoInputDevice)?;
            let supported = device
                .supported_input_configs()
                .map_err(|error| AudioError::Backend(error.to_string()))?;
            let chosen = supported
                .filter(|config| config.channels() > 0)
                .filter(|config| {
                    matches!(
                        config.sample_format(),
                        SampleFormat::F32 | SampleFormat::I16 | SampleFormat::U16
                    )
                })
                .max_by_key(|config| {
                    (
                        config.sample_format() == SampleFormat::F32,
                        config.max_sample_rate().0,
                    )
                })
                .ok_or(AudioError::NoSupportedFormat)?;
            let sample_format = chosen.sample_format();
            let sample_rate = chosen.max_sample_rate().0;
            let config: StreamConfig = chosen.with_max_sample_rate().config();
            let channels = usize::from(config.channels);
            let native_samples = Arc::new(Mutex::new(Vec::new()));
            let waveform = Arc::new(Waveform::new());
            let callback_error = Arc::new(Mutex::new(None));
            let stream = build_stream(
                &device,
                &config,
                channels,
                sample_format,
                Arc::clone(&native_samples),
                Arc::clone(&waveform),
                Arc::clone(&callback_error),
            )?;
            stream
                .play()
                .map_err(|error| AudioError::Backend(error.to_string()))?;
            Ok(Self {
                stream,
                native_samples,
                sample_rate,
                waveform,
                callback_error,
            })
        }

        pub(super) fn stop(self) -> Result<AudioRecording, AudioError> {
            let Self {
                stream,
                native_samples,
                sample_rate,
                callback_error,
                ..
            } = self;
            drop(stream);
            if let Some(message) = callback_error
                .lock()
                .map_err(|_| AudioError::Backend("Audio-Fehlerstatus nicht verfügbar".into()))?
                .take()
            {
                return Err(AudioError::Backend(message));
            }
            let native = std::mem::take(
                &mut *native_samples
                    .lock()
                    .map_err(|_| AudioError::Backend("Audio-Puffer nicht verfügbar".into()))?,
            );
            if native.is_empty() {
                return Err(AudioError::EmptyRecording);
            }
            Ok(AudioRecording {
                samples_16khz_mono: resample_mono(&native, sample_rate, ASR_SAMPLE_RATE),
            })
        }
    }

    trait ToF32: Copy + Send + 'static {
        fn to_f32(self) -> f32;
    }

    impl ToF32 for f32 {
        fn to_f32(self) -> f32 {
            self
        }
    }
    impl ToF32 for i16 {
        fn to_f32(self) -> f32 {
            f32::from(self) / 32768.0
        }
    }
    impl ToF32 for u16 {
        fn to_f32(self) -> f32 {
            (f32::from(self) - 32768.0) / 32768.0
        }
    }

    fn build_stream_typed<T: cpal::SizedSample + ToF32>(
        device: &Device,
        config: &StreamConfig,
        channels: usize,
        sample_format: SampleFormat,
        samples: Arc<Mutex<Vec<f32>>>,
        waveform: Arc<Waveform>,
        callback_error: Arc<Mutex<Option<String>>>,
    ) -> Result<Stream, AudioError> {
        if sample_format != T::FORMAT {
            return Err(AudioError::NoSupportedFormat);
        }
        let mut envelope = 0.0f32;
        let mut gain = 12.0f32;
        let stream = device
            .build_input_stream(
                config,
                move |data: &[T], _| {
                    if channels == 0 {
                        return;
                    }
                    let mono: Vec<f32> = data
                        .chunks_exact(channels)
                        .map(|frame| {
                            frame.iter().map(|sample| sample.to_f32()).sum::<f32>()
                                / channels as f32
                        })
                        .collect();
                    if mono.is_empty() {
                        return;
                    }
                    let mean_square =
                        mono.iter().map(|sample| sample * sample).sum::<f32>() / mono.len() as f32;
                    let rms = mean_square.sqrt();
                    if rms > 0.000_01 {
                        let target_gain = (0.22 / rms).clamp(2.0, 100.0);
                        gain += (target_gain - gain) * 0.015;
                    }
                    let target = (rms * gain).clamp(0.0, 1.0);
                    envelope = if target > envelope {
                        target
                    } else {
                        envelope * 0.90
                    };
                    waveform.push(envelope);
                    if let Ok(mut output) = samples.lock() {
                        output.extend(mono);
                    }
                },
                move |error| {
                    if let Ok(mut stored) = callback_error.lock() {
                        *stored = Some(error.to_string());
                    }
                },
                None,
            )
            .map_err(|error| AudioError::Backend(error.to_string()))?;
        Ok(stream)
    }

    fn build_stream(
        device: &Device,
        config: &StreamConfig,
        channels: usize,
        sample_format: SampleFormat,
        samples: Arc<Mutex<Vec<f32>>>,
        waveform: Arc<Waveform>,
        callback_error: Arc<Mutex<Option<String>>>,
    ) -> Result<Stream, AudioError> {
        match sample_format {
            SampleFormat::F32 => build_stream_typed::<f32>(
                device,
                config,
                channels,
                sample_format,
                samples,
                waveform,
                callback_error,
            ),
            SampleFormat::I16 => build_stream_typed::<i16>(
                device,
                config,
                channels,
                sample_format,
                samples,
                waveform,
                callback_error,
            ),
            SampleFormat::U16 => build_stream_typed::<u16>(
                device,
                config,
                channels,
                sample_format,
                samples,
                waveform,
                callback_error,
            ),
            _ => Err(AudioError::NoSupportedFormat),
        }
    }
}

/// Resampelt interleaved bereits zu Mono zusammengeführte Float-Samples mit
/// linearer Interpolation. Der Aufrufer liefert die tatsächliche Eingaberate.
pub fn resample_mono(input: &[f32], source_rate: u32, target_rate: u32) -> Vec<f32> {
    if input.is_empty() || source_rate == 0 || target_rate == 0 {
        return Vec::new();
    }
    if source_rate == target_rate {
        return input.to_vec();
    }
    let output_len =
        ((input.len() as u128 * u128::from(target_rate)) / u128::from(source_rate)) as usize;
    let mut output = Vec::with_capacity(output_len);
    for index in 0..output_len {
        let source_position = index as f64 * f64::from(source_rate) / f64::from(target_rate);
        let left = (source_position.floor() as usize).min(input.len() - 1);
        let right = (left + 1).min(input.len() - 1);
        let fraction = (source_position - left as f64) as f32;
        output.push(input[left] + (input[right] - input[left]) * fraction);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_one_second_from_48khz_to_16khz() {
        let source = vec![0.25; 48_000];
        let output = resample_mono(&source, 48_000, ASR_SAMPLE_RATE);
        assert_eq!(output.len(), 16_000);
        assert!(
            output
                .iter()
                .all(|sample| (*sample - 0.25).abs() < f32::EPSILON)
        );
    }

    #[test]
    fn preserves_sample_values_when_rates_match() {
        let source = [0.0, -0.5, 0.25, 1.0];
        assert_eq!(resample_mono(&source, 16_000, 16_000), source);
    }

    #[test]
    fn empty_or_invalid_rate_input_produces_no_samples() {
        assert!(resample_mono(&[], 48_000, 16_000).is_empty());
        assert!(resample_mono(&[1.0], 0, 16_000).is_empty());
    }
}
