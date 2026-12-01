// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

use std::{
    env,
    fs::File,
    io::{Read, Write},
    path::Path,
    process::ExitCode,
};
use vex::{demo, execute, format, inspect, opt, verify, Code, Error, Limits, Policy, Result};

fn io(error: std::io::Error) -> Error {
    Error::new(Code::Container, error.to_string())
}
fn load(path: &str) -> Result<vex::Program> {
    let file = File::open(path).map_err(io)?;
    let mut bytes = Vec::new();
    file.take((format::MAX_CONTAINER + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    Ok(format::decode(&bytes)?.program)
}
fn save(path: &str, bytes: &[u8]) -> Result<()> {
    // Refuse to clobber an existing artifact, including through a symlink.
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .open(Path::new(path))
        .map_err(io)?;
    file.write_all(bytes).map_err(io)
}
fn usage() -> Error {
    Error::new(Code::Structure,"usage: vex demo <new.vex> | demo-counter <input> <new.vex> | inspect <file.vex> | verify <file.vex> [--memory] | run <file.vex> [--memory] [--ticks N] [--operations N] [--trace N] | optimize <file.vex> <new.vex> [--memory]")
}

fn main_task() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.as_slice() == ["--version"] {
        println!("vex {} (experimental format v1)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.len() < 2 {
        return Err(usage());
    }
    if args[0] == "demo" {
        if args.len() != 2 {
            return Err(usage());
        }
        let bytes = format::encode(&demo::factorial(5)?, &[])?;
        save(&args[1], &bytes)?;
        println!("constructed factorial(5): {} bytes", bytes.len());
        return Ok(());
    }
    if args[0] == "demo-counter" {
        if args.len() != 3 {
            return Err(usage());
        }
        let input: u64 = args[1].parse().map_err(|_| usage())?;
        let program = demo::counter_machine(input)?;
        let bytes = format::encode(&program, &[])?;
        save(&args[2], &bytes)?;
        println!(
            "constructed counter machine({input}): {} bytes",
            bytes.len()
        );
        return Ok(());
    }
    let command = args[0].as_str();
    if !["inspect", "verify", "run", "optimize"].contains(&command) {
        return Err(usage());
    }
    let option_start = if command == "optimize" { 3 } else { 2 };
    if args.len() < option_start {
        return Err(usage());
    }
    let mut policy = Policy::default();
    let mut limits = Limits::default();
    let mut i = option_start;
    while i < args.len() {
        match args[i].as_str() {
            "--memory" if command != "inspect" => policy.granted_capabilities |= vex::model::MEMORY,
            "--ticks" | "--operations" | "--trace" if command == "run" => {
                let flag = &args[i];
                i += 1;
                let value: u64 = args
                    .get(i)
                    .ok_or_else(usage)?
                    .parse()
                    .map_err(|_| usage())?;
                match flag.as_str() {
                    "--ticks" => limits.max_ticks = value,
                    "--operations" => limits.max_operations = value,
                    _ => limits.max_trace_events = usize::try_from(value).map_err(|_| usage())?,
                }
            }
            _ => return Err(usage()),
        }
        i += 1;
    }
    // Inspection authorizes no execution; its graph pass allows only isolated state.
    if command == "inspect" {
        policy.granted_capabilities = vex::model::MEMORY;
    }
    let graph = verify(load(&args[1])?, &policy)?;
    match command {
        "inspect" => print!("{}", inspect::project(&graph)?),
        "verify" => println!(
            "verified: {} entities, {} dependency levels",
            graph.program().nodes.len(),
            graph.levels().len()
        ),
        "run" => {
            let result = execute(&graph, &limits)?;
            println!(
                "outputs={:?} ticks={} operations={}",
                result.outputs, result.ticks, result.operations
            );
            for event in result.trace {
                println!(
                    "tick={} anchor={} {} -> {}",
                    event.tick, event.address, event.before, event.after
                );
            }
            if result.trace_truncated {
                println!("trace truncated at configured limit");
            }
        }
        "optimize" => {
            let result = opt::deduplicate(&graph, &policy)?;
            save(&args[2], &format::encode(result.graph.program(), &[])?)?;
            println!(
                "folded {} constants, removed {} equivalent entities; representatives={:?}",
                result.folded, result.removed, result.representatives
            );
        }
        _ => return Err(usage()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match main_task() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
