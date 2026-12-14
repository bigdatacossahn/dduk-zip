//! Background worker threads, job planning, and headless Quick Action execution.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::archive::{self, JobError, Progress};
use crate::platform;
use crate::settings::{SaveLocation, Settings};

#[derive(Clone, Debug)]
pub enum Work {
    Compress { inputs: Vec<PathBuf>, out: PathBuf },
    Extract { archive: PathBuf, dest: PathBuf },
}

#[derive(Clone, Debug)]
pub enum State {
    Running,
    Done(PathBuf),
    NeedPassword { wrong: bool },
    Failed(String),
}

pub struct Job {
    pub work: Work,
    pub progress: Arc<Progress>,
    pub state: Arc<Mutex<State>>,
    pub password_input: String,
}

impl Job {
    pub fn file_name(&self) -> String {
        let p = match &self.work {
            Work::Compress { out, .. } => out,
            Work::Extract { archive, .. } => archive,
        };
        p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
    }

    pub fn is_compress(&self) -> bool {
        matches!(self.work, Work::Compress { .. })
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or(State::Running)
    }
}

/// Plans compression work items according to grouping and save-location settings.
pub fn plan_compress(inputs: &[PathBuf], s: &Settings, asked_dir: Option<&Path>) -> Vec<Work> {
    let groups: Vec<Vec<PathBuf>> = if s.separate_items {
        inputs.iter().map(|p| vec![p.clone()]).collect()
    } else {
        vec![inputs.to_vec()]
    };
    groups
        .into_iter()
        .filter(|g| !g.is_empty())
        .map(|group| {
            let dir = match (&s.save_location, asked_dir) {
                (SaveLocation::Folder(f), _) if f.is_dir() => f.clone(),
                (SaveLocation::AskEachTime, Some(d)) => d.to_path_buf(),
                _ => group[0].parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/tmp")),
            };
            let out = archive::unique_path(&dir, &archive::archive_base_name(&group), s.format.extension());
            Work::Compress { inputs: group, out }
        })
        .collect()
}

pub fn plan_extract(archives: &[PathBuf], s: &Settings, asked_dir: Option<&Path>) -> Vec<Work> {
    archives
        .iter()
        .map(|a| {
            let dest = match (&s.save_location, asked_dir) {
                (SaveLocation::Folder(f), _) if f.is_dir() => f.clone(),
                (SaveLocation::AskEachTime, Some(d)) => d.to_path_buf(),
                _ => a.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/tmp")),
            };
            Work::Extract { archive: a.clone(), dest }
        })
        .collect()
}

/// Executes a single job synchronously and runs configured post-actions.
pub fn run(work: &Work, s: &Settings, password: Option<&str>, progress: &Progress) -> Result<PathBuf, JobError> {
    match work {
        Work::Compress { inputs, out } => {
            archive::compress(inputs, out, s, password, progress)?;
            if s.trash_after_compress {
                for i in inputs {
                    let _ = platform::move_to_trash(i);
                }
            }
            if s.show_after_compress {
                platform::reveal_in_finder(out);
            }
            if s.play_sound {
                platform::play_done_sound();
            }
            Ok(out.clone())
        }
        Work::Extract { archive: a, dest } => {
            let made = archive::extract(a, dest, password, progress)?;
            if s.trash_after_extract {
                let _ = platform::move_to_trash(a);
            }
            if s.show_after_extract {
                platform::reveal_in_finder(&made);
            }
            if s.play_sound {
                platform::play_done_sound();
            }
            Ok(made)
        }
    }
}

/// Spawns a job on a worker thread and invokes `wake` upon completion.
pub fn spawn(work: Work, s: Settings, password: Option<String>, wake: impl Fn() + Send + 'static) -> Job {
    let progress = Arc::new(Progress::default());
    let state = Arc::new(Mutex::new(State::Running));
    let job = Job { work: work.clone(), progress: progress.clone(), state: state.clone(), password_input: String::new() };
    std::thread::spawn(move || {
        let result = run(&work, &s, password.as_deref(), &progress);
        let next = match result {
            Ok(p) => State::Done(p),
            Err(JobError::NeedPassword) => State::NeedPassword { wrong: false },
            Err(JobError::WrongPassword) => State::NeedPassword { wrong: true },
            Err(e) => State::Failed(e.to_string()),
        };
        if let Ok(mut st) = state.lock() {
            *st = next;
        }
        wake();
    });
    job
}

/// Headless entry point invoked by Finder Quick Actions (`--compress` / `--extract`).
pub fn run_headless(compress: bool, paths: Vec<PathBuf>) -> i32 {
    let s = Settings::load();
    let paths: Vec<PathBuf> = paths.into_iter().filter(|p| p.exists()).collect();
    if paths.is_empty() {
        platform::alert("고른 파일을 찾지 못했어요.");
        return 1;
    }
    let works = if compress { plan_compress(&paths, &s, None) } else { plan_extract(&paths, &s, None) };
    let mut made = Vec::new();
    let mut failed = Vec::new();
    for work in works {
        let mut password: Option<String> = None;
        let mut tries = 0;
        loop {
            match run(&work, &s, password.as_deref(), &Progress::default()) {
                Ok(p) => {
                    made.push(p);
                    break;
                }
                Err(e @ (JobError::NeedPassword | JobError::WrongPassword)) if tries < 3 => {
                    tries += 1;
                    let name = match &work {
                        Work::Extract { archive, .. } => archive.file_name().unwrap_or_default().to_string_lossy().to_string(),
                        Work::Compress { out, .. } => out.file_name().unwrap_or_default().to_string_lossy().to_string(),
                    };
                    match platform::ask_password(&format!("{e}.\n{name} 의 비밀번호를 입력하세요.")) {
                        Some(pw) => password = Some(pw),
                        None => break,
                    }
                }
                Err(e) => {
                    failed.push(e.to_string());
                    break;
                }
            }
        }
    }
    if !failed.is_empty() {
        platform::alert(&failed.join("\n"));
        return 1;
    }
    if let Some(first) = made.first() {
        let name = first.file_name().unwrap_or_default().to_string_lossy().to_string();
        let what = if compress { "압축했어요" } else { "풀었어요" };
        platform::notify(&format!("{name} — {what}"));
    }
    0
}
