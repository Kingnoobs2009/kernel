#[path = "../devdash.rs"]
mod devdash;

use serde_json::{Value, json};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("yaiba-dev: {}", devdash::display_error(&error));
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<u8, devdash::ApiError> {
    match args.as_slice() {
        [command] if command == "daemon" => devdash::run_daemon().map(|()| 0),
        [command] if command == "help" || command == "--help" || command == "-h" => {
            print_help();
            Ok(0)
        }
        [command] if command == "init" => init(None),
        [command, path] if command == "init" => init(Some(PathBuf::from(path))),
        [command, rest @ ..] if command == "status" => status(rest),
        [command, rest @ ..] if command == "trust" => trust(rest),
        [command, rest @ ..] if command == "env" => env_command(rest),
        [command, rest @ ..] if command == "task" => task_command(rest),
        [command, rest @ ..] if command == "service" => service_command(rest),
        [command] if command == "ping" => {
            let result = call(json!({"method": "v1.ping"}))?;
            println!("{}", pretty(&result)?);
            Ok(0)
        }
        _ => {
            print_help();
            Err(cli_error(
                "INVALID_ARGUMENT",
                "unknown command or invalid arguments",
            ))
        }
    }
}

fn init(path: Option<PathBuf>) -> Result<u8, devdash::ApiError> {
    let path = path.unwrap_or(
        std::env::current_dir()
            .map_err(|error| cli_error("IO_ERROR", format!("read current directory: {error}")))?,
    );
    let manifest = devdash::create_manifest(&path)?;
    println!("Created {}", manifest.display());
    println!("Edit its Nix flake and commit flake.lock before running project commands.");
    Ok(0)
}

fn status(args: &[String]) -> Result<u8, devdash::ApiError> {
    let (project, json_output) = parse_project_and_json(args)?;
    let mut request = json!({"method": "v1.project.describe"});
    set_project(&mut request, project);
    let result = call(request)?;
    if json_output {
        println!("{}", pretty(&result)?);
    } else {
        println!("Project       {}", value_string(&result, "name"));
        println!("Root          {}", value_string(&result, "root"));
        println!(
            "Trusted       {}",
            yes_no(result.get("trusted").and_then(Value::as_bool))
        );
        println!(
            "Environment   {} ({})",
            result
                .pointer("/environment/profile")
                .and_then(Value::as_str)
                .unwrap_or("unknown"),
            result
                .pointer("/environment/provider")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
        );
        println!("Services");
        if let Some(services) = result.pointer("/services").and_then(Value::as_array) {
            if services.is_empty() {
                println!("  none defined");
            }
            for service in services {
                println!(
                    "  {:<18} {}",
                    service.get("name").and_then(Value::as_str).unwrap_or("?"),
                    service
                        .get("active_state")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                );
                if let Some(ports) = service.get("ports").and_then(Value::as_array) {
                    for port in ports {
                        println!(
                            "    TCP {:<5} listening: {}",
                            port.get("port").and_then(Value::as_u64).unwrap_or(0),
                            yes_no(port.get("tcp_listening").and_then(Value::as_bool))
                        );
                    }
                }
            }
        }
        if let Some(tasks) = result.get("tasks").and_then(Value::as_array) {
            println!(
                "Tasks         {}",
                tasks
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    Ok(0)
}

fn trust(args: &[String]) -> Result<u8, devdash::ApiError> {
    let mut project = None;
    let mut confirmed = false;
    for argument in args {
        if argument == "--yes" || argument == "-y" {
            confirmed = true;
        } else if project.is_none() {
            project = Some(PathBuf::from(argument));
        } else {
            return Err(cli_error(
                "INVALID_ARGUMENT",
                "usage: yaiba-dev trust [PROJECT] [--yes]",
            ));
        }
    }
    if !confirmed {
        eprint!(
            "Trust the commands and Nix configuration declared by this project's yaiba.toml? [y/N] "
        );
        io::stderr()
            .flush()
            .map_err(|error| cli_error("IO_ERROR", format!("flush prompt: {error}")))?;
        let mut answer = String::new();
        io::stdin()
            .read_line(&mut answer)
            .map_err(|error| cli_error("IO_ERROR", format!("read confirmation: {error}")))?;
        if !matches!(answer.trim(), "y" | "Y" | "yes" | "YES") {
            println!("Trust was not granted.");
            return Ok(1);
        }
    }
    let mut request = json!({"method": "v1.project.trust", "confirmed": true});
    set_project(&mut request, project);
    let result = call(request)?;
    println!(
        "Trusted project fingerprint {}",
        value_string(&result, "trust_fingerprint")
    );
    Ok(0)
}

fn env_command(args: &[String]) -> Result<u8, devdash::ApiError> {
    match args {
        [command, rest @ ..] if command == "list" => {
            let (project, json_output) = parse_project_and_json(rest)?;
            let mut request = json!({"method": "v1.env.list"});
            set_project(&mut request, project);
            let result = call(request)?;
            if json_output {
                println!("{}", pretty(&result)?);
            } else {
                let active = result
                    .get("active_profile")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                println!("Active profile: {active}");
                if let Some(profiles) = result.get("profiles").and_then(Value::as_array) {
                    for profile in profiles {
                        let name = profile.get("name").and_then(Value::as_str).unwrap_or("?");
                        let marker = if name == active { "*" } else { " " };
                        let description = profile
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        println!("{marker} {name:<20} {description}");
                    }
                }
            }
            Ok(0)
        }
        [command, profile, rest @ ..] if command == "use" => {
            let project = parse_optional_project(rest)?;
            let mut request = json!({"method": "v1.env.select", "profile": profile});
            set_project(&mut request, project);
            let result = call(request)?;
            println!(
                "Active profile: {}",
                value_string(&result, "active_profile")
            );
            Ok(0)
        }
        [command, rest @ ..] if command == "check" => {
            let project = parse_optional_project(rest)?;
            let mut request = json!({"method": "v1.env.check"});
            set_project(&mut request, project);
            let result = call(request)?;
            println!(
                "Nix           {}",
                yes_no(result.get("nix_available").and_then(Value::as_bool))
            );
            if let Some(version) = result
                .get("nix_version")
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
            {
                println!("Version       {version}");
            }
            println!(
                "flake.nix     {}",
                yes_no(result.get("flake_nix_present").and_then(Value::as_bool))
            );
            println!(
                "flake.lock    {}",
                yes_no(result.get("flake_lock_present").and_then(Value::as_bool))
            );
            println!(
                "Ready         {}",
                yes_no(result.get("ready").and_then(Value::as_bool))
            );
            if result.get("ready").and_then(Value::as_bool) != Some(true) {
                println!("Flake file    {}", value_string(&result, "flake_nix"));
                println!("Lock file     {}", value_string(&result, "flake_lock"));
                return Ok(1);
            }
            Ok(0)
        }
        [command, rest @ ..] if command == "shell" => env_shell(rest),
        _ => Err(cli_error(
            "INVALID_ARGUMENT",
            "usage: yaiba-dev env list [PROJECT] [--json] | env use PROFILE [PROJECT] | env check [PROJECT] | env shell [--project PATH] [--profile NAME]",
        )),
    }
}

fn env_shell(args: &[String]) -> Result<u8, devdash::ApiError> {
    let mut project = None;
    let mut profile = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--project" => {
                index += 1;
                if project.is_some() || index >= args.len() {
                    return Err(cli_error("INVALID_ARGUMENT", "--project needs one path"));
                }
                project = Some(PathBuf::from(&args[index]));
            }
            "--profile" => {
                index += 1;
                if profile.is_some() || index >= args.len() {
                    return Err(cli_error("INVALID_ARGUMENT", "--profile needs one name"));
                }
                profile = Some(args[index].clone());
            }
            _ => {
                return Err(cli_error(
                    "INVALID_ARGUMENT",
                    "use --project PATH and --profile NAME",
                ));
            }
        }
        index += 1;
    }
    let mut request = json!({"method": "v1.env.shell"});
    set_project(&mut request, project);
    if let Some(profile) = profile {
        request["profile"] = json!(profile);
    }
    let plan = call(request)?;
    let argv = plan
        .get("argv")
        .and_then(Value::as_array)
        .ok_or_else(|| cli_error("INVALID_RESPONSE", "daemon returned no shell command"))?;
    let executable = argv.first().and_then(Value::as_str).ok_or_else(|| {
        cli_error(
            "INVALID_RESPONSE",
            "daemon returned an invalid shell command",
        )
    })?;
    let cwd = plan
        .get("cwd")
        .and_then(Value::as_str)
        .ok_or_else(|| cli_error("INVALID_RESPONSE", "daemon returned no project directory"))?;
    let mut command = std::process::Command::new(executable);
    for argument in argv.iter().skip(1) {
        let argument = argument.as_str().ok_or_else(|| {
            cli_error("INVALID_RESPONSE", "daemon returned a non-string argument")
        })?;
        command.arg(argument);
    }
    let status = command.current_dir(cwd).status().map_err(|error| {
        cli_error(
            "NIX_FAILED",
            format!("start Nix development shell: {error}"),
        )
    })?;
    Ok(status.code().unwrap_or(1).clamp(0, 255) as u8)
}

fn task_command(args: &[String]) -> Result<u8, devdash::ApiError> {
    let [command, name, rest @ ..] = args else {
        return Err(cli_error(
            "INVALID_ARGUMENT",
            "usage: yaiba-dev task run NAME [PROJECT]",
        ));
    };
    if command != "run" {
        return Err(cli_error(
            "INVALID_ARGUMENT",
            "usage: yaiba-dev task run NAME [PROJECT]",
        ));
    }
    let project = parse_optional_project(rest)?;
    let mut request = json!({"method": "v1.task.run", "name": name});
    set_project(&mut request, project);
    let result = call(request)?;
    let stdout = result.get("stdout").and_then(Value::as_str).unwrap_or("");
    let stderr = result.get("stderr").and_then(Value::as_str).unwrap_or("");
    print!("{stdout}");
    eprint!("{stderr}");
    if result.get("stdout_truncated").and_then(Value::as_bool) == Some(true)
        || result.get("stderr_truncated").and_then(Value::as_bool) == Some(true)
    {
        eprintln!("\n[output truncated at 64 KiB per stream]");
    }
    if result.get("success").and_then(Value::as_bool) == Some(true) {
        println!(
            "Task `{name}` completed in {} ms",
            value_u64(&result, "duration_ms")
        );
        Ok(0)
    } else {
        let code = result
            .get("exit_code")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .min(255) as u8;
        eprintln!("Task `{name}` exited with code {code}");
        Ok(if code == 0 { 1 } else { code })
    }
}

fn service_command(args: &[String]) -> Result<u8, devdash::ApiError> {
    match args {
        [command, rest @ ..] if command == "list" => {
            let (project, json_output) = parse_project_and_json(rest)?;
            let mut request = json!({"method": "v1.service.list"});
            set_project(&mut request, project);
            let result = call(request)?;
            if json_output {
                println!("{}", pretty(&result)?);
            } else if let Some(services) = result.get("services").and_then(Value::as_array) {
                if services.is_empty() {
                    println!("No services defined in yaiba.toml.");
                }
                for service in services {
                    println!(
                        "{:<18} {:<20} {}",
                        service.get("name").and_then(Value::as_str).unwrap_or("?"),
                        service
                            .get("active_state")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown"),
                        service.get("unit").and_then(Value::as_str).unwrap_or("")
                    );
                    if let Some(ports) = service.get("ports").and_then(Value::as_array) {
                        for port in ports {
                            println!(
                                "  TCP {} listening: {}",
                                port.get("port").and_then(Value::as_u64).unwrap_or(0),
                                yes_no(port.get("tcp_listening").and_then(Value::as_bool))
                            );
                        }
                    }
                }
            }
            Ok(0)
        }
        [command, name, rest @ ..]
            if command == "start" || command == "stop" || command == "logs" =>
        {
            let project = parse_optional_project(rest)?;
            let method = match command.as_str() {
                "start" => "v1.service.start",
                "stop" => "v1.service.stop",
                _ => "v1.service.logs",
            };
            let mut request = json!({"method": method, "name": name});
            set_project(&mut request, project);
            let result = call(request)?;
            match command.as_str() {
                "start" => println!("Started {} ({})", name, value_string(&result, "unit")),
                "stop" => println!("Stopped {}", name),
                _ => print!(
                    "{}",
                    result.get("logs").and_then(Value::as_str).unwrap_or("")
                ),
            }
            Ok(0)
        }
        _ => Err(cli_error(
            "INVALID_ARGUMENT",
            "usage: yaiba-dev service list [PROJECT] [--json] | service start|stop|logs NAME [PROJECT]",
        )),
    }
}

fn parse_project_and_json(args: &[String]) -> Result<(Option<PathBuf>, bool), devdash::ApiError> {
    let mut project = None;
    let mut json_output = false;
    for argument in args {
        if argument == "--json" {
            json_output = true;
        } else if project.is_none() {
            project = Some(PathBuf::from(argument));
        } else {
            return Err(cli_error(
                "INVALID_ARGUMENT",
                "only one project path is allowed",
            ));
        }
    }
    Ok((project, json_output))
}

fn parse_optional_project(args: &[String]) -> Result<Option<PathBuf>, devdash::ApiError> {
    match args {
        [] => Ok(None),
        [project] => Ok(Some(PathBuf::from(project))),
        _ => Err(cli_error(
            "INVALID_ARGUMENT",
            "only one project path is allowed",
        )),
    }
}

fn set_project(request: &mut Value, project: Option<PathBuf>) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let project = project.unwrap_or_else(|| cwd.clone());
    let absolute = if project.is_absolute() {
        project
    } else {
        cwd.join(project)
    };
    request["project"] = json!(absolute);
}

fn call(request: Value) -> Result<Value, devdash::ApiError> {
    let response = devdash::send_request(request)?;
    devdash::response_result(response)
}

fn pretty(value: &Value) -> Result<String, devdash::ApiError> {
    serde_json::to_string_pretty(value).map_err(|error| cli_error("JSON_ERROR", error.to_string()))
}

fn value_string(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_owned()
}

fn value_u64(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn yes_no(value: Option<bool>) -> &'static str {
    if value == Some(true) { "yes" } else { "no" }
}

fn cli_error(code: &'static str, message: impl Into<String>) -> devdash::ApiError {
    // The error constructor is intentionally exposed only through a tiny CLI helper.
    devdash::make_error(code, message)
}

fn print_help() {
    println!(
        "Yaiba Developer Dashboard\n\
Usage:\n\
  yaiba-dev daemon\n\
  yaiba-dev init [PROJECT]\n\
  yaiba-dev status [PROJECT] [--json]\n\
  yaiba-dev trust [PROJECT] [--yes]\n\
  yaiba-dev env list [PROJECT] [--json]\n\
  yaiba-dev env use PROFILE [PROJECT]\n\
  yaiba-dev env check [PROJECT]\n\
  yaiba-dev env shell [--project PATH] [--profile NAME]\n\
  yaiba-dev task run NAME [PROJECT]\n\
  yaiba-dev service list [PROJECT] [--json]\n\
  yaiba-dev service start|stop|logs NAME [PROJECT]\n\
  yaiba-dev ping"
    );
}
