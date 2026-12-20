use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const LOCK_FILE: &str = "session.lock";
const DUMMY: &str = "\u{2603}";
const LOCK_EXCEPTION: &str = "net.minecraft.util.DirectoryLock$LockException";
const ALREADY_LOCKED: &str = "already locked (possibly by other Minecraft instance?)";
const IO_EXCEPTION: &str = "java.io.IOException";

pub struct SessionLock {
    dir: PathBuf,
    file: Option<File>,
}

impl SessionLock {
    pub fn create(dir: &Path) -> Result<SessionLock, String> {
        let mut lock = SessionLock {
            dir: dir.to_owned(),
            file: None,
        };
        lock.acquire()?;
        Ok(lock)
    }

    pub fn release(&mut self) {
        self.file = None;
    }

    pub fn acquire(&mut self) -> Result<(), String> {
        let path = self.dir.join(LOCK_FILE);
        match open_locked(&self.dir, &path) {
            Ok(Some(file)) => {
                self.file = Some(file);
                Ok(())
            }
            Ok(None) => Err(format!(
                "{LOCK_EXCEPTION}: {}: {ALREADY_LOCKED}",
                absolute(&path)
            )),
            Err(error) => Err(format!("{IO_EXCEPTION}: {}: {error}", absolute(&path))),
        }
    }
}

fn open_locked(dir: &Path, path: &Path) -> io::Result<Option<File>> {
    fs::create_dir_all(dir)?;
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    file.write_all(DUMMY.as_bytes())?;
    file.sync_all()?;
    Ok(try_lock(&file)?.then_some(file))
}

#[cfg(unix)]
fn try_lock(file: &File) -> io::Result<bool> {
    use rustix::fs::{FlockOperation, fcntl_lock};
    use rustix::io::Errno;
    match fcntl_lock(file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(true),
        Err(Errno::AGAIN | Errno::ACCESS) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[cfg(windows)]
fn try_lock(file: &File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(fs::TryLockError::WouldBlock) => Ok(false),
        Err(fs::TryLockError::Error(error)) => Err(error),
    }
}

fn absolute(path: &Path) -> String {
    if path.is_absolute() {
        return path.display().to_string();
    }
    env::current_dir()
        .unwrap_or_default()
        .join(path)
        .display()
        .to_string()
}
