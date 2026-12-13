use std::fs;
use std::io;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

struct Status {
    uptime_seconds: u64,
    load_one_minute: f64,
    cpu_percent: u64,
    memory_total_kib: u64,
    memory_available_kib: u64,
}

fn invalid_data() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "unexpected Linux system counters",
    )
}

fn cpu_ticks() -> io::Result<(u64, u64)> {
    let stat = fs::read_to_string("/proc/stat")?;
    let times: Vec<u64> = stat
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("cpu "))
        .ok_or_else(invalid_data)?
        .split_whitespace()
        // Guest time is already counted in user and nice time.
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| invalid_data())?;
    let idle = times.get(3).ok_or_else(invalid_data)? + times.get(4).unwrap_or(&0);
    Ok((times.iter().sum::<u64>(), idle))
}

fn read_status() -> io::Result<Status> {
    let (total_before, idle_before) = cpu_ticks()?;
    thread::sleep(Duration::from_millis(150));
    let (total_after, idle_after) = cpu_ticks()?;
    let elapsed = total_after.saturating_sub(total_before);
    let idle = idle_after.saturating_sub(idle_before);
    let cpu_percent = (100 * elapsed.saturating_sub(idle))
        .checked_div(elapsed)
        .unwrap_or(0);

    let meminfo = fs::read_to_string("/proc/meminfo")?;
    let memory = |field: &str| {
        meminfo
            .lines()
            .find_map(|line| line.strip_prefix(field))
            .and_then(|value| value.split_whitespace().next())
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(invalid_data)
    };
    let uptime = fs::read_to_string("/proc/uptime")?;
    let load = fs::read_to_string("/proc/loadavg")?;

    Ok(Status {
        uptime_seconds: uptime
            .split('.')
            .next()
            .and_then(|value| value.parse().ok())
            .ok_or_else(invalid_data)?,
        load_one_minute: load
            .split_whitespace()
            .next()
            .and_then(|value| value.parse().ok())
            .ok_or_else(invalid_data)?,
        cpu_percent,
        memory_total_kib: memory("MemTotal:")?,
        memory_available_kib: memory("MemAvailable:")?,
    })
}

fn show_status(json: bool) -> io::Result<()> {
    let status = read_status()?;
    if json {
        println!(
            concat!(
                "{{\"cpu_percent\":{},\"load_one_minute\":{},",
                "\"memory_total_kib\":{},\"memory_available_kib\":{},",
                "\"uptime_seconds\":{}}}"
            ),
            status.cpu_percent,
            status.load_one_minute,
            status.memory_total_kib,
            status.memory_available_kib,
            status.uptime_seconds
        );
    } else {
        let release = fs::read_to_string("/proc/sys/kernel/osrelease")?;
        let used_kib = status
            .memory_total_kib
            .saturating_sub(status.memory_available_kib);
        println!("Kernel         {}", release.trim());
        println!("CPU usage      {}%", status.cpu_percent);
        println!("Load (1 min)   {:.2}", status.load_one_minute);
        println!(
            "Memory         {} / {} MiB",
            used_kib / 1024,
            status.memory_total_kib / 1024
        );
        println!(
            "Uptime         {} min {} sec",
            status.uptime_seconds / 60,
            status.uptime_seconds % 60
        );
    }
    Ok(())
}

fn local_ports() -> io::Result<()> {
    let mut listeners = Vec::new();
    for path in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let table = match fs::read_to_string(path) {
            Ok(table) => table,
            Err(error) if path.ends_with("tcp6") && error.kind() == io::ErrorKind::NotFound => {
                continue;
            }
            Err(error) => return Err(error),
        };
        for line in table.lines().skip(1) {
            let columns: Vec<_> = line.split_whitespace().take(4).collect();
            if let [_, local, _, "0A"] = columns.as_slice()
                && let Some((_, port)) = local.rsplit_once(':')
                && let Ok(port) = u16::from_str_radix(port, 16)
            {
                listeners.push(port);
            }
        }
    }

    println!("{:<14} {:>5}  TCP listener", "Service", "Port");
    for (name, port) in [
        ("Vite", 5173),
        ("NestJS", 3000),
        ("PostgreSQL", 5432),
        ("Redis", 6379),
    ] {
        let state = if listeners.contains(&port) {
            "present"
        } else {
            "absent"
        };
        println!("{name:<14} {port:>5}  {state}");
    }
    Ok(())
}

fn storage() -> io::Result<()> {
    let devices = fs::read_to_string("/proc/partitions")?;
    println!("{:<20} {:>13}", "Block device", "Size (MiB)");
    let mut found = false;
    for line in devices.lines().skip(1) {
        let columns: Vec<_> = line.split_whitespace().collect();
        if let [_, _, blocks, name] = columns.as_slice()
            && let Ok(blocks) = blocks.parse::<u64>()
        {
            println!("/dev/{name:<15} {:>13}", blocks / 1024);
            found = true;
        }
    }
    if !found {
        println!("No block devices detected.");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["status"] => show_status(false),
        ["status", "--json"] => show_status(true),
        ["ports"] => local_ports(),
        ["storage"] => storage(),
        [] | ["help" | "--help"] => {
            println!("Usage: yaiba status [--json] | ports | storage");
            Ok(())
        }
        _ => {
            eprintln!("Usage: yaiba status [--json] | ports | storage");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = result {
        eprintln!("yaiba: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
