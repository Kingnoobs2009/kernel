use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_REQUEST_BYTES: usize = 64 * 1024;
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_CAPTURE_BYTES: usize = 64 * 1024;
const MANIFEST_NAME: &str = "yaiba.toml";

#[derive(Debug)]
pub struct ApiError {
    code: String,
    message: String,
}

impl ApiError {
    fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    fn io(context: &str, error: impl std::fmt::Display) -> Self {
        Self::new("IO_ERROR", format!("{context}: {error}"))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectManifest {
    project: ProjectDefinition,
    environment: EnvironmentDefinition,
    #[serde(default)]
    tasks: BTreeMap<String, TaskDefinition>,
    #[serde(default)]
    services: BTreeMap<String, ServiceDefinition>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectDefinition {
    name: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvironmentDefinition {
    provider: String,
    #[serde(default = "default_flake")]
    flake: String,
    default_profile: String,
    profiles: BTreeMap<String, ProfileDefinition>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileDefinition {
    attribute: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskDefinition {
    command: Vec<String>,
    #[serde(default)]
    profile: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ServiceDefinition {
    command: Vec<String>,
    #[serde(default)]
    profile: Option<String>,
    #[serde(default)]
    ports: Vec<u16>,
}

#[derive(Debug)]
struct Project {
    root: PathBuf,
    flake_dir: PathBuf,
    manifest_path: PathBuf,
    trust_fingerprint: String,
    manifest: ProjectManifest,
}

#[derive(Debug, Default, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ProjectState {
    active_profile: Option<String>,
    trusted_fingerprint: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApiRequest {
    id: Option<Value>,
    method: String,
    project: Option<PathBuf>,
    name: Option<String>,
    profile: Option<String>,
    confirmed: Option<bool>,
    tail: Option<usize>,
}

fn default_flake() -> String {
    ".".to_owned()
}

fn api_error(code: &'static str, message: impl Into<String>) -> ApiError {
    ApiError::new(code, message)
}

pub fn make_error(code: &'static str, message: impl Into<String>) -> ApiError {
    ApiError::new(code, message)
}

fn runtime_directory() -> ApiResult<PathBuf> {
    let path = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| {
            api_error(
                "RUNTIME_DIR_MISSING",
                "XDG_RUNTIME_DIR is missing; start the user service from a logged-in session",
            )
        })?;
    if !path.is_absolute() {
        return Err(api_error(
            "RUNTIME_DIR_INVALID",
            "XDG_RUNTIME_DIR must be an absolute path",
        ));
    }
    Ok(path.join("yaiba"))
}

fn socket_path() -> ApiResult<PathBuf> {
    Ok(runtime_directory()?.join("devd.sock"))
}

fn prepare_socket_parent(path: &Path) -> ApiResult<()> {
    fs::create_dir_all(path).map_err(|error| ApiError::io("create runtime directory", error))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|error| ApiError::io("secure runtime directory", error))
}

fn remove_stale_socket(path: &Path) -> ApiResult<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_socket() => match UnixStream::connect(path) {
            Ok(_) => Err(api_error(
                "DAEMON_RUNNING",
                "Yaiba Dev Dashboard daemon is already running",
            )),
            Err(_) => fs::remove_file(path)
                .map_err(|error| ApiError::io("remove stale daemon socket", error)),
        },
        Ok(_) => Err(api_error(
            "SOCKET_PATH_OCCUPIED",
            format!("refusing to replace non-socket path {}", path.display()),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ApiError::io("inspect daemon socket", error)),
    }
}

pub fn run_daemon() -> ApiResult<()> {
    let directory = runtime_directory()?;
    prepare_socket_parent(&directory)?;
    let path = directory.join("devd.sock");
    remove_stale_socket(&path)?;
    let listener =
        UnixListener::bind(&path).map_err(|error| ApiError::io("bind daemon socket", error))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
        .map_err(|error| ApiError::io("secure daemon socket", error))?;

    eprintln!("Yaiba Dev Dashboard listening on {}", path.display());
    let state_lock = Arc::new(Mutex::new(()));
    for connection in listener.incoming() {
        match connection {
            Ok(stream) => {
                let state_lock = Arc::clone(&state_lock);
                thread::spawn(move || {
                    if let Err(error) = handle_connection(stream, state_lock) {
                        eprintln!("yaiba-devd: {}: {}", error.code, error.message);
                    }
                });
            }
            Err(error) => eprintln!("yaiba-devd: accept connection: {error}"),
        }
    }
    Ok(())
}

pub fn send_request(request: Value) -> ApiResult<Value> {
    let path = socket_path()?;
    let mut stream = UnixStream::connect(&path).map_err(|error| {
        ApiError::new(
            "DAEMON_UNAVAILABLE",
            format!(
                "cannot connect to {}; start `yaiba-dev daemon` or the yaiba-devd user service ({error})",
                path.display()
            ),
        )
    })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(60 * 60)))
        .map_err(|error| ApiError::io("set response timeout", error))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| ApiError::io("set request timeout", error))?;

    let mut bytes = serde_json::to_vec(&request)
        .map_err(|error| ApiError::new("JSON_ERROR", error.to_string()))?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(api_error("REQUEST_TOO_LARGE", "request exceeds 64 KiB"));
    }
    bytes.push(b'\n');
    stream
        .write_all(&bytes)
        .map_err(|error| ApiError::io("send daemon request", error))?;
    stream
        .shutdown(std::net::Shutdown::Write)
        .map_err(|error| ApiError::io("finish daemon request", error))?;

    let response = read_one_line(&mut stream, MAX_RESPONSE_BYTES)?;
    serde_json::from_slice(&response)
        .map_err(|error| ApiError::new("INVALID_RESPONSE", error.to_string()))
}

fn handle_connection(mut stream: UnixStream, state_lock: Arc<Mutex<()>>) -> ApiResult<()> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| ApiError::io("set request timeout", error))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(30)))
        .map_err(|error| ApiError::io("set response timeout", error))?;

    let request_bytes = match read_one_line(&mut stream, MAX_REQUEST_BYTES) {
        Ok(bytes) => bytes,
        Err(error) => {
            write_response(
                &mut stream,
                json!({
                    "id": null,
                    "ok": false,
                    "error": {"code": error.code, "message": error.message}
                }),
            )?;
            return Ok(());
        }
    };
    let request: ApiRequest = match serde_json::from_slice(&request_bytes) {
        Ok(request) => request,
        Err(error) => {
            write_response(
                &mut stream,
                json!({
                    "id": null,
                    "ok": false,
                    "error": {"code": "INVALID_JSON", "message": error.to_string()}
                }),
            )?;
            return Ok(());
        }
    };

    let id = request.id.clone().unwrap_or(Value::Null);
    let response = match dispatch(request, state_lock) {
        Ok(result) => json!({"id": id, "ok": true, "result": result}),
        Err(error) => json!({
            "id": id,
            "ok": false,
            "error": {"code": error.code, "message": error.message}
        }),
    };
    write_response(&mut stream, response)
}

fn read_one_line(stream: &mut UnixStream, limit: usize) -> ApiResult<Vec<u8>> {
    let mut bytes = Vec::with_capacity(4096);
    let mut buffer = [0u8; 4096];
    loop {
        let count = stream
            .read(&mut buffer)
            .map_err(|error| ApiError::io("read socket data", error))?;
        if count == 0 {
            break;
        }
        let newline = buffer[..count].iter().position(|byte| *byte == b'\n');
        let consumed = newline.map_or(count, |index| index);
        if bytes.len().saturating_add(consumed) > limit {
            return Err(api_error(
                "REQUEST_TOO_LARGE",
                "socket message exceeds its size limit",
            ));
        }
        bytes.extend_from_slice(&buffer[..consumed]);
        if newline.is_some() {
            break;
        }
    }
    if bytes.is_empty() {
        return Err(api_error("EMPTY_REQUEST", "socket message is empty"));
    }
    Ok(bytes)
}

fn write_response(stream: &mut UnixStream, response: Value) -> ApiResult<()> {
    let mut bytes = serde_json::to_vec(&response)
        .map_err(|error| ApiError::new("JSON_ERROR", error.to_string()))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        bytes = serde_json::to_vec(&json!({
            "id": response.get("id").cloned().unwrap_or(Value::Null),
            "ok": false,
            "error": {"code": "RESPONSE_TOO_LARGE", "message": "response exceeded 512 KiB"}
        }))
        .map_err(|error| ApiError::new("JSON_ERROR", error.to_string()))?;
    }
    bytes.push(b'\n');
    stream
        .write_all(&bytes)
        .map_err(|error| ApiError::io("write daemon response", error))
}

fn dispatch(request: ApiRequest, state_lock: Arc<Mutex<()>>) -> ApiResult<Value> {
    match request.method.as_str() {
        "v1.ping" => Ok(json!({"status": "ready", "api_version": 1})),
        "v1.project.describe" => {
            let project = load_project(request.project.as_deref())?;
            let state = read_state_locked(&project, &state_lock)?;
            let profile = selected_profile(&project, &state)?;
            let services = service_statuses(&project)?;
            Ok(json!({
                "name": project.manifest.project.name,
                "description": project.manifest.project.description,
                "root": project.root.display().to_string(),
                "manifest": project.manifest_path.display().to_string(),
                "trusted": is_trusted(&project, &state),
                "environment": {
                    "provider": project.manifest.environment.provider,
                    "profile": profile,
                    "profiles": profile_list(&project)
                },
                "services": services,
                "tasks": project.manifest.tasks.keys().collect::<Vec<_>>()
            }))
        }
        "v1.env.list" => {
            let project = load_project(request.project.as_deref())?;
            let state = read_state_locked(&project, &state_lock)?;
            Ok(json!({
                "active_profile": selected_profile(&project, &state)?,
                "trusted": is_trusted(&project, &state),
                "profiles": profile_list(&project)
            }))
        }
        "v1.env.check" => {
            let project = load_project(request.project.as_deref())?;
            let nix = Command::new("nix").arg("--version").output();
            let (nix_available, nix_version) = match nix {
                Ok(output) if output.status.success() => (
                    true,
                    String::from_utf8_lossy(&output.stdout).trim().to_owned(),
                ),
                Ok(output) => (
                    false,
                    String::from_utf8_lossy(&output.stderr).trim().to_owned(),
                ),
                Err(error) if error.kind() == io::ErrorKind::NotFound => (false, String::new()),
                Err(error) => return Err(ApiError::io("check Nix", error)),
            };
            let lock_path = project.flake_dir.join("flake.lock");
            let flake_path = project.flake_dir.join("flake.nix");
            let lock_present = lock_path.is_file();
            let flake_present = flake_path.is_file();
            let state = read_state_locked(&project, &state_lock)?;
            Ok(json!({
                "provider": project.manifest.environment.provider,
                "nix_available": nix_available,
                "nix_version": nix_version,
                "flake_nix_present": flake_present,
                "flake_lock_present": lock_present,
                "flake_nix": flake_path.display().to_string(),
                "flake_lock": lock_path.display().to_string(),
                "trusted": is_trusted(&project, &state),
                "ready": nix_available && flake_present && lock_present
            }))
        }
        "v1.env.shell" => {
            let project = load_project(request.project.as_deref())?;
            let state = read_state_locked(&project, &state_lock)?;
            require_trust(&project, &state)?;
            require_locked_flake(&project)?;
            let profile = selected_profile_for(&project, &state, request.profile.as_deref())?;
            let reference = flake_reference(&project, &profile)?;
            Ok(json!({
                "profile": profile,
                "cwd": project.root.display().to_string(),
                "argv": [
                    "nix",
                    "--extra-experimental-features",
                    "nix-command flakes",
                    "develop",
                    reference
                ]
            }))
        }
        "v1.env.select" => {
            let project = load_project(request.project.as_deref())?;
            let profile = required_name(request.profile.as_deref(), "profile")?;
            if !project.manifest.environment.profiles.contains_key(profile) {
                return Err(ApiError::new(
                    "PROFILE_NOT_FOUND",
                    format!(
                        "profile `{profile}` is not defined in {}",
                        project.manifest_path.display()
                    ),
                ));
            }
            let _guard = lock_state(&state_lock);
            let mut state = read_state(&project)?;
            state.active_profile = Some(profile.to_owned());
            write_state(&project, &state)?;
            Ok(json!({"active_profile": profile}))
        }
        "v1.project.trust" => {
            let project = load_project(request.project.as_deref())?;
            if request.confirmed != Some(true) {
                return Err(ApiError::new(
                    "CONFIRMATION_REQUIRED",
                    "explicit confirmation is required before project commands may run",
                ));
            }
            require_locked_flake(&project)?;
            let _guard = lock_state(&state_lock);
            let mut state = read_state(&project)?;
            state.trusted_fingerprint = Some(project.trust_fingerprint.clone());
            write_state(&project, &state)?;
            Ok(json!({"trusted": true, "trust_fingerprint": project.trust_fingerprint}))
        }
        "v1.task.run" => {
            let project = load_project(request.project.as_deref())?;
            let name = required_name(request.name.as_deref(), "task")?;
            let task = project.manifest.tasks.get(name).ok_or_else(|| {
                ApiError::new("TASK_NOT_FOUND", format!("task `{name}` is not defined"))
            })?;
            let state = read_state_locked(&project, &state_lock)?;
            require_trust(&project, &state)?;
            require_locked_flake(&project)?;
            let profile = selected_profile_for(&project, &state, task.profile.as_deref())?;
            let mut command = nix_command(&project, &profile, &task.command)?;
            let started = Instant::now();
            let output = run_captured(&mut command)?;
            Ok(json!({
                "name": name,
                "profile": profile,
                "success": output.status.success(),
                "exit_code": output.status.code(),
                "duration_ms": started.elapsed().as_millis(),
                "stdout": String::from_utf8_lossy(&output.stdout.bytes),
                "stderr": String::from_utf8_lossy(&output.stderr.bytes),
                "stdout_truncated": output.stdout.truncated,
                "stderr_truncated": output.stderr.truncated
            }))
        }
        "v1.service.list" => {
            let project = load_project(request.project.as_deref())?;
            Ok(json!({"services": service_statuses(&project)?}))
        }
        "v1.service.start" => {
            let project = load_project(request.project.as_deref())?;
            let name = required_name(request.name.as_deref(), "service")?;
            let service = project.manifest.services.get(name).ok_or_else(|| {
                ApiError::new(
                    "SERVICE_NOT_FOUND",
                    format!("service `{name}` is not defined"),
                )
            })?;
            let state = read_state_locked(&project, &state_lock)?;
            require_trust(&project, &state)?;
            require_locked_flake(&project)?;
            let profile = selected_profile_for(&project, &state, service.profile.as_deref())?;
            let unit = unit_name(&project, name);
            let flake_ref = flake_reference(&project, &profile)?;
            let mut command = Command::new("systemd-run");
            command
                .arg("--user")
                .arg(format!("--unit={unit}"))
                .arg("--collect")
                .arg("--property=Type=exec")
                .arg(format!(
                    "--property=WorkingDirectory={}",
                    project.root.display()
                ))
                .arg("--property=StandardOutput=journal")
                .arg("--property=StandardError=journal")
                .arg("--")
                .arg("nix")
                .arg("--extra-experimental-features")
                .arg("nix-command flakes")
                .arg("develop")
                .arg(flake_ref)
                .arg("--command")
                .args(&service.command)
                .stdin(Stdio::null());
            let output = command
                .output()
                .map_err(|error| ApiError::io("start project service with systemd-run", error))?;
            if !output.status.success() {
                return Err(ApiError::new(
                    "SERVICE_START_FAILED",
                    bounded_text(&output.stderr, MAX_CAPTURE_BYTES),
                ));
            }
            Ok(json!({"name": name, "unit": unit, "profile": profile, "started": true}))
        }
        "v1.service.stop" => {
            let project = load_project(request.project.as_deref())?;
            let name = required_name(request.name.as_deref(), "service")?;
            if !project.manifest.services.contains_key(name) {
                return Err(ApiError::new(
                    "SERVICE_NOT_FOUND",
                    format!("service `{name}` is not defined"),
                ));
            }
            let unit = unit_name(&project, name);
            let output = Command::new("systemctl")
                .args(["--user", "stop", &unit])
                .output()
                .map_err(|error| ApiError::io("stop project service", error))?;
            if !output.status.success() {
                return Err(ApiError::new(
                    "SERVICE_STOP_FAILED",
                    bounded_text(&output.stderr, MAX_CAPTURE_BYTES),
                ));
            }
            Ok(json!({"name": name, "unit": unit, "stopped": true}))
        }
        "v1.service.logs" => {
            let project = load_project(request.project.as_deref())?;
            let name = required_name(request.name.as_deref(), "service")?;
            if !project.manifest.services.contains_key(name) {
                return Err(ApiError::new(
                    "SERVICE_NOT_FOUND",
                    format!("service `{name}` is not defined"),
                ));
            }
            let unit = unit_name(&project, name);
            let tail = request.tail.unwrap_or(100).clamp(1, 500).to_string();
            let output = Command::new("journalctl")
                .args([
                    "--user",
                    "-u",
                    &unit,
                    "-n",
                    &tail,
                    "--no-pager",
                    "-o",
                    "cat",
                ])
                .output()
                .map_err(|error| ApiError::io("read project service logs", error))?;
            if !output.status.success() {
                return Err(ApiError::new(
                    "SERVICE_LOGS_FAILED",
                    bounded_text(&output.stderr, MAX_CAPTURE_BYTES),
                ));
            }
            Ok(json!({
                "name": name,
                "unit": unit,
                "logs": bounded_text(&output.stdout, MAX_CAPTURE_BYTES),
                "truncated": output.stdout.len() > MAX_CAPTURE_BYTES
            }))
        }
        method => Err(ApiError::new(
            "METHOD_NOT_FOUND",
            format!("unknown API method `{method}`"),
        )),
    }
}

fn load_project(path: Option<&Path>) -> ApiResult<Project> {
    let requested = match path {
        Some(path) => path.to_path_buf(),
        None => {
            env::current_dir().map_err(|error| ApiError::io("read current directory", error))?
        }
    };
    let root = requested
        .canonicalize()
        .map_err(|error| ApiError::io("resolve project directory", error))?;
    if !root.is_dir() {
        return Err(api_error(
            "PROJECT_INVALID",
            "project path must be a directory",
        ));
    }
    let manifest_path = root.join(MANIFEST_NAME);
    let metadata = fs::symlink_metadata(&manifest_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            ApiError::new(
                "MANIFEST_NOT_FOUND",
                format!(
                    "{} does not exist; run `yaiba-dev init` in the project",
                    manifest_path.display()
                ),
            )
        } else {
            ApiError::io("inspect project manifest", error)
        }
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(api_error(
            "MANIFEST_INVALID",
            "yaiba.toml must be a regular file inside the project directory",
        ));
    }
    let contents =
        fs::read(&manifest_path).map_err(|error| ApiError::io("read project manifest", error))?;
    if contents.len() > MAX_REQUEST_BYTES {
        return Err(api_error("MANIFEST_TOO_LARGE", "yaiba.toml exceeds 64 KiB"));
    }
    let manifest_text = std::str::from_utf8(&contents)
        .map_err(|error| ApiError::new("MANIFEST_INVALID", error.to_string()))?;
    let manifest: ProjectManifest = toml::from_str(manifest_text)
        .map_err(|error| ApiError::new("MANIFEST_INVALID", error.to_string()))?;
    validate_manifest(&manifest)?;

    let flake_path = Path::new(&manifest.environment.flake);
    if flake_path.is_absolute() {
        return Err(api_error(
            "MANIFEST_INVALID",
            "environment.flake must be a path relative to the project",
        ));
    }
    let flake_dir = root
        .join(flake_path)
        .canonicalize()
        .map_err(|error| ApiError::io("resolve project flake directory", error))?;
    if !flake_dir.starts_with(&root) || !flake_dir.is_dir() {
        return Err(api_error(
            "MANIFEST_INVALID",
            "environment.flake must resolve to a directory inside the project",
        ));
    }
    let trust_fingerprint = trust_fingerprint(&contents, &flake_dir)?;

    Ok(Project {
        root,
        flake_dir,
        manifest_path,
        trust_fingerprint,
        manifest,
    })
}

fn validate_manifest(manifest: &ProjectManifest) -> ApiResult<()> {
    if manifest.project.name.trim().is_empty() || manifest.project.name.len() > 120 {
        return Err(api_error(
            "MANIFEST_INVALID",
            "project.name must contain 1 to 120 characters",
        ));
    }
    if manifest.environment.provider != "nix" {
        return Err(ApiError::new(
            "PROVIDER_UNSUPPORTED",
            format!(
                "environment provider `{}` is not supported yet",
                manifest.environment.provider
            ),
        ));
    }
    if manifest.environment.profiles.is_empty() {
        return Err(api_error(
            "MANIFEST_INVALID",
            "environment.profiles must define at least one profile",
        ));
    }
    if !manifest
        .environment
        .profiles
        .contains_key(&manifest.environment.default_profile)
    {
        return Err(api_error(
            "MANIFEST_INVALID",
            "environment.default_profile must name a defined profile",
        ));
    }
    for (name, profile) in &manifest.environment.profiles {
        validate_identifier(name, "environment profile")?;
        if profile.attribute.is_empty()
            || !profile
                .attribute
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        {
            return Err(ApiError::new(
                "MANIFEST_INVALID",
                format!("profile `{name}` has an invalid Nix devShell attribute"),
            ));
        }
    }
    for (name, task) in &manifest.tasks {
        validate_identifier(name, "task")?;
        validate_command(&task.command, "task", name)?;
        if let Some(profile) = &task.profile
            && !manifest.environment.profiles.contains_key(profile)
        {
            return Err(ApiError::new(
                "MANIFEST_INVALID",
                format!("task `{name}` refers to undefined profile `{profile}`"),
            ));
        }
    }
    for (name, service) in &manifest.services {
        validate_identifier(name, "service")?;
        validate_command(&service.command, "service", name)?;
        if let Some(profile) = &service.profile
            && !manifest.environment.profiles.contains_key(profile)
        {
            return Err(ApiError::new(
                "MANIFEST_INVALID",
                format!("service `{name}` refers to undefined profile `{profile}`"),
            ));
        }
        if service.ports.contains(&0) {
            return Err(ApiError::new(
                "MANIFEST_INVALID",
                format!("service `{name}` declares port zero"),
            ));
        }
    }
    Ok(())
}

fn validate_identifier(value: &str, kind: &str) -> ApiResult<()> {
    if value.is_empty()
        || value.len() > 48
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(ApiError::new(
            "MANIFEST_INVALID",
            format!("{kind} name `{value}` must use only ASCII letters, digits, `-`, and `_`"),
        ));
    }
    Ok(())
}

fn validate_command(command: &[String], kind: &str, name: &str) -> ApiResult<()> {
    if command.is_empty() || command[0].is_empty() {
        return Err(ApiError::new(
            "MANIFEST_INVALID",
            format!("{kind} `{name}` must define a non-empty command array"),
        ));
    }
    if command.iter().any(|argument| argument.contains('\0')) {
        return Err(ApiError::new(
            "MANIFEST_INVALID",
            format!("{kind} `{name}` contains a NUL byte in its command"),
        ));
    }
    Ok(())
}

fn profile_list(project: &Project) -> Vec<Value> {
    project
        .manifest
        .environment
        .profiles
        .iter()
        .map(|(name, profile)| {
            json!({"name": name, "attribute": profile.attribute, "description": profile.description})
        })
        .collect()
}

fn selected_profile(project: &Project, state: &ProjectState) -> ApiResult<String> {
    selected_profile_for(project, state, None)
}

fn selected_profile_for(
    project: &Project,
    state: &ProjectState,
    override_profile: Option<&str>,
) -> ApiResult<String> {
    let name = override_profile
        .map(str::to_owned)
        .or_else(|| state.active_profile.clone())
        .unwrap_or_else(|| project.manifest.environment.default_profile.clone());
    if project.manifest.environment.profiles.contains_key(&name) {
        Ok(name)
    } else {
        Err(ApiError::new(
            "PROFILE_NOT_FOUND",
            format!("profile `{name}` is not defined"),
        ))
    }
}

fn require_trust(project: &Project, state: &ProjectState) -> ApiResult<()> {
    if is_trusted(project, state) {
        Ok(())
    } else {
        Err(ApiError::new(
            "TRUST_REQUIRED",
            "run `yaiba-dev trust` after reviewing yaiba.toml before executing project commands",
        ))
    }
}

fn require_locked_flake(project: &Project) -> ApiResult<()> {
    for name in ["flake.nix", "flake.lock"] {
        if !project.flake_dir.join(name).is_file() {
            return Err(ApiError::new(
                "FLAKE_NOT_READY",
                format!(
                    "{} is required before trusting or running project commands",
                    project.flake_dir.join(name).display()
                ),
            ));
        }
    }
    Ok(())
}

fn is_trusted(project: &Project, state: &ProjectState) -> bool {
    state.trusted_fingerprint.as_deref() == Some(project.trust_fingerprint.as_str())
}

fn state_directory() -> ApiResult<PathBuf> {
    if let Some(path) = env::var_os("XDG_STATE_HOME") {
        return Ok(PathBuf::from(path).join("yaiba/devdash"));
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| api_error("STATE_DIR_MISSING", "HOME or XDG_STATE_HOME is required"))?;
    Ok(home.join(".local/state/yaiba/devdash"))
}

fn state_path(project: &Project) -> ApiResult<PathBuf> {
    let mut hash = Sha256::new();
    hash.update(project.root.as_os_str().as_encoded_bytes());
    let digest = format!("{:x}", hash.finalize());
    Ok(state_directory()?.join(format!("{digest}.json")))
}

fn read_state_locked(project: &Project, lock: &Mutex<()>) -> ApiResult<ProjectState> {
    let _guard = lock_state(lock);
    read_state(project)
}

fn lock_state(lock: &Mutex<()>) -> std::sync::MutexGuard<'_, ()> {
    lock.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn read_state(project: &Project) -> ApiResult<ProjectState> {
    let path = state_path(project)?;
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
            ApiError::new("STATE_INVALID", format!("{}: {error}", path.display()))
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(ProjectState::default()),
        Err(error) => Err(ApiError::io("read project state", error)),
    }
}

fn write_state(project: &Project, state: &ProjectState) -> ApiResult<()> {
    let path = state_path(project)?;
    let directory = path.parent().expect("state file always has a parent");
    fs::create_dir_all(directory).map_err(|error| ApiError::io("create state directory", error))?;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
        .map_err(|error| ApiError::io("secure state directory", error))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = directory.join(format!(".state-{}-{timestamp}.tmp", std::process::id()));
    let bytes = serde_json::to_vec(state)
        .map_err(|error| ApiError::new("JSON_ERROR", error.to_string()))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|error| ApiError::io("create temporary state", error))?;
    if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(&temporary);
        return Err(ApiError::io("write project state", error));
    }
    fs::rename(&temporary, &path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        ApiError::io("commit project state", error)
    })
}

fn flake_reference(project: &Project, profile: &str) -> ApiResult<String> {
    let definition = project
        .manifest
        .environment
        .profiles
        .get(profile)
        .ok_or_else(|| {
            ApiError::new(
                "PROFILE_NOT_FOUND",
                format!("profile `{profile}` is not defined"),
            )
        })?;
    Ok(format!(
        "{}#{}",
        project.flake_dir.display(),
        definition.attribute
    ))
}

fn nix_command(project: &Project, profile: &str, command: &[String]) -> ApiResult<Command> {
    if command.is_empty() {
        return Err(api_error("COMMAND_INVALID", "command must not be empty"));
    }
    let reference = flake_reference(project, profile)?;
    let mut process = Command::new("nix");
    process
        .arg("--extra-experimental-features")
        .arg("nix-command flakes")
        .arg("develop")
        .arg(reference)
        .arg("--command")
        .args(command)
        .current_dir(&project.root)
        .stdin(Stdio::null());
    Ok(process)
}

struct CapturedStream {
    bytes: Vec<u8>,
    truncated: bool,
}

struct CapturedOutput {
    status: ExitStatus,
    stdout: CapturedStream,
    stderr: CapturedStream,
}

fn run_captured(command: &mut Command) -> ApiResult<CapturedOutput> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| ApiError::io("start project command", error))?;
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    let stdout_reader = thread::spawn(move || drain_limited(stdout));
    let stderr_reader = thread::spawn(move || drain_limited(stderr));
    let status = child
        .wait()
        .map_err(|error| ApiError::io("wait for project command", error))?;
    let stdout = stdout_reader
        .join()
        .map_err(|_| api_error("INTERNAL_ERROR", "stdout capture thread failed"))??;
    let stderr = stderr_reader
        .join()
        .map_err(|_| api_error("INTERNAL_ERROR", "stderr capture thread failed"))??;
    Ok(CapturedOutput {
        status,
        stdout,
        stderr,
    })
}

fn drain_limited(mut reader: impl Read) -> ApiResult<CapturedStream> {
    let mut captured = Vec::with_capacity(MAX_CAPTURE_BYTES);
    let mut truncated = false;
    let mut buffer = [0u8; 8192];
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| ApiError::io("capture command output", error))?;
        if count == 0 {
            break;
        }
        let remaining = MAX_CAPTURE_BYTES.saturating_sub(captured.len());
        let keep = count.min(remaining);
        captured.extend_from_slice(&buffer[..keep]);
        truncated |= keep < count;
    }
    Ok(CapturedStream {
        bytes: captured,
        truncated,
    })
}

fn service_statuses(project: &Project) -> ApiResult<Vec<Value>> {
    let listening_ports = tcp_listening_ports()?;
    let mut services = Vec::with_capacity(project.manifest.services.len());
    for (name, service) in &project.manifest.services {
        let unit = unit_name(project, name);
        let output = Command::new("systemctl")
            .args(["--user", "show", "--property=ActiveState", "--value", &unit])
            .output();
        let active_state = match output {
            Ok(output) if output.status.success() => {
                let state = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if state.is_empty() {
                    "inactive".to_owned()
                } else {
                    state
                }
            }
            Ok(_) => "inactive".to_owned(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                "systemd-unavailable".to_owned()
            }
            Err(error) => return Err(ApiError::io("read project service state", error)),
        };
        let ports = service
            .ports
            .iter()
            .map(|port| json!({"port": port, "tcp_listening": listening_ports.contains(port)}))
            .collect::<Vec<_>>();
        services.push(
            json!({"name": name, "unit": unit, "active_state": active_state, "ports": ports}),
        );
    }
    Ok(services)
}

fn unit_name(project: &Project, service: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(project.root.as_os_str().as_encoded_bytes());
    let digest = format!("{:x}", hash.finalize());
    format!("yaiba-dev-{}-{service}.service", &digest[..16])
}

fn tcp_listening_ports() -> ApiResult<std::collections::BTreeSet<u16>> {
    let mut ports = std::collections::BTreeSet::new();
    for path in [Path::new("/proc/net/tcp"), Path::new("/proc/net/tcp6")] {
        let contents = match fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(ApiError::io("read TCP listener table", error)),
        };
        for line in contents.lines().skip(1) {
            let columns: Vec<_> = line.split_whitespace().take(4).collect();
            if let [_, local, _, "0A"] = columns.as_slice()
                && let Some((_, port)) = local.rsplit_once(':')
                && let Ok(port) = u16::from_str_radix(port, 16)
            {
                ports.insert(port);
            }
        }
    }
    Ok(ports)
}

fn required_name<'a>(value: Option<&'a str>, kind: &str) -> ApiResult<&'a str> {
    let name =
        value.ok_or_else(|| ApiError::new("INVALID_ARGUMENT", format!("`{kind}` is required")))?;
    validate_identifier(name, kind)?;
    Ok(name)
}

fn trust_fingerprint(manifest: &[u8], flake_dir: &Path) -> ApiResult<String> {
    let mut digest = Sha256::new();
    digest.update(b"yaiba-project-trust-v1\0");
    digest.update(manifest);
    for name in ["flake.nix", "flake.lock"] {
        digest.update(name.as_bytes());
        digest.update([0]);
        let path = flake_dir.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(ApiError::new(
                    "MANIFEST_INVALID",
                    format!("{} must not be a symlink", path.display()),
                ));
            }
            Ok(metadata) if metadata.is_file() => {
                let bytes = fs::read(&path)
                    .map_err(|error| ApiError::io("read Nix project file", error))?;
                digest.update(bytes);
            }
            Ok(_) => {
                return Err(ApiError::new(
                    "MANIFEST_INVALID",
                    format!("{} must be a regular file", path.display()),
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => digest.update(b"<missing>"),
            Err(error) => return Err(ApiError::io("inspect Nix project file", error)),
        }
        digest.update([0xff]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn bounded_text(bytes: &[u8], limit: usize) -> String {
    String::from_utf8_lossy(&bytes[..bytes.len().min(limit)]).into_owned()
}

pub fn create_manifest(path: &Path) -> ApiResult<PathBuf> {
    let root = path
        .canonicalize()
        .map_err(|error| ApiError::io("resolve project directory", error))?;
    if !root.is_dir() {
        return Err(api_error(
            "PROJECT_INVALID",
            "project path must be a directory",
        ));
    }
    let manifest_path = root.join(MANIFEST_NAME);
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("project");
    let quoted_name = serde_json::to_string(name)
        .map_err(|error| ApiError::new("JSON_ERROR", error.to_string()))?;
    let contents = format!(
        "[project]\nname = {quoted_name}\n\n[environment]\nprovider = \"nix\"\nflake = \".\"\ndefault_profile = \"default\"\n\n[environment.profiles.default]\nattribute = \"default\"\ndescription = \"Default project development environment\"\n"
    );
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&manifest_path)
        .map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                ApiError::new(
                    "MANIFEST_EXISTS",
                    format!("{} already exists", manifest_path.display()),
                )
            } else {
                ApiError::io("create project manifest", error)
            }
        })?;
    file.write_all(contents.as_bytes())
        .map_err(|error| ApiError::io("write project manifest", error))?;
    file.sync_all()
        .map_err(|error| ApiError::io("sync project manifest", error))?;
    Ok(manifest_path)
}

pub fn display_error(error: &ApiError) -> String {
    format!("{}: {}", error.code, error.message)
}

pub fn response_result(response: Value) -> ApiResult<Value> {
    if response.get("ok").and_then(Value::as_bool) == Some(true) {
        return Ok(response.get("result").cloned().unwrap_or(Value::Null));
    }
    let error = response.get("error").cloned().unwrap_or(Value::Null);
    let code = error
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("DAEMON_ERROR");
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("daemon returned an unknown error");
    Err(ApiError::new(code, message))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL_MANIFEST: &str = r#"
[project]
name = "test-project"

[environment]
provider = "nix"
flake = "."
default_profile = "default"

[environment.profiles.default]
attribute = "default"
"#;

    struct TemporaryProject(PathBuf);

    impl TemporaryProject {
        fn new(manifest: &str) -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let root =
                env::temp_dir().join(format!("yaiba-devdash-test-{}-{nonce}", std::process::id()));
            fs::create_dir(&root).expect("create temporary project");
            fs::write(root.join(MANIFEST_NAME), manifest).expect("write test manifest");
            fs::write(root.join("flake.nix"), "{}").expect("write test flake");
            fs::write(root.join("flake.lock"), "{}").expect("write test lock file");
            Self(root)
        }
    }

    impl Drop for TemporaryProject {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn documented_project_manifest_is_valid() {
        let manifest: ProjectManifest = toml::from_str(include_str!("../docs/yaiba.toml.example"))
            .expect("parse example manifest");
        validate_manifest(&manifest).expect("validate example manifest");
    }

    #[test]
    fn task_with_empty_command_is_rejected() {
        let contents = format!("{MINIMAL_MANIFEST}\n[tasks.test]\ncommand = []\n");
        let manifest: ProjectManifest = toml::from_str(&contents).expect("parse test manifest");
        let error = validate_manifest(&manifest).expect_err("empty command must fail validation");
        assert_eq!(error.code, "MANIFEST_INVALID");
    }

    #[test]
    fn project_trust_fingerprint_changes_with_flake_lock() {
        let temporary = TemporaryProject::new(MINIMAL_MANIFEST);
        let first = load_project(Some(&temporary.0)).expect("load initial project");
        fs::write(temporary.0.join("flake.lock"), "{\"version\":1}").expect("update lock file");
        let second = load_project(Some(&temporary.0)).expect("load changed project");
        assert_ne!(first.trust_fingerprint, second.trust_fingerprint);
    }

    #[test]
    fn project_commands_require_a_flake_lock() {
        let temporary = TemporaryProject::new(MINIMAL_MANIFEST);
        fs::remove_file(temporary.0.join("flake.lock")).expect("remove lock file");
        let project = load_project(Some(&temporary.0)).expect("load project without lock");
        let error = require_locked_flake(&project).expect_err("lock file must be required");
        assert_eq!(error.code, "FLAKE_NOT_READY");
    }

    #[test]
    fn project_flake_cannot_escape_project_root() {
        let temporary =
            TemporaryProject::new(&MINIMAL_MANIFEST.replace("flake = \".\"", "flake = \"../\""));
        let error = load_project(Some(&temporary.0)).expect_err("outside flake path must fail");
        assert_eq!(error.code, "MANIFEST_INVALID");
    }
}
