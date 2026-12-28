use std::{env, fs, io, path::Path, process::Command, thread};

/// Run just this test in a child so parallel tests never change each other's
/// PATH or read real settings. Use "ok", "fail-all", "fail-<program>" or
/// "fail-first-<program>" to choose which commands return an error.
pub fn with_slurm(scenario: &str, test: impl FnOnce()) {
    with_slurm_env(scenario, &[], test)
}

pub fn with_slurm_env(scenario: &str, vars: &[(&str, &str)], test: impl FnOnce()) {
    let thread = thread::current();
    let name = thread.name().unwrap();
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/slurm/bin");
    // Keep the shims alone on PATH. Even a missing executable bit must never
    // let a cancellation test fall through to a real scancel.
    let path = env::join_paths([bin]).unwrap();
    if env::var("SQWATCH_SLURM_TEST").as_deref() == Ok(name) {
        assert_eq!(env::var_os("PATH"), Some(path));
        fs::create_dir(env::var_os("SQWATCH_SLURM_LOG").unwrap()).unwrap();
        test();
        return;
    }

    let home =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{}-{name}", std::process::id()));
    let log = home.join("calls");
    fs::create_dir(&home).unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .args(["--exact", name])
        .env_remove("USER")
        .envs(vars.iter().copied())
        .env("PATH", path)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("SQWATCH_SLURM_TEST", name)
        .env("SQWATCH_SLURM_LOG", &log)
        .env("SQWATCH_SLURM_SCENARIO", scenario)
        .env("SQWATCH_SLURM_EXIT", "42")
        .output();
    let ran = log.is_dir();
    // A background scontrol can outlive the test. Move its log path out of
    // reach before walking the directory so it cannot add files mid-cleanup.
    let finished = home.with_extension("done");
    fs::rename(&home, &finished).unwrap();
    fs::remove_dir_all(finished).unwrap();
    let output = result.unwrap();
    assert!(
        ran && output.status.success(),
        "child test {name} exited with {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Each entry is one invocation's argv, excluding the program name.
pub fn calls(program: &str) -> Vec<Vec<String>> {
    let dir = env::var_os("SQWATCH_SLURM_LOG").unwrap();
    let log = match fs::read_to_string(Path::new(&dir).join(program)) {
        Ok(log) => log,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => panic!("reading {program} log: {e}"),
    };
    let mut fields = log.split_terminator('\0');
    let mut calls = Vec::new();
    while let Some(argc) = fields.next() {
        let argc: usize = argc.parse().unwrap();
        calls.push(
            (0..argc)
                .map(|_| fields.next().unwrap().to_owned())
                .collect(),
        );
    }
    calls
}
