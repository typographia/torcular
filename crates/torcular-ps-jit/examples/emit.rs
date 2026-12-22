use std::env;
use std::fs;
use torcular_ps_jit::compile;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 5 {
        eprintln!("usage: emit <inputs> <outputs> <program.ps> <out.wasm>");
        std::process::exit(2);
    }
    let inputs = args[1].parse::<usize>().expect("inputs");
    let outputs = args[2].parse::<usize>().expect("outputs");
    let source = fs::read_to_string(&args[3]).expect("read source");
    match compile(&source, inputs, outputs) {
        Ok(compiled) => {
            fs::write(&args[4], &compiled.bytes).expect("write wasm");
            println!(
                "{} bytes, {} inputs, {} outputs",
                compiled.bytes.len(),
                compiled.inputs,
                compiled.outputs
            );
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
