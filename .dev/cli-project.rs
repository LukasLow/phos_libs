use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Project(pub PathBuf);

impl Project {
    pub fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let work = PathBuf::from(std::env::var_os("PHOS_TEST_WORK").unwrap());
        let project = Self(work.join(format!(
            "{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        fs::create_dir(&project.0).unwrap();
        project.write("phos.toml", include_str!("manifest.toml"));
        project
    }

    pub fn write(&self, path: &str, source: &str) {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, source).unwrap();
    }

    pub fn invoke_probe(&self, args: &[&str]) -> Output {
        let work = PathBuf::from(std::env::var_os("PHOS_TEST_WORK").unwrap());
        Command::new(std::env::var_os("PHOS").unwrap())
            .current_dir(&self.0)
            .env("PHOS_STDLIB", work.join("lib"))
            .env("PHOS_HOME", &self.0)
            .arg("run")
            .args(args)
            .output()
            .unwrap()
    }

    pub fn invoke(&self, command: &str, args: &[&str]) -> Output {
        Command::new(std::env::var_os("PHOS").unwrap())
            .current_dir(&self.0)
            .args(command.split_ascii_whitespace())
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
