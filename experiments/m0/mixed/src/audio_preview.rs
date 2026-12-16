//! Read-only audio player and multi-track playlist via rodio.
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    thread,
    time::Duration,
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
) -> Result<rodio::Sink, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let source = rodio::Decoder::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let sink = rodio::Sink::try_new(handle).map_err(|e| e.to_string())?;
    sink.set_volume(volume);
    sink.append(source);
    Ok(sink)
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
            Ok(s) => Some(s),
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
                            Ok(s) => {
                                sink = Some(s);
                                if let Ok(mut g) = state.lock() {
                                    g.current = current;
                                    g.playing = true;
                                    g.error = None;
                                }
                            }
                            Err(err) => {
                                if let Ok(mut g) = state.lock() {
                                    g.current = current;
                                    g.playing = false;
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
                        if let Ok(s) = load_into_sink(path, &handle, volume) {
                            sink = Some(s);
                            if let Ok(mut g) = state.lock() {
                                g.playing = true;
                                g.error = None;
                            }
                        }
                    }
                }
                AudioCmd::Stop => {
                    drop(sink.take());
                    if let Ok(mut g) = state.lock() {
                        g.playing = false;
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
                        Ok(new_sink) => {
                            sink = Some(new_sink);
                            if let Ok(mut g) = state.lock() {
                                g.current = current;
                                g.playing = true;
                                g.error = None;
                            }
                        }
                        Err(err) => {
                            if let Ok(mut g) = state.lock() {
                                g.current = current;
                                g.playing = false;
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
