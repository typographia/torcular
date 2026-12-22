use std::env;
use std::fs;
use torcular_ps_jit::{compile_with, MemoryMode};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 5 && args.len() != 6 {
        eprintln!("usage: emit <inputs> <outputs> <program.ps> <out.wasm> [owned|imported]");
        std::process::exit(2);
    }
    let inputs = args[1].parse::<usize>().expect("inputs");
    let outputs = args[2].parse::<usize>().expect("outputs");
    let source = fs::read_to_string(&args[3]).expect("read source");
    let memory = match args.get(5).map(String::as_str) {
        None | Some("owned") => MemoryMode::Owned,
        Some("imported") => MemoryMode::Imported,
        Some(other) => {
            eprintln!("unknown memory mode {other:?}");
            std::process::exit(2);
        }
    };
    match compile_with(&source, inputs, outputs, memory) {
        Ok(compiled) => {
            fs::write(&args[4], &compiled.bytes).expect("write wasm");
            println!(
                "{} bytes, {} inputs, {} outputs, {:?} memory",
                compiled.bytes.len(),
                compiled.inputs,
                compiled.outputs,
                compiled.memory
            );
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
