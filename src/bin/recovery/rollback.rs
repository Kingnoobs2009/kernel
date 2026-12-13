use crate::{BUSYBOX, checked};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{self, Command};

struct ScratchDisk {
    directory: PathBuf,
    mountpoint: PathBuf,
    device: Option<PathBuf>,
    mounted: bool,
}

impl ScratchDisk {
    fn create() -> io::Result<Self> {
        let directory = PathBuf::from(format!("/tmp/yaiba-rollback-{}", process::id()));
        DirBuilder::new().mode(0o700).create(&directory)?;
        Ok(Self {
            mountpoint: directory.join("mount"),
            directory,
            device: None,
            mounted: false,
        })
    }

    fn attach(&mut self) -> io::Result<()> {
        fs::create_dir(&self.mountpoint)?;
        let image = self.directory.join("disk.img");
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&image)?
            .set_len(256 * 1024 * 1024)?;
        let output = Command::new(BUSYBOX).args(["losetup", "-f"]).output()?;
        if !output.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&output.stderr).trim(),
            ));
        }
        let output = String::from_utf8_lossy(&output.stdout);
        let device = output.trim();
        if !device.strip_prefix("/dev/loop").is_some_and(|index| {
            !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
        }) {
            return Err(io::Error::other("expected an unused /dev/loop device"));
        }
        checked(Command::new(BUSYBOX).args(["losetup", device]).arg(&image))?;
        self.device = Some(PathBuf::from(device));
        checked(Command::new("/usr/sbin/mkfs.btrfs").args(["-q", device]))
    }

    fn mount(&mut self, options: &str) -> io::Result<()> {
        let device = self
            .device
            .as_ref()
            .ok_or_else(|| io::Error::other("scratch disk is detached"))?;
        checked(
            Command::new(BUSYBOX)
                .args(["mount", "-t", "btrfs", "-o", options])
                .arg(device)
                .arg(&self.mountpoint),
        )?;
        self.mounted = true;
        Ok(())
    }

    fn unmount(&mut self) -> io::Result<()> {
        checked(Command::new(BUSYBOX).arg("umount").arg(&self.mountpoint))?;
        self.mounted = false;
        Ok(())
    }

    fn clean(&mut self) -> io::Result<()> {
        if self.mounted {
            self.unmount()?;
        }
        if let Some(device) = &self.device {
            checked(Command::new(BUSYBOX).args(["losetup", "-d"]).arg(device))?;
        }
        fs::remove_dir_all(&self.directory)
    }

    fn btrfs(&self, args: &[&str]) -> io::Result<()> {
        checked(
            Command::new("/usr/bin/btrfs")
                .current_dir(&self.mountpoint)
                .arg("subvolume")
                .args(args),
        )
    }

    fn verify_state(&self, path: &str, expected: &str) -> io::Result<()> {
        let actual = fs::read_to_string(self.mountpoint.join(path))?;
        if actual.trim() != expected {
            return Err(io::Error::other(format!("unexpected contents in {path}")));
        }
        Ok(())
    }

    fn restore(&mut self) -> io::Result<()> {
        self.attach()?;
        self.mount("subvolid=5")?;
        self.btrfs(&["create", "@active"])?;
        let state = self.mountpoint.join("@active/state");
        fs::write(&state, "healthy\n")?;
        self.btrfs(&["snapshot", "-r", "@active", "@checkpoint"])?;
        fs::write(&state, "failed update\n")?;
        println!("After update   failed update");

        self.btrfs(&["snapshot", "@checkpoint", "@restored"])?;
        self.btrfs(&["set-default", "@restored"])?;
        self.unmount()?;
        self.mount("ro")?;
        self.verify_state("state", "healthy")?;
        println!("After rollback healthy");

        self.unmount()?;
        self.mount("ro,subvolid=5")?;
        self.verify_state("@active/state", "failed update")?;
        self.verify_state("@checkpoint/state", "healthy")?;
        println!("The previous state and read-only snapshot are intact.");
        Ok(())
    }
}

pub fn demo() -> io::Result<()> {
    let mut scratch = ScratchDisk::create()?;
    println!("Creating a temporary Btrfs disk in memory.\n");
    let result = scratch.restore();
    let cleanup = scratch.clean();
    if let Err(error) = &cleanup {
        eprintln!(
            "Cleanup failed for {}: {error}",
            scratch.directory.display()
        );
    }
    result.and(cleanup)
}
