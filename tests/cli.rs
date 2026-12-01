// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]
use std::process::Command;

#[test]
fn binary_only_cli_workflow_and_default_denial() {
    let binary = env!("CARGO_BIN_EXE_vex");
    // Exercise construction, ingestion, host authorization, and execution together.
    let path = std::env::temp_dir()
        .join(format!("vex-conformance-{}.vex", std::process::id()))
        .to_string_lossy()
        .into_owned();
    let output = Command::new(binary)
        .args(["demo", &path])
        .output()
        .expect("Failed to execute vex demo command");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let inspect = Command::new(binary)
        .args(["inspect", &path])
        .output()
        .expect("Failed to execute vex inspect command");
    assert!(inspect.status.success());
    assert!(String::from_utf8_lossy(&inspect.stdout).contains("semantic-sha256"));
    let denied = Command::new(binary)
        .args(["run", &path])
        .output()
        .expect("Failed to execute vex run command (denied)");
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("Capability"));
    let run = Command::new(binary)
        .args(["run", &path, "--memory"])
        .output()
        .expect("Failed to execute vex run command (with memory)");
    assert!(run.status.success());
    assert!(String::from_utf8_lossy(&run.stdout).contains("outputs=[120, 120] ticks=5"));
    let overwrite = Command::new(binary)
        .args(["demo", &path])
        .output()
        .expect("Failed to execute vex demo command (overwrite attempt)");
    assert!(!overwrite.status.success());
    let limit = Command::new(binary)
        .args(["run", &path, "--memory", "--ticks", "1"])
        .output()
        .expect("Failed to execute vex run command (limit test)");
    assert!(!limit.status.success());
    assert!(String::from_utf8_lossy(&limit.stderr).contains("Resource"));
    std::fs::remove_file(&path).expect("Failed to remove temporary test file");
}

#[test]
fn counter_machine_can_be_built_and_run_without_text_source() {
    let binary = env!("CARGO_BIN_EXE_vex");
    let path = std::env::temp_dir()
        .join(format!("vex-counter-{}.vex", std::process::id()))
        .to_string_lossy()
        .into_owned();
    let build = Command::new(binary)
        .args(["demo-counter", "7", &path])
        .output()
        .expect("Failed to execute vex demo-counter command");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(binary)
        .args(["run", &path, "--memory"])
        .output()
        .expect("Failed to execute vex run command (counter)");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("outputs=[0, 8, 2] ticks=10"));
    std::fs::remove_file(&path).expect("Failed to remove temporary counter test file");
}
