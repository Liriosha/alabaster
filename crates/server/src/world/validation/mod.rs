mod allow_list;
mod glob;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use allow_list::AllowList;

use crate::log;

const CONFIG: &str = "allowed_symlinks.txt";
const VALIDATION_EXCEPTION: &str =
    "net.minecraft.world.level.validation.ContentValidationException";

pub struct ForbiddenSymlink {
    link: PathBuf,
    target: PathBuf,
}

#[derive(Default)]
pub struct DirectoryValidator {
    allowed: AllowList,
}

impl DirectoryValidator {
    pub fn read(universe: &Path) -> DirectoryValidator {
        let config = universe.join(CONFIG);
        if !config.exists() {
            return DirectoryValidator::default();
        }
        let parsed = fs::read_to_string(&config)
            .map_err(|error| calcite_java::file_exception(&config, &error))
            .and_then(|text| AllowList::parse(&text));
        match parsed {
            Ok(allowed) => DirectoryValidator { allowed },
            Err(exception) => {
                log::error(&format!(
                    "Failed to parse {CONFIG}, disallowing all symbolic links\n{exception}"
                ));
                DirectoryValidator::default()
            }
        }
    }

    pub fn validate_symlink(
        &self,
        path: &Path,
        issues: &mut Vec<ForbiddenSymlink>,
    ) -> io::Result<()> {
        let target = fs::read_link(path)?;
        if !self.allowed.matches(&target) {
            issues.push(ForbiddenSymlink {
                link: path.to_owned(),
                target,
            });
        }
        Ok(())
    }

    pub fn validate_directory(
        &self,
        directory: &Path,
        allow_top_symlink: bool,
    ) -> io::Result<Vec<ForbiddenSymlink>> {
        let mut issues = Vec::new();
        let attributes = match fs::symlink_metadata(directory) {
            Ok(attributes) => attributes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(issues),
            Err(error) => return Err(error),
        };
        if attributes.is_file() {
            return Err(io::Error::other(format!(
                "Path {} is not a directory",
                directory.display()
            )));
        }
        if !attributes.is_symlink() {
            self.validate_known_directory(directory, &mut issues)?;
        } else if allow_top_symlink {
            self.validate_known_directory(&fs::read_link(directory)?, &mut issues)?;
        } else {
            self.validate_symlink(directory, &mut issues)?;
        }
        Ok(issues)
    }

    pub fn validate_known_directory(
        &self,
        directory: &Path,
        issues: &mut Vec<ForbiddenSymlink>,
    ) -> io::Result<()> {
        let attributes = fs::symlink_metadata(directory)?;
        if attributes.is_symlink() {
            return self.validate_symlink(directory, issues);
        }
        if !attributes.is_dir() {
            return Ok(());
        }
        for entry in fs::read_dir(directory)? {
            self.validate_known_directory(&entry?.path(), issues)?;
        }
        Ok(())
    }
}

pub fn message(directory: &Path, issues: &[ForbiddenSymlink]) -> String {
    let links: Vec<String> = issues
        .iter()
        .map(|issue| format!("{}->{}", issue.link.display(), issue.target.display()))
        .collect();
    format!(
        "Failed to validate '{}'. Found forbidden symlinks: {}",
        directory.display(),
        links.join(", ")
    )
}

pub fn exception(directory: &Path, issues: &[ForbiddenSymlink]) -> String {
    format!("{VALIDATION_EXCEPTION}: {}", message(directory, issues))
}
