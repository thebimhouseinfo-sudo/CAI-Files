//! Read-only audio & video player via rodio + Windows Media Foundation.
use eframe::egui;
use std::{
    fs::File,
    io::{BufReader, Cursor},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};

pub(super) fn accepts(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac"
            )
        })
}

pub(super) fn accepts_video(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv"
            )
        })
}

#[derive(Clone)]
pub(super) struct AudioState {
    pub current: usize,
    pub playing: bool,
    pub loop_playlist: bool,
    pub volume: f32,
    pub elapsed_secs: f32,
    pub duration_secs: Option<f32>,
    pub error: Option<String>,
}

enum AudioCmd {
    PlayIndex(usize),
    TogglePause,
    Stop,
    SetVolume(f32),
    SetLoop(bool),
    AppendTracks(Vec<PathBuf>),
    Shutdown,
}

pub(super) struct AudioSession {
    pub tracks: Vec<PathBuf>,
    pub state: Arc<Mutex<AudioState>>,
    tx: Sender<AudioCmd>,
}

impl AudioSession {
    pub fn new(tracks: Vec<PathBuf>) -> Self {
        let state = Arc::new(Mutex::new(AudioState {
            current: 0,
            playing: true,
            loop_playlist: false,
            volume: 0.85,
            elapsed_secs: 0.0,
            duration_secs: None,
            error: None,
        }));
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let worker_state = Arc::clone(&state);
        let worker_tracks = tracks.clone();
        let _ = thread::Builder::new()
            .name("cai-audio-player".into())
            .spawn(move || audio_worker(worker_tracks, worker_state, rx));
        Self { tracks, state, tx }
    }

    pub fn play_index(&self, index: usize) {
        let _ = self.tx.send(AudioCmd::PlayIndex(index));
    }

    pub fn toggle_pause(&self) {
        let _ = self.tx.send(AudioCmd::TogglePause);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCmd::Stop);
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(AudioCmd::SetVolume(volume.clamp(0.0, 1.5)));
    }

    pub fn set_loop(&self, loop_playlist: bool) {
        let _ = self.tx.send(AudioCmd::SetLoop(loop_playlist));
    }

    pub fn append_tracks(&mut self, new_tracks: Vec<PathBuf>) {
        if new_tracks.is_empty() {
            return;
        }
        self.tracks.extend(new_tracks.clone());
        let _ = self.tx.send(AudioCmd::AppendTracks(new_tracks));
    }

    pub fn snapshot(&self) -> AudioState {
        self.state.lock().map(|g| g.clone()).unwrap_or(AudioState {
            current: 0,
            playing: false,
            loop_playlist: false,
            volume: 0.85,
            elapsed_secs: 0.0,
            duration_secs: None,
            error: None,
        })
    }
}

impl Drop for AudioSession {
    fn drop(&mut self) {
        let _ = self.tx.send(AudioCmd::Shutdown);
    }
}

fn load_into_sink(
    path: &Path,
    handle: &rodio::OutputStreamHandle,
    volume: f32,
) -> Result<(rodio::Sink, Option<f32>), String> {
    use rodio::Source;
    let meta_len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let rodio_res: Result<(rodio::Sink, Option<f32>), String> =
        if meta_len > 0 && meta_len <= 128 * 1024 * 1024 {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                rodio::Decoder::new(Cursor::new(bytes))
            }));
            match attempt {
                Ok(Ok(source)) => {
                    let dur = source.total_duration().map(|d| d.as_secs_f32());
                    let sink = rodio::Sink::try_new(handle).map_err(|e| e.to_string())?;
                    sink.set_volume(volume);
                    sink.append(source);
                    Ok((sink, dur))
                }
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err("Audio decoder panicked".into()),
            }
        } else {
            let file = File::open(path).map_err(|e| e.to_string())?;
            let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                rodio::Decoder::new(BufReader::new(file))
            }));
            match attempt {
                Ok(Ok(source)) => {
                    let dur = source.total_duration().map(|d| d.as_secs_f32());
                    let sink = rodio::Sink::try_new(handle).map_err(|e| e.to_string())?;
                    sink.set_volume(volume);
                    sink.append(source);
                    Ok((sink, dur))
                }
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err("Audio decoder panicked".into()),
            }
        };
    if rodio_res.is_ok() {
        return rodio_res;
    }
    #[cfg(windows)]
    {
        if let Ok(samples) = decode_audio_mf(path) {
            let dur = Some(samples.len() as f32 / (44100.0 * 2.0));
            let sink = rodio::Sink::try_new(handle).map_err(|e| e.to_string())?;
            sink.set_volume(volume);
            sink.append(rodio::buffer::SamplesBuffer::new(2, 44100, samples));
            return Ok((sink, dur));
        }
    }
    rodio_res
}

#[cfg(windows)]
fn decode_audio_mf(path: &Path) -> Result<Vec<i16>, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use windows::core::PCWSTR;

    unsafe {
        let com_init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let mf_ok = MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok();
        let res = (|| -> Result<Vec<i16>, String> {
            if !mf_ok {
                return Err("MFStartup failed".into());
            }
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let reader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), None)
                .map_err(|e| e.to_string())?;
            let mt = MFCreateMediaType().map_err(|e| e.to_string())?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                .map_err(|e| e.to_string())?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)
                .map_err(|e| e.to_string())?;
            mt.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)
                .map_err(|e| e.to_string())?;
            mt.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)
                .map_err(|e| e.to_string())?;
            mt.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 44100)
                .map_err(|e| e.to_string())?;
            reader
                .SetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, None, &mt)
                .map_err(|e| e.to_string())?;

            let mut out = Vec::<i16>::new();
            let max_samples = 44100 * 2 * 600; // cap at 10 minutes in-memory
            loop {
                let mut stream_idx = 0_u32;
                let mut flags = 0_u32;
                let mut ts = 0_i64;
                let mut sample: Option<IMFSample> = None;
                reader
                    .ReadSample(
                        MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
                        0,
                        Some(&mut stream_idx),
                        Some(&mut flags),
                        Some(&mut ts),
                        Some(&mut sample),
                    )
                    .map_err(|e| e.to_string())?;
                if (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    break;
                }
                let Some(s) = sample else {
                    continue;
                };
                let buf = s.ConvertToContiguousBuffer().map_err(|e| e.to_string())?;
                let mut ptr: *mut u8 = std::ptr::null_mut();
                let mut len = 0_u32;
                buf.Lock(&mut ptr, None, Some(&mut len))
                    .map_err(|e| e.to_string())?;
                let slice = std::slice::from_raw_parts(ptr, len as usize);
                for chunk in slice.chunks_exact(2) {
                    out.push(i16::from_le_bytes([chunk[0], chunk[1]]));
                }
                let _ = buf.Unlock();
                if out.len() >= max_samples {
                    break;
                }
            }
            if out.is_empty() {
                return Err("No audio samples decoded".into());
            }
            Ok(out)
        })();
        if mf_ok {
            let _ = MFShutdown();
        }
        if com_init {
            CoUninitialize();
        }
        res
    }
}

#[derive(Clone)]
pub(super) struct VideoState {
    pub frame: Option<Arc<egui::ColorImage>>,
    pub frame_seq: u64,
    pub playing: bool,
    pub position_secs: f64,
    pub duration_secs: Option<f64>,
    pub volume: f32,
    pub error: Option<String>,
}

enum VideoCmd {
    TogglePause,
    Stop,
    Restart,
    SetVolume(f32),
    Shutdown,
}

pub(super) struct VideoSession {
    pub path: PathBuf,
    pub state: Arc<Mutex<VideoState>>,
    tx: Sender<VideoCmd>,
    pub texture: Option<egui::TextureHandle>,
    pub last_seq: u64,
}

impl VideoSession {
    pub fn new(path: PathBuf) -> Self {
        let state = Arc::new(Mutex::new(VideoState {
            frame: None,
            frame_seq: 0,
            playing: true,
            position_secs: 0.0,
            duration_secs: None,
            volume: 0.85,
            error: None,
        }));
        let (tx, rx) = mpsc::channel::<VideoCmd>();
        let worker_state = Arc::clone(&state);
        let worker_path = path.clone();
        let _ = thread::Builder::new()
            .name("cai-video-player".into())
            .spawn(move || video_worker(worker_path, worker_state, rx));
        Self {
            path,
            state,
            tx,
            texture: None,
            last_seq: 0,
        }
    }

    pub fn toggle_pause(&self) {
        let _ = self.tx.send(VideoCmd::TogglePause);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(VideoCmd::Stop);
    }

    pub fn restart(&self) {
        let _ = self.tx.send(VideoCmd::Restart);
    }

    pub fn set_volume(&self, vol: f32) {
        let _ = self.tx.send(VideoCmd::SetVolume(vol.clamp(0.0, 1.5)));
    }

    pub fn snapshot(&self) -> VideoState {
        self.state.lock().map(|g| g.clone()).unwrap_or(VideoState {
            frame: None,
            frame_seq: 0,
            playing: false,
            position_secs: 0.0,
            duration_secs: None,
            volume: 0.85,
            error: None,
        })
    }
}

impl Drop for VideoSession {
    fn drop(&mut self) {
        let _ = self.tx.send(VideoCmd::Shutdown);
    }
}

#[cfg(not(windows))]
fn video_worker(_path: PathBuf, state: Arc<Mutex<VideoState>>, rx: mpsc::Receiver<VideoCmd>) {
    if let Ok(mut g) = state.lock() {
        g.playing = false;
        g.error = Some("Built-in video decoding is only available on Windows.".into());
    }
    while let Ok(cmd) = rx.recv() {
        if matches!(cmd, VideoCmd::Shutdown) {
            break;
        }
    }
}

#[cfg(windows)]
fn video_worker(path: PathBuf, state: Arc<Mutex<VideoState>>, rx: mpsc::Receiver<VideoCmd>) {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use windows::core::PCWSTR;

    unsafe {
        let com_init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let mf_ok = MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok();
        let open_reader = || -> Result<(IMFSourceReader, usize, usize), String> {
            if !mf_ok {
                return Err("Media Foundation initialization failed".into());
            }
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 1).map_err(|e| e.to_string())?;
            if let Some(a) = &attrs {
                let _ = a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
            }
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let reader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), attrs.as_ref())
                .map_err(|e| e.to_string())?;
            let mt = MFCreateMediaType().map_err(|e| e.to_string())?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|e| e.to_string())?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                .map_err(|e| e.to_string())?;
            reader
                .SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &mt)
                .map_err(|e| e.to_string())?;
            let cur_mt = reader
                .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
                .map_err(|e| e.to_string())?;
            let packed = cur_mt
                .GetUINT64(&MF_MT_FRAME_SIZE)
                .map_err(|e| e.to_string())?;
            let w = (packed >> 32) as usize;
            let h = (packed & 0xFFFF_FFFF) as usize;
            if w == 0 || h == 0 {
                return Err("Invalid video dimensions".into());
            }
            Ok((reader, w, h))
        };

        let mut volume = 0.85_f32;
        let mut reader_pair = match open_reader() {
            Ok((r, w, h)) => {
                let dur = r
                    .GetPresentationAttribute(
                        MF_SOURCE_READER_MEDIASOURCE.0 as u32,
                        &MF_PD_DURATION,
                    )
                    .ok()
                    .and_then(|pv| u64::try_from(&pv).ok())
                    .map(|ns100| ns100 as f64 / 10_000_000.0);
                if let Ok(mut g) = state.lock() {
                    g.duration_secs = dur;
                }
                Some((r, w, h))
            }
            Err(err) => {
                if let Ok(mut g) = state.lock() {
                    g.playing = false;
                    g.error = Some(err);
                }
                None
            }
        };

        // Also play audio track in background if available.
        let audio_handle = rodio::OutputStream::try_default().ok();
        let mut audio_sink: Option<rodio::Sink> = if let Some((_, handle)) = &audio_handle {
            decode_audio_mf(&path).ok().and_then(|samples| {
                let s = rodio::Sink::try_new(handle).ok()?;
                s.set_volume(volume);
                s.append(rodio::buffer::SamplesBuffer::new(2, 44100, samples));
                Some(s)
            })
        } else {
            None
        };

        let mut playing = reader_pair.is_some();
        let mut start_instant = Instant::now();
        let mut base_ts_secs = 0.0_f64;

        loop {
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    VideoCmd::Shutdown => {
                        drop(audio_sink.take());
                        if mf_ok {
                            let _ = MFShutdown();
                        }
                        if com_init {
                            CoUninitialize();
                        }
                        return;
                    }
                    VideoCmd::SetVolume(v) => {
                        volume = v;
                        if let Some(s) = &audio_sink {
                            s.set_volume(volume);
                        }
                        if let Ok(mut g) = state.lock() {
                            g.volume = volume;
                        }
                    }
                    VideoCmd::Stop => {
                        playing = false;
                        base_ts_secs = 0.0;
                        drop(audio_sink.take());
                        reader_pair = open_reader().ok();
                        if let Ok(mut g) = state.lock() {
                            g.playing = false;
                            g.position_secs = 0.0;
                        }
                    }
                    VideoCmd::TogglePause => {
                        playing = !playing;
                        if playing && audio_sink.is_none() {
                            if let Some((_, handle)) = &audio_handle {
                                audio_sink = decode_audio_mf(&path).ok().and_then(|samples| {
                                    let s = rodio::Sink::try_new(handle).ok()?;
                                    s.set_volume(volume);
                                    s.append(rodio::buffer::SamplesBuffer::new(2, 44100, samples));
                                    Some(s)
                                });
                            }
                        } else if let Some(s) = &audio_sink {
                            if playing {
                                s.play();
                            } else {
                                s.pause();
                            }
                        }
                        if playing {
                            start_instant = Instant::now();
                        } else if let Ok(g) = state.lock() {
                            base_ts_secs = g.position_secs;
                        }
                        if let Ok(mut g) = state.lock() {
                            g.playing = playing;
                        }
                    }
                    VideoCmd::Restart => {
                        reader_pair = open_reader().ok();
                        playing = reader_pair.is_some();
                        base_ts_secs = 0.0;
                        start_instant = Instant::now();
                        if let Some((_, handle)) = &audio_handle {
                            drop(audio_sink.take());
                            audio_sink = decode_audio_mf(&path).ok().and_then(|samples| {
                                let s = rodio::Sink::try_new(handle).ok()?;
                                s.set_volume(volume);
                                s.append(rodio::buffer::SamplesBuffer::new(2, 44100, samples));
                                Some(s)
                            });
                        }
                        if let Ok(mut g) = state.lock() {
                            g.playing = playing;
                            g.position_secs = 0.0;
                        }
                    }
                }
            }

            if playing {
                if let Some((reader, w, h)) = &reader_pair {
                    let mut stream_idx = 0_u32;
                    let mut flags = 0_u32;
                    let mut ts = 0_i64;
                    let mut sample: Option<IMFSample> = None;
                    let hr = reader.ReadSample(
                        MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                        0,
                        Some(&mut stream_idx),
                        Some(&mut flags),
                        Some(&mut ts),
                        Some(&mut sample),
                    );
                    if hr.is_err() || (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                        playing = false;
                        if let Ok(mut g) = state.lock() {
                            g.playing = false;
                        }
                        continue;
                    }
                    if let Some(s) = sample {
                        let ts_secs = (ts as f64) / 10_000_000.0;
                        let target_elapsed = ts_secs - base_ts_secs;
                        let actual_elapsed = start_instant.elapsed().as_secs_f64();
                        if target_elapsed > actual_elapsed + 0.004 {
                            let wait = (target_elapsed - actual_elapsed).min(0.25);
                            thread::sleep(Duration::from_secs_f64(wait));
                        }
                        if let Ok(buf) = s.ConvertToContiguousBuffer() {
                            let mut ptr: *mut u8 = std::ptr::null_mut();
                            let mut len = 0_u32;
                            if buf.Lock(&mut ptr, None, Some(&mut len)).is_ok() {
                                let expected = w * h * 4;
                                if (len as usize) >= expected {
                                    let raw = std::slice::from_raw_parts(ptr, expected);
                                    let mut rgba = vec![0_u8; expected];
                                    for (dst, src) in
                                        rgba.chunks_exact_mut(4).zip(raw.chunks_exact(4))
                                    {
                                        dst[0] = src[2];
                                        dst[1] = src[1];
                                        dst[2] = src[0];
                                        dst[3] = 255;
                                    }
                                    let img = egui::ColorImage::from_rgba_unmultiplied(
                                        [*w, *h],
                                        &rgba,
                                    );
                                    if let Ok(mut g) = state.lock() {
                                        g.frame = Some(Arc::new(img));
                                        g.frame_seq = g.frame_seq.wrapping_add(1);
                                        g.position_secs = ts_secs;
                                    }
                                }
                                let _ = buf.Unlock();
                            }
                        }
                        continue;
                    }
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn audio_worker(
    mut tracks: Vec<PathBuf>,
    state: Arc<Mutex<AudioState>>,
    rx: mpsc::Receiver<AudioCmd>,
) {
    let Ok((_stream, handle)) = rodio::OutputStream::try_default() else {
        if let Ok(mut guard) = state.lock() {
            guard.playing = false;
            guard.error = Some("No audio output device available.".into());
        }
        return;
    };
    let mut current = 0_usize;
    let mut volume = 0.85_f32;
    let mut loop_playlist = false;
    let mut sink: Option<rodio::Sink> = if let Some(first) = tracks.first() {
        match load_into_sink(first, &handle, volume) {
            Ok((s, dur)) => {
                if let Ok(mut guard) = state.lock() {
                    guard.duration_secs = dur;
                    guard.elapsed_secs = 0.0;
                }
                Some(s)
            }
            Err(err) => {
                if let Ok(mut guard) = state.lock() {
                    guard.playing = false;
                    guard.error = Some(err);
                }
                None
            }
        }
    } else {
        None
    };

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                AudioCmd::Shutdown => return,
                AudioCmd::PlayIndex(idx) => {
                    if idx < tracks.len() {
                        current = idx;
                        drop(sink.take());
                        match load_into_sink(&tracks[current], &handle, volume) {
                            Ok((s, dur)) => {
                                sink = Some(s);
                                if let Ok(mut g) = state.lock() {
                                    g.current = current;
                                    g.playing = true;
                                    g.elapsed_secs = 0.0;
                                    g.duration_secs = dur;
                                    g.error = None;
                                }
                            }
                            Err(err) => {
                                if let Ok(mut g) = state.lock() {
                                    g.current = current;
                                    g.playing = false;
                                    g.elapsed_secs = 0.0;
                                    g.duration_secs = None;
                                    g.error = Some(err);
                                }
                            }
                        }
                    }
                }
                AudioCmd::TogglePause => {
                    if let Some(s) = &sink {
                        if s.is_paused() {
                            s.play();
                            if let Ok(mut g) = state.lock() {
                                g.playing = true;
                            }
                        } else {
                            s.pause();
                            if let Ok(mut g) = state.lock() {
                                g.playing = false;
                            }
                        }
                    } else if let Some(path) = tracks.get(current) {
                        if let Ok((s, dur)) = load_into_sink(path, &handle, volume) {
                            sink = Some(s);
                            if let Ok(mut g) = state.lock() {
                                g.playing = true;
                                g.elapsed_secs = 0.0;
                                g.duration_secs = dur;
                                g.error = None;
                            }
                        }
                    }
                }
                AudioCmd::Stop => {
                    drop(sink.take());
                    if let Ok(mut g) = state.lock() {
                        g.playing = false;
                        g.elapsed_secs = 0.0;
                    }
                }
                AudioCmd::SetVolume(v) => {
                    volume = v;
                    if let Some(s) = &sink {
                        s.set_volume(volume);
                    }
                    if let Ok(mut g) = state.lock() {
                        g.volume = volume;
                    }
                }
                AudioCmd::SetLoop(l) => {
                    loop_playlist = l;
                    if let Ok(mut g) = state.lock() {
                        g.loop_playlist = loop_playlist;
                    }
                }
                AudioCmd::AppendTracks(extra) => {
                    tracks.extend(extra);
                }
            }
        }

        if let Some(s) = &sink {
            if let Ok(mut g) = state.lock() {
                g.elapsed_secs = s.get_pos().as_secs_f32();
            }
            if s.empty() {
                drop(sink.take());
                let next = if current + 1 < tracks.len() {
                    Some(current + 1)
                } else if loop_playlist && !tracks.is_empty() {
                    Some(0)
                } else {
                    None
                };
                if let Some(next_idx) = next {
                    current = next_idx;
                    match load_into_sink(&tracks[current], &handle, volume) {
                        Ok((new_sink, dur)) => {
                            sink = Some(new_sink);
                            if let Ok(mut g) = state.lock() {
                                g.current = current;
                                g.playing = true;
                                g.elapsed_secs = 0.0;
                                g.duration_secs = dur;
                                g.error = None;
                            }
                        }
                        Err(err) => {
                            if let Ok(mut g) = state.lock() {
                                g.current = current;
                                g.playing = false;
                                g.elapsed_secs = 0.0;
                                g.duration_secs = None;
                                g.error = Some(err);
                            }
                        }
                    }
                } else if let Ok(mut g) = state.lock() {
                    g.playing = false;
                }
            }
        }
        thread::sleep(Duration::from_millis(80));
    }
}
