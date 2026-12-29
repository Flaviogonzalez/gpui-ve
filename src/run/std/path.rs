use std::{fs, io, path::MAIN_SEPARATOR};

impl PathBuf {
    pub fn exists(&self) -> bool {
        fs::metadata(self).is_ok()
    }

    pub fn try_exists(&self) -> io::Result<bool> {
        fs::exists(self)
    }

    pub fn is_file(&self) -> bool {
        fs::metadata(self).is_ok_and(|it| it.is_file())
    }

    pub fn is_dir(&self) -> bool {
        fs::metadata(self).is_ok_and(|it| it.is_dir())
    }

    pub fn is_symlink(&self) -> bool {
        false
    }

    pub fn metadata(&self) -> io::Result<fs::Metadata> {
        fs::metadata(self)
    }

    pub fn symlink_metadata(&self) -> io::Result<fs::Metadata> {
        fs::metadata(self)
    }

    pub fn read_dir(&self) -> io::Result<fs::ReadDir> {
        fs::read_dir(self)
    }

    pub fn canonicalize(&self) -> io::Result<PathBuf> {
        fs::canonicalize(self)
    }
}

pub fn is_separator(it: char) -> bool {
    it == '/' || it == MAIN_SEPARATOR
}
