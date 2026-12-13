#[path = "recovery/rollback.rs"]
mod rollback;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{self, Command, ExitCode, ExitStatus, Stdio};
use std::time::Duration;

const BUSYBOX: &str = "/bin/busybox";
const BASH: &str = "/usr/bin/bash";
const PATH: &str = "/bin:/sbin:/usr/bin:/usr/sbin";

fn checked(command: &mut Command) -> io::Result<()> {
    let status = command.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{command:?} exited with {status}"
        )))
    }
}

fn busybox(args: &[&str]) -> io::Result<()> {
    checked(Command::new(BUSYBOX).args(args))
}

fn configure_kernel() {
    for (filesystem, target) in [("proc", "/proc"), ("sysfs", "/sys")] {
        if let Err(error) = busybox(&["mount", "-t", filesystem, filesystem, target]) {
            eprintln!("yaiba-recovery: {error}");
        }
    }
    for (directory, args) in [
        (
            "/dev/pts",
            &["mount", "-t", "devpts", "devpts", "/dev/pts"][..],
        ),
        (
            "/dev/shm",
            &[
                "mount",
                "-t",
                "tmpfs",
                "-o",
                "mode=1777",
                "tmpfs",
                "/dev/shm",
            ][..],
        ),
    ] {
        if let Err(error) = fs::create_dir_all(directory).and_then(|_| busybox(args)) {
            eprintln!("yaiba-recovery: {error}");
        }
    }
    let _ = busybox(&["hostname", "yaiba-recovery"]);
    for driver in [
        "ahci",
        "sd_mod",
        "sr_mod",
        "nvme",
        "virtio_pci",
        "virtio_blk",
        "xhci_pci",
        "usb_storage",
        "uas",
        "btrfs",
        "ext4",
        "vfat",
        "loop",
        "bochs",
    ] {
        // The ISO supports different hardware, so some drivers may be built in
        // or absent. A missing driver does not prevent the shell from starting.
        let _ = Command::new(BUSYBOX)
            .args(["modprobe", driver])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn open_console() -> io::Result<File> {
    let kernel_args = fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let terminal = if kernel_args
        .split_whitespace()
        .any(|arg| arg == "console=ttyS0" || arg.starts_with("console=ttyS0,"))
    {
        "/dev/ttyS0"
    } else {
        "/dev/tty1"
    };
    let open = |path| OpenOptions::new().read(true).write(true).open(path);
    open(terminal).or_else(|_| open("/dev/console"))
}

unsafe extern "C" {
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
}

fn supervise_shell(console: &File, args: &[&str]) -> io::Result<ExitStatus> {
    let shell = Command::new(BUSYBOX)
        .args(["setsid", "cttyhack"])
        .args(args)
        .current_dir("/root")
        .env("HOME", "/root")
        .env("PATH", PATH)
        .env("TERM", "linux")
        .stdin(console.try_clone()?)
        .stdout(console.try_clone()?)
        .stderr(console.try_clone()?)
        .spawn()?;
    let shell_pid = shell.id() as i32;

    // PID 1 adopts orphaned jobs. Reap them while waiting for the foreground shell.
    loop {
        let mut status = 0;
        // SAFETY: status is writable and waitpid only writes during this call.
        let exited = unsafe { waitpid(-1, &mut status, 0) };
        if exited == shell_pid {
            return Ok(ExitStatus::from_raw(status));
        }
        if exited < 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}

fn init() -> ! {
    if let Err(error) = busybox(&["mount", "-t", "devtmpfs", "devtmpfs", "/dev"]) {
        eprintln!("yaiba-recovery: {error}");
    }
    configure_kernel();

    loop {
        match open_console() {
            Ok(mut console) => {
                let _ = writeln!(
                    console,
                    "\nYaiba Recovery 0.1.0 | Rust init | Debian Linux\n\
                     Type 'recovery help' for diagnostics and Btrfs tools.\n"
                );
                let bash = [
                    BASH,
                    "--noprofile",
                    "--rcfile",
                    "/etc/yaiba-recovery.bashrc",
                    "-i",
                ];
                match supervise_shell(&console, &bash) {
                    Ok(status) if status.code() != Some(127) => {}
                    result => {
                        let _ = writeln!(
                            console,
                            "Bash unavailable ({result:?}). Starting BusyBox sh."
                        );
                        let _ = supervise_shell(&console, &["/bin/sh", "-i"]);
                    }
                }
            }
            Err(error) => eprintln!("yaiba-recovery: cannot open console: {error}"),
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn logs() -> io::Result<()> {
    let logs = Command::new(BUSYBOX).arg("dmesg").output()?;
    if !logs.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&logs.stderr).trim(),
        ));
    }
    let text = String::from_utf8_lossy(&logs.stdout);
    let lines: Vec<_> = text.lines().collect();
    for line in &lines[lines.len().saturating_sub(25)..] {
        println!("{line}");
    }
    Ok(())
}

fn require_recovery_boot() -> io::Result<()> {
    if fs::read_link("/proc/1/exe")? == Path::new("/bin/recovery") {
        Ok(())
    } else {
        Err(io::Error::other(
            "this command requires a booted Yaiba Recovery image",
        ))
    }
}

fn main() -> ExitCode {
    if process::id() == 1
        && std::env::args_os().next().as_deref() == Some("/recovery-init".as_ref())
    {
        init();
    }

    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let first = first.as_deref().and_then(|value| value.to_str());
    if args.next().is_some() {
        eprintln!("Usage: recovery <help|status|disks|logs|rollback-demo|poweroff>");
        return ExitCode::from(2);
    }
    let result = match first {
        None | Some("help" | "--help") => {
            println!(
                "recovery status          CPU, memory, uptime, kernel\n\
                 recovery disks           Block devices and capacity\n\
                 recovery logs            Recent kernel log\n\
                 recovery rollback-demo   Snapshot and restore on a temporary Btrfs disk\n\
                 recovery poweroff        Shut down the recovery session"
            );
            Ok(())
        }
        Some("status") => checked(Command::new("/bin/yaiba").arg("status")),
        Some("disks") => checked(Command::new("/bin/yaiba").arg("storage")),
        Some("logs") => logs(),
        Some("rollback-demo") => require_recovery_boot().and_then(|_| rollback::demo()),
        Some("poweroff") => require_recovery_boot()
            .and_then(|_| busybox(&["sync"]))
            .and_then(|_| busybox(&["poweroff", "-f"])),
        _ => {
            eprintln!("Unknown recovery command. Use 'recovery help'.");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = result {
        eprintln!("yaiba-recovery: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
