//! Immutable Fleet build names carried with a tested Mac offer.

use std::{fs, io, path::{Path, PathBuf}};

use serde::{Deserialize, Serialize};

pub(super) struct FleetLock(PathBuf);

impl FleetLock {
    pub(super) fn acquire() -> io::Result<Self> {
        let support = crate::fleet::support_dir().ok_or_else(|| io::Error::other("Fleet's support folder is unavailable."))?;
        let path = support.join("restart.lock");
        std::os::unix::fs::symlink(std::process::id().to_string(), &path).map_err(|why| {
            io::Error::new(why.kind(), format!("Fleet's restart lock could not be acquired: {why}"))
        })?;
        Ok(Self(path))
    }
}

impl Drop for FleetLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Deserialize, Serialize)]
pub(super) struct FleetPair {
    from: String,
    to: String,
}

impl FleetPair {
    pub(super) fn read(path: &Path) -> io::Result<Option<Self>> {
        match fs::read(path) {
            Ok(bytes) => {
                let pair: Self = ipc::decode("Fleet preview pair", &bytes)
                    .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why.to_string()))?;
                if !kept_name(&pair.from) || !kept_name(&pair.to) || pair.from == pair.to {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "The preview offer has invalid Fleet build names."));
                }
                Ok(Some(pair))
            }
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(why),
        }
    }

    pub(super) fn reverse(&self) -> Self {
        Self { from: self.to.clone(), to: self.from.clone() }
    }

    pub(super) fn save(&self, path: &Path) -> io::Result<()> {
        let next = path.with_extension("tmp");
        fs::write(&next, serde_json::to_vec(self)?)?;
        fs::rename(next, path)
    }

    pub(super) fn still_on_source(&self) -> bool {
        crate::fleet::support_dir().and_then(|support| fs::read_link(support.join("builds/current")).ok())
            .is_some_and(|link| link.file_name().is_some_and(|name| name == self.from.as_str()))
    }

    pub(super) fn driver(&self, revert: bool) -> io::Result<PathBuf> {
        let support = crate::fleet::support_dir().ok_or_else(|| io::Error::other("Fleet's support folder is unavailable."))?;
        let name = if revert { &self.from } else { &self.to };
        let path = support.join("builds").join(name).join("armada");
        if !path.is_file() {
            return Err(io::Error::other("The tested Fleet build is missing."));
        }
        Ok(path)
    }

    pub(super) fn transition(&self, driver: &Path, revert: bool) -> io::Result<()> {
        let operation = if revert { "preview-pair-revert" } else { "preview-pair" };
        super::run(driver.as_os_str(), &["build".as_ref(), operation.as_ref(), self.from.as_ref(), self.to.as_ref()])
    }
}

fn kept_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 80 && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
