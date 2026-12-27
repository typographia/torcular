//! Deterministic VM-vs-JIT differential fuzz gate.
//!
//! Both consumers execute the same shared `PsProgram` IR.  This test builds a
//! pseudo-random Type 4 subset program, compiles it for wasm and evaluates the
//! exact same IR through the VM, then compares every output sample.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use torcular_content::ps_egraph::optimize_program;
use torcular_content::ps_ir::PsProgram;
use torcular_content::ps_vm::{
    compile_program, parse_ps_program, CodespaceRange, ContextRegister, ContextRegisters,
    FontMetrics, HostCommand, HostRegister, ImageFilter, ImageSpec, PsDict, RunOutcome, Value, Vm,
    VmError, VmMode,
};
use torcular_ps_jit::{
    compile_ir, compile_ir_for_mode_with_fonts, compile_ir_with_compile_options, compile_with_mode,
    context_register_addr, host_command_addr, host_command_count_addr, host_register_addr,
    CompileOptions, MemoryMode, PsJitHost, EVAL_ERROR_COMMAND_QUEUE, EVAL_ERROR_IMAGE_DECODE,
    EVAL_ERROR_INVALID_ACCESS, EVAL_ERROR_LIMIT, EVAL_ERROR_RANGE, EVAL_ERROR_RECURSION_DEPTH,
    EVAL_ERROR_TYPE, EVAL_ERROR_UNDEFINED, HOST_FILE_OP_IMPORT, HOST_IMAGE_DECODE_IMPORT,
    INPUT_OFFSET, JIT_HOST_COMMAND_CAPACITY, OUTPUT_OFFSET,
};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn constant(&mut self) -> f32 {
        let base = self.below(11) as i32 - 5;
        if self.below(4) == 0 {
            base as f32 * 0.5
        } else {
            base as f32
        }
    }
}

fn unary_body(rng: &mut Rng) -> &'static str {
    match rng.below(9) {
        0 => "2 mul",
        1 => "3 add",
        2 => "1 sub",
        3 => "abs",
        4 => "neg",
        5 => "floor",
        6 => "round",
        7 => "ceiling",
        _ => "truncate",
    }
}

fn generate(rng: &mut Rng, inputs: usize) -> (String, usize) {
    let mut parts: Vec<String> = Vec::new();
    let mut depth = inputs;
    let steps = 10 + rng.below(20);
    for _ in 0..steps {
        let choice = rng.below(100);
        if depth == 0 || (choice < 18 && depth < 6) {
            parts.push(format!("{}", rng.constant()));
            depth += 1;
        } else if choice < 30 {
            let op = match rng.below(10) {
                0 => "neg",
                1 => "abs",
                2 => "sqrt",
                3 => "sin",
                4 => "cos",
                5 => "ln",
                6 => "log",
                7 => "floor",
                8 => "ceiling",
                _ => "truncate",
            };
            parts.push(op.to_string());
        } else if choice < 44 && depth >= 2 {
            let op = match rng.below(7) {
                0 => "add",
                1 => "sub",
                2 => "mul",
                3 => "div",
                4 => "idiv",
                5 => "mod",
                _ => "exp",
            };
            parts.push(op.to_string());
            depth -= 1;
        } else if choice < 52 && depth + 1 <= 6 {
            parts.push("dup".to_string());
            depth += 1;
        } else if choice < 58 && depth >= 2 {
            parts.push("exch".to_string());
        } else if choice < 64 && depth >= 1 {
            parts.push("pop".to_string());
            depth -= 1;
        } else if choice < 70 && depth >= 1 && depth < 6 {
            let count = 1 + rng.below(depth.min(3));
            if depth + count <= 6 {
                parts.push(format!("{count} copy"));
            } else {
                parts.push("dup".to_string());
                depth += 1;
            }
        } else if choice < 76 && depth >= 1 && depth < 6 {
            let index = rng.below(depth.min(3));
            parts.push(format!("{index} index"));
        } else if choice < 82 && depth >= 2 {
            let count = 2 + rng.below(depth.min(4) - 1);
            let shift = rng.below(5) as i32 - 2;
            parts.push(format!("{count} {shift} roll"));
            depth -= 2;
        } else if choice < 86 && depth >= 1 {
            let op = match rng.below(17) {
                0 => "setlinewidth",
                1 => "setmiterlimit",
                2 => "setlinecap",
                3 => "setlinejoin",
                4 => "setflat",
                5 => "setstrokeadjust",
                6 => "setoverprint",
                7 => "setgray",
                8 => "setfillgray",
                9 => "setstrokegray",
                10 => "setfillalpha",
                11 => "setstrokealpha",
                12 => "settextrendermode",
                13 => "setblendmode",
                14 => "setsoftmask",
                15 => "showshading",
                _ => "begingroup",
            };
            parts.push(op.to_string());
            depth -= 1;
        } else if choice < 88 && depth >= 3 {
            let op = match rng.below(3) {
                0 => "setrgbcolor",
                1 => "setfillrgbcolor",
                _ => "setstrokergbcolor",
            };
            parts.push(op.to_string());
            depth -= 3;
        } else if choice < 89 && depth >= 4 {
            let op = match rng.below(3) {
                0 => "setcmykcolor",
                1 => "setfillcmykcolor",
                _ => "setstrokecmykcolor",
            };
            parts.push(op.to_string());
            depth -= 4;
        } else if choice < 90 && depth >= 2 {
            parts.push(
                if rng.below(2) == 0 {
                    "moveto"
                } else {
                    "lineto"
                }
                .to_string(),
            );
            depth -= 2;
        } else if choice < 92 && depth >= 6 {
            parts.push("curveto".to_string());
            depth -= 6;
        } else if choice < 93 && depth >= 4 {
            parts.push("rect".to_string());
            depth -= 4;
        } else if choice < 95 {
            let op = match rng.below(12) {
                0 => "newpath",
                1 => "closepath",
                2 => "fill",
                3 => "eofill",
                4 => "stroke",
                5 => "clip",
                6 => "eoclip",
                7 => "fillstroke",
                8 => "eofillstroke",
                9 => "clearsoftmask",
                10 => "endgroup",
                _ => "newpath",
            };
            parts.push(op.to_string());
        } else if choice < 98 && depth >= 1 {
            let body = unary_body(rng);
            parts.push(format!("dup 0 gt {{ {body} }} if"));
        } else if choice < 99 && depth >= 1 {
            let even = unary_body(rng);
            let odd = unary_body(rng);
            parts.push(format!("dup 0 gt {{ {even} }} {{ {odd} }} ifelse"));
        } else if depth >= 1 {
            let count = 1 + rng.below(3);
            let body = unary_body(rng);
            parts.push(format!("{count} {{ {body} }} repeat"));
        } else {
            parts.push(format!("{}", rng.constant()));
            depth += 1;
        }
    }
    if depth == 0 {
        parts.push(format!("{}", rng.constant()));
        depth = 1;
    }
    (parts.join(" "), depth)
}

fn vm_eval(source: &str, inputs: &[f32], outputs: usize) -> Vec<f32> {
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let mut vm = Vm::new_type4();
    for value in inputs {
        vm.push(Value::Number(*value));
    }
    vm.push_compiled(program);
    assert_eq!(vm.run().expect("run"), RunOutcome::Completed);
    let numbers: Vec<f32> = vm.operands().iter().filter_map(Value::as_number).collect();
    let skip = numbers.len().saturating_sub(outputs);
    let mut out = numbers[skip..].to_vec();
    out.resize(outputs, 0.0);
    out
}

fn vm_eval_program(program: &PsProgram, inputs: &[f32], outputs: usize) -> Vec<f32> {
    let mut vm = Vm::new_type4();
    for value in inputs {
        vm.push(Value::Number(*value));
    }
    vm.push_compiled(Arc::new(program.clone()));
    assert_eq!(vm.run().expect("run"), RunOutcome::Completed);
    let numbers: Vec<f32> = vm.operands().iter().filter_map(Value::as_number).collect();
    let skip = numbers.len().saturating_sub(outputs);
    let mut out = numbers[skip..].to_vec();
    out.resize(outputs, 0.0);
    out
}

fn host_linker(engine: &wasmi::Engine) -> wasmi::Linker<()> {
    let mut linker = wasmi::Linker::new(engine);
    linker.func_wrap("env", "sin", |x: f32| x.sin()).unwrap();
    linker.func_wrap("env", "cos", |x: f32| x.cos()).unwrap();
    linker.func_wrap("env", "ln", |x: f32| x.ln()).unwrap();
    linker.func_wrap("env", "log", |x: f32| x.log10()).unwrap();
    linker.func_wrap("env", "exp", |x: f32| x.exp()).unwrap();
    linker
        .func_wrap("env", "atan2", |y: f32, x: f32| y.atan2(x))
        .unwrap();
    linker
        .func_wrap("env", "pow", |a: f32, b: f32| a.powf(b))
        .unwrap();
    linker
}

fn jit_eval(
    program: &torcular_content::ps_ir::PsProgram,
    source: &str,
    input_count: usize,
    outputs: usize,
    data: &[f32],
) -> Vec<f32> {
    let compiled = compile_ir(program, input_count, outputs)
        .unwrap_or_else(|error| panic!("compile IR case {source:?}: {error}"));
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .unwrap_or_else(|error| panic!("instantiate {source:?}: {error}"));
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let mut input_bytes = Vec::with_capacity(data.len() * 4);
    for value in data {
        input_bytes.extend_from_slice(&value.to_le_bytes());
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &input_bytes)
        .expect("write inputs");
    let count = (data.len() / input_count) as i32;
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, count),
        )
        .unwrap_or_else(|error| panic!("eval {source:?}: {error}")),
        0,
        "eval failed for {source:?}"
    );
    let mut output_bytes = vec![0u8; count as usize * outputs * 4];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut output_bytes)
        .expect("read outputs");
    output_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect()
}

fn vm_state_with_fonts(
    source: &str,
    mode: VmMode,
    fonts: &[(u32, FontMetrics)],
) -> (Vec<HostCommand>, Vec<f32>) {
    let tokens = parse_ps_program(source)
        .unwrap_or_else(|error| panic!("parse show source failed: {error:?}\nsource: {source}"));
    let program = compile_program(&tokens);
    let mut vm = match mode {
        VmMode::PostScript => Vm::<()>::default(),
        VmMode::Type4 => Vm::new_type4(),
    };
    for (id, metrics) in fonts {
        vm.define_font(*id, metrics.clone());
    }
    vm.push(Value::Number(0.0));
    vm.push_compiled(program);
    let outcome = vm.run().expect("run VM show program");
    assert!(
        matches!(outcome, RunOutcome::Completed | RunOutcome::PageBoundary),
        "unexpected VM outcome {outcome:?} for {source}"
    );
    let commands = vm.host_commands().to_vec();
    let host = HostRegister::ALL
        .iter()
        .map(|register| vm.read_host(*register))
        .collect();
    (commands, host)
}

fn jit_state_with_fonts(
    source: &str,
    mode: VmMode,
    fonts: &[(u32, FontMetrics)],
) -> (Vec<(u16, u16, [f32; 8])>, Vec<f32>) {
    let tokens = parse_ps_program(source).expect("parse show source");
    let program = compile_program(&tokens);
    let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, fonts)
        .unwrap_or_else(|error| panic!("compile show source {source}: {error}"));
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .unwrap_or_else(|error| panic!("instantiate {source}: {error}"));
    let memory = instance.get_memory(&store, "memory").expect("memory");
    for register in [ContextRegister::MatrixA, ContextRegister::MatrixD] {
        memory
            .write(
                &mut store,
                context_register_addr(0, register) as usize,
                &1.0f32.to_le_bytes(),
            )
            .unwrap();
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &0.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1),
        )
        .expect("eval"),
        0,
        "eval failed for {source} mode {mode:?}"
    );
    let mut word = [0u8; 4];
    memory
        .read(&store, host_command_count_addr(0) as usize, &mut word)
        .unwrap();
    let command_count = u32::from_le_bytes(word);
    let mut commands = Vec::with_capacity(command_count as usize);
    for index in 0..command_count {
        let base = host_command_addr(0, index) as usize;
        memory.read(&store, base, &mut word).unwrap();
        let header = u32::from_le_bytes(word);
        let opcode = (header & 0xffff) as u16;
        let argc = (header >> 16) as u16;
        let mut args = [0.0f32; 8];
        for (slot, value) in args.iter_mut().enumerate() {
            let mut bytes = [0u8; 4];
            memory
                .read(&store, base + 4 + slot * 4, &mut bytes)
                .unwrap();
            *value = f32::from_le_bytes(bytes);
        }
        commands.push((opcode, argc, args));
    }
    let host = HostRegister::ALL
        .iter()
        .map(|register| {
            let mut bytes = [0u8; 4];
            memory
                .read(
                    &store,
                    host_register_addr(0, *register) as usize,
                    &mut bytes,
                )
                .unwrap();
            f32::from_le_bytes(bytes)
        })
        .collect();
    (commands, host)
}

fn vm_image_state_with_input(
    source: &str,
    mode: VmMode,
    input: f32,
) -> (Vec<HostCommand>, Vm<()>, Vec<f32>) {
    let tokens = parse_ps_program(source)
        .unwrap_or_else(|error| panic!("parse image source failed: {error:?}\nsource: {source}"));
    let program = compile_program(&tokens);
    let mut vm = match mode {
        VmMode::PostScript => Vm::<()>::default(),
        VmMode::Type4 => Vm::new_type4(),
    };
    vm.push(Value::Number(input));
    vm.push_compiled(program);
    let outcome = vm.run().expect("run VM image program");
    assert!(
        matches!(outcome, RunOutcome::Completed | RunOutcome::PageBoundary),
        "unexpected VM outcome {outcome:?} for {source}"
    );
    let commands = vm.host_commands().to_vec();
    let host = HostRegister::ALL
        .iter()
        .map(|register| vm.read_host(*register))
        .collect();
    (commands, vm, host)
}

fn jit_image_state_with_input(
    source: &str,
    mode: VmMode,
    input: f32,
) -> (Vec<(u16, u16, [f32; 8])>, Vec<f32>, Vec<(u32, ImageSpec)>) {
    let tokens = parse_ps_program(source).expect("parse image source");
    let program = compile_program(&tokens);
    let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
        .unwrap_or_else(|error| panic!("compile image source {source}: {error}"));
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .unwrap_or_else(|error| panic!("instantiate {source}: {error}"));
    let memory = instance.get_memory(&store, "memory").expect("memory");
    for register in [ContextRegister::MatrixA, ContextRegister::MatrixD] {
        memory
            .write(
                &mut store,
                context_register_addr(0, register) as usize,
                &1.0f32.to_le_bytes(),
            )
            .unwrap();
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &input.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1),
        )
        .expect("eval"),
        0,
        "eval failed for {source} mode {mode:?}"
    );
    let mut word = [0u8; 4];
    memory
        .read(&store, host_command_count_addr(0) as usize, &mut word)
        .unwrap();
    let command_count = u32::from_le_bytes(word);
    let mut commands = Vec::with_capacity(command_count as usize);
    for index in 0..command_count {
        let base = host_command_addr(0, index) as usize;
        memory.read(&store, base, &mut word).unwrap();
        let header = u32::from_le_bytes(word);
        let opcode = (header & 0xffff) as u16;
        let argc = (header >> 16) as u16;
        let mut args = [0.0f32; 8];
        for (slot, value) in args.iter_mut().enumerate() {
            let mut bytes = [0u8; 4];
            memory
                .read(&store, base + 4 + slot * 4, &mut bytes)
                .unwrap();
            *value = f32::from_le_bytes(bytes);
        }
        commands.push((opcode, argc, args));
    }
    let host = HostRegister::ALL
        .iter()
        .map(|register| {
            let mut bytes = [0u8; 4];
            memory
                .read(
                    &store,
                    host_register_addr(0, *register) as usize,
                    &mut bytes,
                )
                .unwrap();
            f32::from_le_bytes(bytes)
        })
        .collect();
    (commands, host, compiled.images)
}

fn assert_image_state_matches(source: &str, mode: VmMode, input: f32, case: usize) {
    let (vm_commands, vm, vm_host) = vm_image_state_with_input(source, mode, input);
    let (jit_commands, jit_host, images) = jit_image_state_with_input(source, mode, input);
    let ids: Vec<u32> = images.iter().map(|(id, _)| *id).collect();
    assert!(
        ids.windows(2).all(|pair| pair[0] < pair[1]),
        "case {case} mode {mode:?} image ids not strictly increasing: {ids:?}\nsource: {source}"
    );
    assert_eq!(
        jit_commands.len(),
        vm_commands.len(),
        "case {case} mode {mode:?} command count\nsource: {source}"
    );
    for (index, (vm_command, jit_command)) in
        vm_commands.iter().zip(jit_commands.iter()).enumerate()
    {
        assert_eq!(
            jit_command.0, vm_command.opcode,
            "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
        );
        if vm_command.opcode == torcular_content::ps_vm::HostCommandOpcode::ShowImage as u16 {
            let vm_id = vm_command.args[0] as u32;
            let jit_id = jit_command.2[0] as u32;
            let jit_spec = images
                .iter()
                .find(|(id, _)| *id == jit_id)
                .map(|(_, spec)| spec)
                .unwrap_or_else(|| panic!("missing baked image id {jit_id} for {source}"));
            let vm_spec = vm
                .image_spec(vm_id)
                .unwrap_or_else(|| panic!("missing VM image id {vm_id} for {source}"));
            assert_eq!(
                jit_spec, vm_spec,
                "case {case} mode {mode:?} command {index} image spec\nsource: {source}"
            );
            assert_eq!(
                (1..8)
                    .map(|slot| jit_command.2[slot].to_bits())
                    .collect::<Vec<_>>(),
                (1..8)
                    .map(|slot| vm_command.args[slot].to_bits())
                    .collect::<Vec<_>>(),
                "case {case} mode {mode:?} command {index} image matrix\nsource: {source}"
            );
        } else {
            assert_eq!(
                jit_command.2.map(f32::to_bits),
                vm_command.args.map(f32::to_bits),
                "case {case} mode {mode:?} command {index} args\nsource: {source}"
            );
        }
    }
    for (register, (vm_value, jit_value)) in HostRegister::ALL
        .iter()
        .zip(vm_host.iter().zip(jit_host.iter()))
    {
        assert_eq!(
            jit_value.to_bits(),
            vm_value.to_bits(),
            "case {case} mode {mode:?} register {register:?}\nsource: {source}"
        );
    }
}

fn runtime_setfont_command(rng: &mut Rng, target: u32, code: u32) -> String {
    match rng.below(9) {
        0 => format!("{target} 0 add setfont"),
        1 => format!("/__fs << /FontId {target} /CodeBytes {code} >> def /__fs load setfont"),
        2 => format!("/__fs << /FontId {target} /CodeLength {code} >> def /__fs load setfont"),
        3 => format!("[<< /FontId {target} /CodeBytes {code} >>] 0 get setfont"),
        4 => format!("{target} /setfont exec"),
        5 => format!(
            "1 dict begin /FontId {target} def /CodeBytes {code} def currentdict end setfont"
        ),
        6 => format!(
            "/__fs << /FontId {target} /CodeBytes {code} /CodeLength {} >> def /__fs load setfont",
            3 - code.min(2)
        ),
        7 => format!("/__p {{ {target} 0 add setfont }} def /__p load exec"),
        _ => format!("/__fs << /FontId /x /CodeBytes {code} >> def /__fs load setfont"),
    }
}

fn random_hex_string(rng: &mut Rng) -> String {
    let length = rng.below(8);
    let mut bytes = Vec::with_capacity(length);
    for _ in 0..length {
        bytes.push((rng.next() & 0xff) as u8);
    }
    hex_string(&bytes)
}

fn hex_string(bytes: &[u8]) -> String {
    let mut out = String::from("<");
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out.push('>');
    out
}

fn close(a: f32, b: f32) -> bool {
    if a.is_nan() && b.is_nan() {
        return true;
    }
    if a == b {
        return true;
    }
    let scale = 1.0 + a.abs().max(b.abs());
    (a - b).abs() <= 1e-4 * scale
}

#[test]
fn vm_and_jit_agree_on_generated_type4_programs() {
    let mut rng = Rng(0x5eed_1234_abcd_ef01);
    let base_values = [0.0f32, 1.0, -2.0, 3.5, -0.5, 2.25, -4.0, 0.75];
    const ROWS: usize = 4;
    for case in 0..96 {
        let inputs = 1 + rng.below(4);
        let (source, outputs) = generate(&mut rng, inputs);
        let tokens = parse_ps_program(&source).unwrap_or_else(|error| {
            panic!("case {case} parse failed: {error:?}\nsource: {source}")
        });
        let program = compile_program(&tokens);
        let mut data = Vec::with_capacity(ROWS * inputs);
        for row in 0..ROWS {
            for column in 0..inputs {
                data.push(base_values[(row * 3 + column) % base_values.len()]);
            }
        }
        let expected: Vec<f32> = data
            .chunks_exact(inputs)
            .flat_map(|row| vm_eval(&source, row, outputs))
            .collect();
        let actual = jit_eval(&program, &source, inputs, outputs, &data);
        assert_eq!(
            expected.len(),
            actual.len(),
            "case {case} output length mismatch\nsource: {source}"
        );
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "case {case} sample output {index}: vm={left:?} jit={right:?}\nsource: {source}\ninputs: {inputs}, outputs: {outputs}\nvm all: {expected:?}\njit all: {actual:?}"
            );
        }
    }
}

#[test]
fn equality_saturated_ir_matches_vm_and_jit() {
    let mut rng = Rng(0x0e6a_9a17_5eed_beef);
    let base_values = [0.0f32, 1.0, -2.0, 3.5, -0.5, 2.25, -4.0, 0.75];
    const ROWS: usize = 3;
    let mut optimized_cases = 0usize;
    let mut saved_instructions = 0usize;
    for case in 0..64 {
        let inputs = 1 + rng.below(4);
        let (source, outputs) = generate(&mut rng, inputs);
        let tokens = parse_ps_program(&source).unwrap_or_else(|error| {
            panic!("case {case} parse failed: {error:?}\nsource: {source}")
        });
        let program = compile_program(&tokens);
        let (optimized, stats) = optimize_program(&program);
        assert!(
            stats.instructions_after <= stats.instructions_before,
            "case {case} optimizer grew IR\nsource: {source}\nbefore={} after={}",
            stats.instructions_before,
            stats.instructions_after
        );
        if stats.windows_rewritten > 0 {
            optimized_cases += 1;
            saved_instructions += stats.instructions_before - stats.instructions_after;
        }
        let mut data = Vec::with_capacity(ROWS * inputs);
        for row in 0..ROWS {
            for column in 0..inputs {
                data.push(base_values[(row * 3 + column) % base_values.len()]);
            }
        }
        let expected: Vec<f32> = data
            .chunks_exact(inputs)
            .flat_map(|row| vm_eval(&source, row, outputs))
            .collect();
        let vm_optimized: Vec<f32> = data
            .chunks_exact(inputs)
            .flat_map(|row| vm_eval_program(&optimized, row, outputs))
            .collect();
        let jit_optimized = jit_eval(&optimized, &source, inputs, outputs, &data);
        assert_eq!(
            expected.len(),
            vm_optimized.len(),
            "case {case} vm length\nsource: {source}"
        );
        assert_eq!(
            expected.len(),
            jit_optimized.len(),
            "case {case} jit length\nsource: {source}"
        );
        for index in 0..expected.len() {
            assert!(
                close(expected[index], vm_optimized[index]),
                "case {case} optimized-vm output {index}: original={:?} optimized={:?}\nsource: {source}",
                expected[index],
                vm_optimized[index]
            );
            assert!(
                close(expected[index], jit_optimized[index]),
                "case {case} optimized-jit output {index}: original={:?} jit={:?}\nsource: {source}",
                expected[index],
                jit_optimized[index]
            );
        }
    }
    assert!(optimized_cases > 0, "fuzz corpus never exercised a rewrite");
    assert!(saved_instructions > 0, "fuzz corpus saved no instructions");
}

#[test]
fn vm_handles_constructs_the_jit_rejects() {
    // Literal `exec` over a known non-procedure still falls back; executable
    // dynamic names now compile and resolve at runtime.
    for source in ["{ 1 exec }"] {
        let tokens = parse_ps_program(source).expect("parse");
        let program = compile_program(&tokens);
        let mut vm = Vm::new_type4();
        vm.push_compiled(program.clone());
        assert_eq!(vm.run().expect("run"), RunOutcome::Completed);
        assert!(
            compile_ir(&program, 1, 1).is_err(),
            "expected JIT rejection for {source}"
        );
    }
    for source in ["{ (abc) pop 1 }", "{ /name pop 1 }"] {
        let tokens = parse_ps_program(source).expect("parse");
        let program = compile_program(&tokens);
        let mut vm = Vm::new_type4();
        vm.push_compiled(program.clone());
        assert_eq!(vm.run().expect("run"), RunOutcome::Completed);
        assert!(vm
            .operands()
            .iter()
            .any(|value| value.as_number() == Some(1.0)));
        assert!(
            compile_ir(&program, 1, 1).is_ok(),
            "expected JIT support for {source}"
        );
    }
    let tokens = parse_ps_program("{ xyz }").expect("parse");
    let program = compile_program(&tokens);
    assert!(compile_ir(&program, 1, 1).is_ok());
}

#[test]
fn vm_and_jit_agree_on_dynamic_stack_ops() {
    let cases: &[(&str, usize, usize, &[f32])] = &[
        ("{copy}", 3, 4, &[7.0, 8.0, 2.0]),
        ("{copy}", 3, 2, &[7.0, 8.0, 0.0]),
        ("{copy}", 3, 2, &[7.0, 8.0, 5.0]),
        ("{index}", 3, 3, &[7.0, 8.0, 1.0]),
        ("{index}", 3, 2, &[7.0, 8.0, 5.0]),
        ("{copy add add}", 3, 2, &[7.0, 8.0, 2.0]),
        ("{copy exch pop}", 3, 3, &[7.0, 8.0, 2.0]),
        ("{copy clear 5}", 3, 1, &[7.0, 8.0, 2.0]),
        ("{index dup mul}", 3, 3, &[7.0, 8.0, 1.0]),
    ];
    for (source, inputs, outputs, data) in cases {
        let tokens = parse_ps_program(source).expect("parse");
        let program = compile_program(&tokens);
        let expected: Vec<f32> = data
            .chunks_exact(*inputs)
            .flat_map(|row| vm_eval(source, row, *outputs))
            .collect();
        let actual = jit_eval(&program, source, *inputs, *outputs, data);
        assert_eq!(expected.len(), actual.len(), "source: {source}");
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "source: {source} output {index}: vm={left:?} jit={right:?}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_tagged_data_structures_and_save_restore() {
    let cases: &[(&str, usize, usize, &[f32])] = &[
        ("{/x 5 def /x load}", 1, 1, &[0.0]),
        ("{/x 1 def /x 2 store /x load}", 1, 1, &[0.0]),
        ("{(abc) length}", 1, 1, &[0.0]),
        ("{/hello length}", 1, 1, &[0.0]),
        ("{(abc) 0 get}", 1, 1, &[0.0]),
        ("{[10 20 30] dup 1 get exch 0 get add}", 1, 1, &[0.0]),
        (
            "{<< /a 4 /b 5 >> dup /a get exch /b get add}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/d 1 dict def /d load /a 3 put /d load /a get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/d 1 dict def /d load /a 3 put /d load /a known}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/d 1 dict def /d load /a 3 put /d load /a undef /d load /a known}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/d 1 dict def /d load /a 1 put /d load maxlength}",
            1,
            1,
            &[0.0],
        ),
        ("{3 dict maxlength}", 1, 1, &[0.0]),
        ("{<< >> maxlength}", 1, 1, &[0.0]),
        (
            "{3 dict dup /a 1 put dup /b 2 put maxlength}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/d 3 dict def /d load /a 1 put /d load maxlength}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/d 2 dict def save /d load /a 1 put /d load maxlength exch restore /d load maxlength}",
            1,
            2,
            &[0.0],
        ),
        (
            "{1 dict begin countdictstack end countdictstack}",
            1,
            2,
            &[0.0],
        ),
        (
            "{1 dict begin cleardictstack countdictstack}",
            1,
            1,
            &[0.0],
        ),
        ("{/a 1 def /a where pop pop 4}", 1, 1, &[0.0]),
        ("{/missing where pop 5}", 1, 1, &[0.0]),
        ("{/n /abc def /n load length}", 1, 1, &[0.0]),
        ("{/a 1 def /a where pop /a known}", 1, 1, &[0.0]),
        ("{/a 1 def currentdict /a known}", 1, 1, &[0.0]),
        (
            "{/a 1 def save /a 2 store save /a 3 store restore /a load exch restore /a load}",
            1,
            2,
            &[0.0],
        ),
        (
            "{/a 1 def save pop /a 2 store 1 restore /a load}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/a 2 array def /b /a load def /b load 0 7 put /a load 0 get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/a 1 array def /a load 0 /a load put /a load 0 get 0 get length}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/d 1 dict def /d load /self /d load put /d load /self get /self get /self known}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/s (abc) def /s load 1 90 put /s load 1 get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/a 1 def save /a 9 store /a load exch restore /a load}",
            1,
            2,
            &[0.0],
        ),
        (
            "{/a 2 array def /a load 0 5 put save /a load 0 9 put /a load 0 get exch restore /a load 0 get}",
            1,
            2,
            &[0.0],
        ),
        (
            "{/s (abc) def save /s load 0 65 put /s load 0 get exch restore /s load 0 get}",
            1,
            2,
            &[0.0],
        ),
        (
            "{/a 1 def /d 1 dict def save /d load begin /z 3 def end restore /d load /z known /a load}",
            1,
            2,
            &[0.0],
        ),
        (
            "{/a 1 array def /a load 0 /a load put /a load 0 get 0 get length}",
            1,
            1,
            &[0.0, 0.0],
        ),
    ];
    for (source, inputs, outputs, data) in cases {
        let tokens = parse_ps_program(source)
            .unwrap_or_else(|error| panic!("parse failed: {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let expected: Vec<f32> = data
            .chunks_exact(*inputs)
            .flat_map(|row| vm_eval(source, row, *outputs))
            .collect();
        let actual = jit_eval(&program, source, *inputs, *outputs, data);
        assert_eq!(
            expected.len(),
            actual.len(),
            "output length mismatch\nsource: {source}"
        );
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "source: {source} output {index}: vm={left:?} jit={right:?}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_runtime_procedures() {
    let mut rng = Rng(0x1a2b_3c4d_5e6f_7788);
    let bodies = ["1 add", "2 mul", "3 sub", "neg abs", "dup mul", "abs 2 mul"];
    let base_values = [0.0f32, 1.0, -2.0, 3.5, -0.5, 2.25];
    const CASES: usize = 96;
    const ROWS: usize = 3;
    for case in 0..CASES {
        let first = bodies[rng.below(bodies.len())];
        let second = bodies[rng.below(bodies.len())];
        let index = rng.below(2);
        let source = match rng.below(7) {
            0 => format!("/p {{ {first} }} def /p load exec"),
            1 => format!("[{{ {first} }}] 0 get exec"),
            2 => format!("/d 1 dict def /d load /p {{ {first} }} put /d load /p get exec"),
            3 => format!("/p {{ {first} }} def /p load dup pop exec"),
            4 => format!(
                "/p {{ {first} }} def /q {{ {second} }} def dup 0 gt /p load /q load ifelse"
            ),
            5 => format!("/p {{ {first} }} def /p load bind exec"),
            _ => format!("[{{ {first} }} {{ {second} }}] {index} get exec"),
        };
        let tokens = parse_ps_program(&source)
            .unwrap_or_else(|error| panic!("case {case} parse {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let mut data = Vec::with_capacity(ROWS);
        for row in 0..ROWS {
            data.push(base_values[(row * 2 + case) % base_values.len()]);
        }
        let expected: Vec<f32> = data
            .iter()
            .flat_map(|value| vm_eval(&source, &[*value], 1))
            .collect();
        let actual = jit_eval(&program, &source, 1, 1, &data);
        assert_eq!(
            expected.len(),
            actual.len(),
            "case {case} length\nsource: {source}"
        );
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "case {case} sample {index}: vm={left:?} jit={right:?}\nsource: {source}"
            );
        }
    }
}

fn vm_eval_allow_page_boundary(source: &str, inputs: &[f32], outputs: usize) -> Vec<f32> {
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let mut vm = Vm::new_type4();
    for value in inputs {
        vm.push(Value::Number(*value));
    }
    vm.push_compiled(program);
    let outcome = vm.run().expect("run");
    assert!(
        matches!(outcome, RunOutcome::Completed | RunOutcome::PageBoundary),
        "unexpected VM outcome {outcome:?}"
    );
    let numbers: Vec<f32> = vm.operands().iter().filter_map(Value::as_number).collect();
    let skip = numbers.len().saturating_sub(outputs);
    let mut out = numbers[skip..].to_vec();
    out.resize(outputs, 0.0);
    out
}

fn jit_status(
    source: &str,
    inputs: usize,
    outputs: usize,
    data: &[f32],
    mode: VmMode,
) -> (i32, Vec<f32>) {
    assert_eq!(data.len() % inputs, 0);
    let compiled = compile_with_mode(source, inputs, outputs, MemoryMode::Owned, mode)
        .expect("compile status source");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let mut input_bytes = Vec::with_capacity(data.len() * 4);
    for value in data {
        input_bytes.extend_from_slice(&value.to_le_bytes());
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &input_bytes)
        .expect("write inputs");
    let count = (data.len() / inputs) as i32;
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    let status = eval
        .call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, count),
        )
        .expect("eval call");
    let mut output_bytes = vec![0u8; count as usize * outputs * 4];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut output_bytes)
        .expect("read outputs");
    let values = output_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    (status, values)
}

#[test]
fn vm_and_jit_agree_on_generated_control_procedures() {
    let mut rng = Rng(0x5a5a_1234_9876_4321);
    let bodies = ["1 add", "2 mul", "3 sub", "neg abs", "dup mul"];
    let base_values = [0.0f32, 1.0, -2.0, 3.5, -0.5, 2.25, -4.0, 0.75];
    for case in 0..64 {
        let body = bodies[rng.below(bodies.len())];
        let input = base_values[rng.below(base_values.len())];
        let (source, outputs) = match rng.below(6) {
            0 => {
                let count = rng.below(7) as i32 - 2;
                (
                    format!(
                        "/p {{ dup 0 gt {{ 1 sub }} {{ exit }} ifelse }} def {count} /p load loop"
                    ),
                    1,
                )
            }
            1 => {
                let current = rng.below(3) as i32;
                let limit = current + 1 + rng.below(3) as i32;
                (
                    format!("/p {{ {body} }} def {current} 1 {limit} /p load for"),
                    4,
                )
            }
            2 => {
                let values: Vec<String> = (0..3)
                    .map(|_| format!("{}", rng.below(9) as i32 - 4))
                    .collect();
                (
                    format!("/p {{ {body} }} def [{}] /p load forall", values.join(" ")),
                    4,
                )
            }
            3 => (
                "/acc 0 def /p { dup 2 eq { pop exit } if /acc acc add def } def 1 1 5 /p load for acc exch pop"
                    .to_string(),
                1,
            ),
            4 => (
                "/acc 0 def /p { dup 2 eq { pop exit } if /acc acc add def } def [1 2 3] /p load forall acc exch pop"
                    .to_string(),
                1,
            ),
            _ => (format!("/p {{ {body} }} def /p load stopped"), 2),
        };
        let tokens = parse_ps_program(&source)
            .unwrap_or_else(|error| panic!("case {case} parse {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let expected = vm_eval(&source, &[input], outputs);
        let actual = jit_eval(&program, &source, 1, outputs, &[input]);
        assert_eq!(expected.len(), actual.len(), "case {case} source {source}");
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "case {case} output {index}: vm={left:?} jit={right:?}\nsource: {source}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_showpage_procedures() {
    let mut rng = Rng(0xfeed_0bad_1234_5678);
    let bodies = ["1 add", "2 mul", "neg", "abs"];
    let base_values = [0.0f32, 1.0, -2.0, 3.5, -0.5, 2.25];
    for case in 0..32 {
        let value = base_values[rng.below(base_values.len())];
        let body = bodies[rng.below(bodies.len())];
        let source = format!("/p {{ {value} {body} showpage }} def /p load exec");
        let tokens = parse_ps_program(&source)
            .unwrap_or_else(|error| panic!("case {case} parse {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let expected = vm_eval_allow_page_boundary(&source, &[0.0], 1);
        let actual = jit_eval(&program, &source, 1, 1, &[0.0]);
        assert_eq!(expected.len(), actual.len(), "case {case} source {source}");
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "case {case} output {index}: vm={left:?} jit={right:?}\nsource: {source}"
            );
        }
    }
}

#[test]
fn fuzz_runtime_procedure_error_statuses() {
    let mut rng = Rng(0x0bad_5eed_dead_beef);
    for case in 0..24 {
        let count = rng.below(JIT_HOST_COMMAND_CAPACITY as usize + 40) as u32;
        let source = format!("/p {{{count} {{1 setlinewidth}} repeat}} def /p load exec");
        let (status, _) = jit_status(&source, 1, 1, &[0.0], VmMode::PostScript);
        let expected = if count > JIT_HOST_COMMAND_CAPACITY {
            EVAL_ERROR_COMMAND_QUEUE
        } else {
            0
        };
        assert_eq!(
            status, expected,
            "case {case} count {count}\nsource: {source}"
        );
    }
    let (status, _) = jit_status(
        "{/p { /p load exec } def /p load exec}",
        1,
        1,
        &[0.0],
        VmMode::PostScript,
    );
    assert_eq!(status, EVAL_ERROR_RECURSION_DEPTH);
}

#[test]
fn vm_and_jit_agree_on_dynamic_names_and_forall_mutation() {
    let mut rng = Rng(0xdead_1ee7_2024_600d);
    let bodies = ["1 add", "2 mul", "3 sub", "neg abs"];
    let base_values = [0.0f32, 1.0, -2.0, 3.5, -0.5, 2.25, -4.0, 0.75];
    for case in 0..48 {
        let body = bodies[rng.below(bodies.len())];
        let value = rng.below(9) as i32 - 4;
        let source = match rng.below(7) {
            0 => format!("/foo {{ {body} }} def foo"),
            1 => format!("/foo {value} def foo"),
            2 => format!("/n /foo def /foo {{ {body} }} def /n load exec"),
            3 => format!("/n /foo def /foo {value} def /n load exec"),
            4 => format!("/n /foo def /foo {value} def /n load load"),
            5 => format!("/n /add def {} {} /n load exec", value, value),
            _ => format!("/p {{ foo }} def /foo {value} def /p load exec"),
        };
        let tokens = parse_ps_program(&source)
            .unwrap_or_else(|error| panic!("case {case} parse {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let input = base_values[rng.below(base_values.len())];
        let expected = vm_eval(&source, &[input], 1);
        let actual = jit_eval(&program, &source, 1, 1, &[input]);
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "name case {case} output {index}: vm={left:?} jit={right:?}\nsource: {source}"
            );
        }
    }

    for case in 0..48 {
        let first = rng.below(9) as i32 - 4;
        let second = rng.below(9) as i32 - 4;
        let third = rng.below(9) as i32 - 4;
        let target = 1 + rng.below(2);
        let replacement = rng.below(50) as i32 + 20;
        let source = match rng.below(3) {
            0 => format!(
                "/a [{first} {second} {third}] def /p {{ dup {first} eq {{ /a load {target} {replacement} put }} if }} def /a load /p load forall"
            ),
            1 => format!(
                "/s (abc) def /p {{ dup 65 eq {{ /s load 2 {replacement} put }} if }} def /s load /p load forall"
            ),
            _ => format!(
                "/d << /a {first} /b {second} /c {third} >> def /p {{ dup {first} eq {{ /d load /c {replacement} put }} if exch pop }} def /d load /p load forall"
            ),
        };
        let tokens = parse_ps_program(&source)
            .unwrap_or_else(|error| panic!("case {case} parse {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let expected = vm_eval(&source, &[0.0], 3);
        let actual = jit_eval(&program, &source, 1, 3, &[0.0]);
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "forall case {case} output {index}: vm={left:?} jit={right:?}\nsource: {source}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_show_programs() {
    let mut rng = Rng(0x5a0e_7e57_f00d_1234);
    for case in 0..48 {
        let shape = 1 + rng.below(4) as u8;
        let vertical = shape >= 3 && rng.below(4) == 0;
        let font_id = 1 + rng.below(3) as u32;
        let count = if shape == 1 { 256 } else { 65_536 };
        let default_width = if rng.below(3) == 0 { 0.0 } else { 0.5 };
        let mut widths = vec![default_width; count];
        for _ in 0..12 {
            let code = rng.below(count);
            widths[code] = (rng.below(9) as f32 - 2.0) * 0.25;
        }
        let metrics = if shape <= 2 {
            FontMetrics::new_with_code_bytes(widths, default_width, shape)
        } else {
            FontMetrics::new_with_encoding(widths, default_width, shape, vertical)
        };
        let fonts = vec![(font_id, metrics)];

        let length = rng.below(8);
        let mut bytes = Vec::with_capacity(length);
        for _ in 0..length {
            bytes.push((rng.next() & 0xff) as u8);
        }
        let chosen_font = if rng.below(5) == 0 { 9 } else { font_id };
        let wrap_proc = rng.below(3) == 0;
        let font_command = if !wrap_proc && rng.below(3) == 0 && chosen_font == font_id {
            match rng.below(3) {
                0 => format!("{chosen_font} setfont"),
                1 => format!("<< /FontId {chosen_font} >> setfont"),
                _ => format!(
                    "<< /FontId {chosen_font} /CodeBytes {} >> setfont",
                    1 + rng.below(2)
                ),
            }
        } else {
            format!("{chosen_font} setfontid")
        };
        let mut parts = vec![
            font_command,
            format!("{} setfontsize", 1 + rng.below(30)),
            format!("{} setcharspacing", rng.below(5) as i32 - 1),
            format!("{} setwordspacing", rng.below(7)),
            format!("{} sethorizontalscale", 50 + rng.below(120)),
            format!(
                "{} {} {} {} {} {} settextmatrix",
                1 + rng.below(3) as i32 - 2,
                rng.below(5) as i32 - 2,
                rng.below(5) as i32 - 2,
                1 + rng.below(3) as i32 - 2,
                10 + rng.below(40),
                20 + rng.below(40),
            ),
        ];
        let saved = rng.below(2) == 0;
        if saved {
            parts.push("gsave".to_string());
            parts.push(format!("{} setfontsize", 2 + rng.below(20)));
            parts.push(format!("{} setcharspacing", rng.below(4) as i32 - 1));
            parts.push(format!("{} sethorizontalscale", 25 + rng.below(150)));
        }
        parts.push(format!("{} show", hex_string(&bytes)));
        if saved {
            parts.push("grestore".to_string());
        }
        if rng.below(2) == 0 {
            parts.push(format!("{} show", hex_string(&bytes)));
        }
        let body = parts.join(" ");
        let source = if wrap_proc {
            format!("/p {{ {body} }} def /p load exec")
        } else {
            body
        };

        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (vm_commands, vm_host) = vm_state_with_fonts(&source, mode, &fonts);
            let (jit_commands, jit_host) = jit_state_with_fonts(&source, mode, &fonts);
            assert_eq!(
                jit_commands.len(),
                vm_commands.len(),
                "case {case} mode {mode:?} shape {shape} command count\nsource: {source}"
            );
            for (index, (vm_command, jit_command)) in
                vm_commands.iter().zip(jit_commands.iter()).enumerate()
            {
                assert_eq!(
                    jit_command.0, vm_command.opcode,
                    "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
                );
                assert_eq!(
                    jit_command.2.map(f32::to_bits),
                    vm_command.args.map(f32::to_bits),
                    "case {case} mode {mode:?} command {index} args\nsource: {source}\nvm: {vm_command:?}\njit: {jit_command:?}"
                );
            }
            for (register, (vm_value, jit_value)) in HostRegister::ALL
                .iter()
                .zip(vm_host.iter().zip(jit_host.iter()))
            {
                assert_eq!(
                    jit_value.to_bits(),
                    vm_value.to_bits(),
                    "case {case} mode {mode:?} register {register:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_runtime_setfont_programs() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for case in 0..72 {
        let shape = 1 + rng.below(4) as u8;
        let vertical = shape >= 3 && rng.below(4) == 0;
        let font_id = 1 + rng.below(3) as u32;
        let count = if shape == 1 { 256 } else { 65_536 };
        let default_width = if rng.below(3) == 0 { 0.0 } else { 0.5 };
        let mut widths = vec![default_width; count];
        for _ in 0..12 {
            let code = rng.below(count);
            widths[code] = (rng.below(9) as f32 - 2.0) * 0.25;
        }
        let metrics = if shape <= 2 {
            FontMetrics::new_with_code_bytes(widths, default_width, shape)
        } else {
            FontMetrics::new_with_encoding(widths, default_width, shape, vertical)
        };
        let fonts = vec![(font_id, metrics)];
        let chosen_font = if rng.below(6) == 0 {
            1 + font_id + rng.below(5) as u32
        } else {
            font_id
        };

        let mut parts = vec![
            format!("{} setfontsize", 1 + rng.below(30)),
            format!("{} setcharspacing", rng.below(5) as i32 - 1),
            format!("{} setwordspacing", rng.below(7)),
            format!("{} sethorizontalscale", 50 + rng.below(120)),
            format!(
                "{} {} {} {} {} {} settextmatrix",
                1 + rng.below(3) as i32 - 2,
                rng.below(5) as i32 - 2,
                rng.below(5) as i32 - 2,
                1 + rng.below(3) as i32 - 2,
                10 + rng.below(40),
                20 + rng.below(40),
            ),
        ];
        let code_first = match rng.below(5) {
            0 => 3,
            _ => 1 + rng.below(2) as u32,
        };
        parts.push(runtime_setfont_command(&mut rng, chosen_font, code_first));
        parts.push(format!("{} show", random_hex_string(&mut rng)));
        if rng.below(4) != 0 {
            let code_second = 1 + rng.below(2) as u32;
            parts.push(runtime_setfont_command(&mut rng, chosen_font, code_second));
            parts.push(format!("{} show", random_hex_string(&mut rng)));
        }
        if rng.below(3) == 0 {
            let code_saved = 1 + rng.below(2) as u32;
            parts.push("gsave".to_string());
            parts.push(runtime_setfont_command(&mut rng, chosen_font, code_saved));
            parts.push(format!("{} show", random_hex_string(&mut rng)));
            parts.push("grestore".to_string());
            parts.push(format!("{} show", random_hex_string(&mut rng)));
        }
        let source = parts.join(" ");

        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (vm_commands, vm_host) = vm_state_with_fonts(&source, mode, &fonts);
            let (jit_commands, jit_host) = jit_state_with_fonts(&source, mode, &fonts);
            assert_eq!(
                jit_commands.len(),
                vm_commands.len(),
                "case {case} mode {mode:?} shape {shape} command count\nsource: {source}"
            );
            for (index, (vm_command, jit_command)) in
                vm_commands.iter().zip(jit_commands.iter()).enumerate()
            {
                assert_eq!(
                    jit_command.0, vm_command.opcode,
                    "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
                );
                assert_eq!(
                    jit_command.2.map(f32::to_bits),
                    vm_command.args.map(f32::to_bits),
                    "case {case} mode {mode:?} command {index} args\nsource: {source}\nvm: {vm_command:?}\njit: {jit_command:?}"
                );
            }
            for (register, (vm_value, jit_value)) in HostRegister::ALL
                .iter()
                .zip(vm_host.iter().zip(jit_host.iter()))
            {
                assert_eq!(
                    jit_value.to_bits(),
                    vm_value.to_bits(),
                    "case {case} mode {mode:?} register {register:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_showimageid_programs() {
    let mut rng = Rng(0x1a3e_6701_2b4c_5d6e);
    for case in 0..32 {
        let image_id = rng.below(12) as i32 - 1;
        let matrix = [
            (rng.below(9) as i32 - 4) as f32 * 0.5,
            (rng.below(9) as i32 - 4) as f32 * 0.25,
            (rng.below(9) as i32 - 4) as f32 * 0.5,
            (rng.below(9) as i32 - 4) as f32 * 0.25,
            (rng.below(21) as i32 - 10) as f32,
            (rng.below(21) as i32 - 10) as f32,
        ];
        let source = format!(
            "{} {} {} {} {} {} concat {image_id} showimageid",
            matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5]
        );
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (vm_commands, vm_host) = vm_state_with_fonts(&source, mode, &[]);
            let (jit_commands, jit_host) = jit_state_with_fonts(&source, mode, &[]);
            assert_eq!(
                jit_commands.len(),
                vm_commands.len(),
                "case {case} mode {mode:?} command count\nsource: {source}"
            );
            for (index, (vm_command, jit_command)) in
                vm_commands.iter().zip(jit_commands.iter()).enumerate()
            {
                assert_eq!(
                    jit_command.0, vm_command.opcode,
                    "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
                );
                assert_eq!(
                    jit_command.2.map(f32::to_bits),
                    vm_command.args.map(f32::to_bits),
                    "case {case} mode {mode:?} command {index} args\nsource: {source}"
                );
            }
            for (register, (vm_value, jit_value)) in HostRegister::ALL
                .iter()
                .zip(vm_host.iter().zip(jit_host.iter()))
            {
                assert_eq!(
                    jit_value.to_bits(),
                    vm_value.to_bits(),
                    "case {case} mode {mode:?} register {register:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_image_dictionary_programs() {
    let mut rng = Rng(0x51a4_9c7e_2f10_8b3d);
    for case in 0..32 {
        let image_mask = case % 5 == 0;
        let (width, height, bits, components, data, matrix) = if image_mask {
            let width = 8usize;
            let height = 1 + rng.below(3);
            let bytes: Vec<u8> = (0..height).map(|_| rng.below(256) as u8).collect();
            let matrix = [
                (rng.below(5) as i32 - 2) as f32 * 0.5,
                (rng.below(5) as i32 - 2) as f32 * 0.25,
                (rng.below(5) as i32 - 2) as f32 * 0.5,
                (rng.below(5) as i32 - 2) as f32 * 0.25,
                (rng.below(21) as i32 - 10) as f32,
                (rng.below(21) as i32 - 10) as f32,
            ];
            (width, height, 1usize, 1usize, bytes, Some(matrix))
        } else {
            let bits = [1usize, 2, 4, 8][rng.below(4)];
            let width = if bits < 8 { 8 } else { 1 + rng.below(4) };
            let height = 1 + rng.below(4);
            let components = if bits == 8 && rng.below(3) == 0 { 3 } else { 1 };
            let bytes_per_row = (width * (components * bits) + 7) / 8;
            let bytes: Vec<u8> = (0..bytes_per_row * height)
                .map(|_| rng.below(256) as u8)
                .collect();
            let matrix = if rng.below(4) == 0 {
                None
            } else {
                Some([
                    (rng.below(5) as i32 - 2) as f32 * 0.5,
                    (rng.below(5) as i32 - 2) as f32 * 0.25,
                    (rng.below(5) as i32 - 2) as f32 * 0.5,
                    (rng.below(5) as i32 - 2) as f32 * 0.25,
                    (rng.below(21) as i32 - 10) as f32,
                    (rng.below(21) as i32 - 10) as f32,
                ])
            };
            (width, height, bits, components, bytes, matrix)
        };
        let data_hex: String = data.iter().map(|byte| format!("{byte:02x}")).collect();
        let matrix_field = match matrix {
            Some(matrix) => format!(
                " /ImageMatrix [{} {} {} {} {} {}]",
                matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5]
            ),
            None => String::new(),
        };
        let source = if image_mask {
            format!(
                "<< /ImageMask true /Width {width} /Height {height} /DataSource <{data_hex}>{matrix_field} >> image"
            )
        } else {
            let color_space = if components == 3 {
                "/DeviceRGB"
            } else {
                "/DeviceGray"
            };
            format!(
                "<< /Width {width} /Height {height} /BitsPerComponent {bits} /ColorSpace {color_space} /DataSource <{data_hex}>{matrix_field} >> image"
            )
        };
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (vm_commands, vm_host) = vm_state_with_fonts(&source, mode, &[]);
            let (jit_commands, jit_host) = jit_state_with_fonts(&source, mode, &[]);
            assert_eq!(
                jit_commands.len(),
                vm_commands.len(),
                "case {case} mode {mode:?} command count\nsource: {source}"
            );
            for (index, (vm_command, jit_command)) in
                vm_commands.iter().zip(jit_commands.iter()).enumerate()
            {
                assert_eq!(
                    jit_command.0, vm_command.opcode,
                    "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
                );
                assert_eq!(
                    jit_command.2.map(f32::to_bits),
                    vm_command.args.map(f32::to_bits),
                    "case {case} mode {mode:?} command {index} args\nsource: {source}"
                );
            }
            for (register, (vm_value, jit_value)) in HostRegister::ALL
                .iter()
                .zip(vm_host.iter().zip(jit_host.iter()))
            {
                assert_eq!(
                    jit_value.to_bits(),
                    vm_value.to_bits(),
                    "case {case} mode {mode:?} register {register:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_nested_forall_snapshot_mutation() {
    let mut rng = Rng(0xabcd_1357_2468_900d);
    let values = [0.0f32, 1.0, -2.0, 3.5, -0.5, 2.25, -4.0, 0.75];
    for case in 0..64 {
        let first = rng.below(9) as i32 - 4;
        let second = rng.below(9) as i32 - 4;
        let replacement = rng.below(50) as i32 + 20;
        let source = match rng.below(4) {
            0 => format!(
                "/inner [{first} {second}] def /outer [/inner load] def /p {{ 0 {replacement} put }} def /outer load /p load forall /inner load 0 get"
            ),
            1 => format!(
                "/inner [{first} {second}] def /outer [/inner load /inner load] def /p {{ 0 {replacement} put }} def /outer load /p load forall /inner load 0 get"
            ),
            2 => format!(
                "/inner << /x {first} >> def /outer [/inner load] def /p {{ /x {replacement} put }} def /outer load /p load forall /inner load /x get"
            ),
            _ => format!(
                "/inner << /x {first} >> def /outer << /k /inner load >> def /p {{ /x {replacement} put pop }} def /outer load /p load forall /inner load /x get"
            ),
        };
        let tokens = parse_ps_program(&source)
            .unwrap_or_else(|error| panic!("case {case} parse {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let input = values[rng.below(values.len())];
        let expected = vm_eval(&source, &[input], 1);
        let actual = jit_eval(&program, &source, 1, 1, &[input]);
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "case {case} output {index}: vm={left:?} jit={right:?}\nsource: {source}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_save_restore_mutations() {
    let mut rng = Rng(0x5a17_0e5e_7a11_c0de);
    for case in 0..48 {
        let mut parts: Vec<String> = vec![
            "/v0 1 def".to_string(),
            "/v1 2 def".to_string(),
            "/arr 2 array def".to_string(),
            "/arr load 0 3 put".to_string(),
            "/arr load 1 4 put".to_string(),
            "/d 1 dict def".to_string(),
            "/d load /k 5 put".to_string(),
        ];
        let mut saved: Vec<String> = Vec::new();
        let mut serial = 0usize;
        let steps = 8 + rng.below(16);
        for _ in 0..steps {
            match rng.below(100) {
                0..=14 => {
                    let name = format!("s{serial}");
                    serial += 1;
                    parts.push(format!("save /{name} exch def"));
                    saved.push(name);
                }
                15..=40 => {
                    let variable = rng.below(2);
                    let value = rng.below(17) as i32 - 4;
                    parts.push(format!("/v{variable} {value} store"));
                }
                41..=57 => {
                    let index = rng.below(2);
                    let value = rng.below(17) as i32 - 4;
                    parts.push(format!("/arr load {index} {value} put"));
                }
                58..=73 => {
                    let value = rng.below(17) as i32 - 4;
                    parts.push(format!("/d load /k {value} put"));
                }
                74..=95 => {
                    if let Some(name) = saved.pop() {
                        parts.push(format!("/{name} load restore"));
                    } else {
                        let value = rng.below(17) as i32 - 4;
                        parts.push(format!("/v1 {value} store"));
                    }
                }
                _ => {
                    if let Some(name) = saved.pop() {
                        parts.push(format!("/{name} load restore"));
                    } else {
                        parts.push("/v0 load pop".to_string());
                    }
                }
            }
        }
        parts.push("/v0 load /v1 load /arr load 0 get /arr load 1 get /d load /k get".to_string());
        let source = parts.join(" ");
        let tokens = parse_ps_program(&source)
            .unwrap_or_else(|error| panic!("case {case} parse {error:?}\nsource: {source}"));
        let program = compile_program(&tokens);
        let expected = vm_eval(&source, &[0.0], 6);
        let actual = jit_eval(&program, &source, 1, 6, &[0.0]);
        assert_eq!(
            expected.len(),
            actual.len(),
            "case {case} output length\nsource: {source}"
        );
        for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                close(*left, *right),
                "case {case} output {index}: vm={left:?} jit={right:?}\nsource: {source}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_sparse_font_programs() {
    let mut rng = Rng(0x6f6e_7479_7065_66a5);
    for case in 0..64 {
        let shape = 1 + rng.below(4) as u8;
        let vertical = rng.below(3) == 0;
        let width_len = match rng.below(3) {
            0 => 1 + rng.below(16),
            1 => 256,
            _ => 65_536,
        };
        let default_width = if rng.below(4) == 0 {
            0.0
        } else {
            (rng.below(7) as f32 - 2.0) * 0.25
        };
        let mut widths = vec![default_width; width_len];
        for _ in 0..width_len.min(8) {
            let index = rng.below(width_len);
            widths[index] = (rng.below(9) as f32 - 2.0) * 0.25;
        }
        let mut overrides: Vec<(u32, f32)> = (0..3 + rng.below(4))
            .map(|_| {
                let code = if shape == 1 {
                    rng.below(256) as u32
                } else {
                    rng.below(65_536) as u32
                };
                (code, (rng.below(11) as f32 - 2.0) * 0.25)
            })
            .collect();
        overrides.sort_by_key(|(code, _)| *code);
        let codespaces = match rng.below(5) {
            0 => Vec::new(),
            1 => vec![CodespaceRange::new(0x20, 0x7e, 1)],
            2 => vec![
                CodespaceRange::new(0x20, 0x7e, 1),
                CodespaceRange::new(0x8100, 0x81ff, 2),
            ],
            3 => vec![
                CodespaceRange::new(0x20, 0x7e, 1),
                CodespaceRange::new(0x0100_0000, 0x01ff_ffff, 4),
            ],
            _ => vec![CodespaceRange::new(0x0001, 0x00ff, 1)],
        };
        let origins: Vec<(u32, f32, f32)> = (0..2 + rng.below(3))
            .map(|_| {
                let code = if shape == 1 {
                    rng.below(256) as u32
                } else {
                    rng.below(65_536) as u32
                };
                (
                    code,
                    (rng.below(9) as f32 - 2.0) * 0.2,
                    (rng.below(9) as f32 - 2.0) * 0.2,
                )
            })
            .collect();
        let horizontal_overrides: Vec<(u32, f32)> = (0..2 + rng.below(3))
            .map(|_| {
                let code = if shape == 1 {
                    rng.below(256) as u32
                } else {
                    rng.below(65_536) as u32
                };
                (code, (rng.below(11) as f32 - 2.0) * 0.25)
            })
            .collect();
        let metrics = FontMetrics::new_with_encoding(widths, default_width, shape, vertical)
            .with_width_overrides(overrides)
            .with_codespaces(codespaces)
            .with_vertical_origins(
                origins,
                (rng.below(9) as f32 - 2.0) * 0.2,
                (rng.below(11) as f32 - 2.0) * 0.25,
                horizontal_overrides,
            );
        let fonts = vec![(1, metrics)];
        let saved = rng.below(2) == 0;
        let mut parts = vec![
            if rng.below(3) == 0 {
                format!("<< /FontId 1 /CodeBytes {} >> setfont", 1 + rng.below(4))
            } else {
                "1 0 add setfont".to_string()
            },
            format!("{} setfontsize", 1 + rng.below(20)),
            format!("{} setcharspacing", rng.below(5) as i32 - 1),
            format!("{} sethorizontalscale", 50 + rng.below(120)),
            format!(
                "{} {} {} {} {} {} settextmatrix",
                (rng.below(5) as i32 - 2) as f32 * 0.5,
                (rng.below(5) as i32 - 2) as f32 * 0.25,
                (rng.below(5) as i32 - 2) as f32 * 0.25,
                (rng.below(5) as i32 - 2) as f32 * 0.5,
                10 + rng.below(30),
                20 + rng.below(30),
            ),
        ];
        if saved {
            parts.push("gsave".to_string());
            parts.push(format!("{} setfontsize", 2 + rng.below(15)));
        }
        parts.push(format!("{} show", random_hex_string(&mut rng)));
        if rng.below(2) == 0 {
            parts.push(format!("{} show", random_hex_string(&mut rng)));
        }
        if saved {
            parts.push("grestore".to_string());
            parts.push(format!("{} show", random_hex_string(&mut rng)));
        }
        let source = parts.join(" ");
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (vm_commands, vm_host) = vm_state_with_fonts(&source, mode, &fonts);
            let (jit_commands, jit_host) = jit_state_with_fonts(&source, mode, &fonts);
            assert_eq!(
                jit_commands.len(),
                vm_commands.len(),
                "case {case} mode {mode:?} shape {shape} command count\nsource: {source}"
            );
            for (index, (vm_command, jit_command)) in
                vm_commands.iter().zip(jit_commands.iter()).enumerate()
            {
                assert_eq!(
                    jit_command.0, vm_command.opcode,
                    "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
                );
                assert_eq!(
                    jit_command.2.map(f32::to_bits),
                    vm_command.args.map(f32::to_bits),
                    "case {case} mode {mode:?} command {index} args\nsource: {source}\nvm: {vm_command:?}\njit: {jit_command:?}"
                );
            }
            for (register, (vm_value, jit_value)) in HostRegister::ALL
                .iter()
                .zip(vm_host.iter().zip(jit_host.iter()))
            {
                assert_eq!(
                    jit_value.to_bits(),
                    vm_value.to_bits(),
                    "case {case} mode {mode:?} register {register:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_runtime_image_dictionaries() {
    let mut rng = Rng(0x7a31_c5e9_2d48_91b6);
    for case in 0..48 {
        let width = 1 + rng.below(4);
        let height = 1 + rng.below(3);
        let components = if rng.below(4) == 0 { 3 } else { 1 };
        let color_space = if components == 3 {
            "/DeviceRGB"
        } else {
            "/DeviceGray"
        };
        let bytes: Vec<u8> = (0..width * height * components)
            .map(|_| rng.below(256) as u8)
            .collect();
        let data_hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let matrix = format!(
            "[{} {} {} {} {} {}]",
            (rng.below(5) as i32 - 2) as f32 * 0.5,
            (rng.below(5) as i32 - 2) as f32 * 0.25,
            (rng.below(5) as i32 - 2) as f32 * 0.5,
            (rng.below(5) as i32 - 2) as f32 * 0.25,
            (rng.below(21) as i32 - 10) as f32,
            (rng.below(21) as i32 - 10) as f32,
        );
        let dict = format!(
            "<< /Width {width} /Height {height} /BitsPerComponent 8 /ColorSpace {color_space} /DataSource <{data_hex}> /ImageMatrix {matrix} >>"
        );
        let source = match rng.below(7) {
            0 => format!(
                "/d 1 dict def d /Width {width} put d /Height {height} put d /BitsPerComponent 8 put d /ColorSpace {color_space} put d /DataSource <{data_hex}> put d /ImageMatrix {matrix} put /d load image"
            ),
            1 => format!(
                "1 dict dup /Width {width} put dup /Height {height} put dup /BitsPerComponent 8 put dup /ColorSpace {color_space} put dup /DataSource <{data_hex}> put dup /ImageMatrix {matrix} put image"
            ),
            2 => format!("{dict} dup /Width {width} put image"),
            3 => format!("true {{ {dict} image }} if"),
            4 => format!("2 {{ {dict} image }} repeat"),
            5 => format!("/p {{ {dict} image }} def /p load exec /p load exec"),
            _ => format!("1 1 2 {{ pop {dict} image }} for"),
        };
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (vm_commands, vm_host) = vm_state_with_fonts(&source, mode, &[]);
            let (jit_commands, jit_host) = jit_state_with_fonts(&source, mode, &[]);
            assert_eq!(
                jit_commands.len(),
                vm_commands.len(),
                "case {case} mode {mode:?} command count\nsource: {source}"
            );
            for (index, (vm_command, jit_command)) in
                vm_commands.iter().zip(jit_commands.iter()).enumerate()
            {
                assert_eq!(
                    jit_command.0, vm_command.opcode,
                    "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
                );
                assert_eq!(
                    jit_command.2.map(f32::to_bits),
                    vm_command.args.map(f32::to_bits),
                    "case {case} mode {mode:?} command {index} args\nsource: {source}"
                );
            }
            for (register, (vm_value, jit_value)) in HostRegister::ALL
                .iter()
                .zip(vm_host.iter().zip(jit_host.iter()))
            {
                assert_eq!(
                    jit_value.to_bits(),
                    vm_value.to_bits(),
                    "case {case} mode {mode:?} register {register:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_large_font_width_tables() {
    let mut rng = Rng(0x63b8_41d2_9f0a_7e5c);
    for case in 0..8 {
        let mode = if case % 2 == 0 {
            VmMode::Type4
        } else {
            VmMode::PostScript
        };
        let fonts = if case < 4 {
            let default_width = if case % 2 == 0 { 0.0 } else { 0.25 };
            let mut widths = vec![default_width; 65_536];
            for index in 0..widths.len() {
                if (index + case) % 3 == 0 {
                    widths[index] = (rng.below(7) as f32 - 2.0) * 0.25;
                }
            }
            vec![(
                1,
                FontMetrics::new_with_code_bytes(widths, default_width, 2),
            )]
        } else {
            let mut overrides = Vec::with_capacity(12_000);
            for index in 0..12_000u32 {
                let code = 0x0100 + index * 3 + rng.below(2) as u32;
                let width = (rng.below(9) as f32 - 2.0) * 0.25;
                overrides.push((code, width));
            }
            vec![(
                1,
                FontMetrics::new_with_code_bytes(vec![0.0; 256], 0.25, 2)
                    .with_width_overrides(overrides),
            )]
        };
        let mut bytes = Vec::new();
        for _ in 0..8 {
            let code = if case < 4 {
                rng.below(65_536) as u16
            } else {
                (0x0100 + rng.below(12_000) as u32 * 3) as u16
            };
            bytes.extend_from_slice(&code.to_be_bytes());
        }
        let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let source = format!("1 setfontid 10 setfontsize 1 0 0 1 5 6 settextmatrix <{hex}> show");
        let (vm_commands, vm_host) = vm_state_with_fonts(&source, mode, &fonts);
        let (jit_commands, jit_host) = jit_state_with_fonts(&source, mode, &fonts);
        assert_eq!(
            jit_commands.len(),
            vm_commands.len(),
            "case {case} mode {mode:?} command count\nsource: {source}"
        );
        for (index, (vm_command, jit_command)) in
            vm_commands.iter().zip(jit_commands.iter()).enumerate()
        {
            assert_eq!(
                jit_command.0, vm_command.opcode,
                "case {case} mode {mode:?} command {index} opcode\nsource: {source}"
            );
            assert_eq!(
                jit_command.2.map(f32::to_bits),
                vm_command.args.map(f32::to_bits),
                "case {case} mode {mode:?} command {index} args\nsource: {source}\nvm: {vm_command:?}\njit: {jit_command:?}"
            );
        }
        for (register, (vm_value, jit_value)) in HostRegister::ALL
            .iter()
            .zip(vm_host.iter().zip(jit_host.iter()))
        {
            assert_eq!(
                jit_value.to_bits(),
                vm_value.to_bits(),
                "case {case} mode {mode:?} register {register:?}\nsource: {source}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_dynamic_image_shapes() {
    let mut rng = Rng(0x4d3a_9f77_10c2_e5b8);
    for case in 0..40 {
        let width = 1 + rng.below(2);
        let height = 1 + rng.below(2);
        let bytes: Vec<u8> = (0..width * height).map(|_| rng.below(256) as u8).collect();
        let data_hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let matrix: Vec<String> = (0..2)
            .map(|_| {
                let value = rng.below(9) as i32 - 4;
                format!("{}", value as f32 * 0.5)
            })
            .collect();
        let matrix_text = format!(
            "[{} {} {} {} {} {}]",
            matrix[0], matrix[1], matrix[1], matrix[0], matrix[1], matrix[0]
        );
        let dict_a = format!(
            "<< /Width {width} /Height {height} /BitsPerComponent 8 /DataSource <{data_hex}> /ImageMatrix {matrix_text} >>"
        );
        let dict_b = format!(
            "<< /Width {} /Height {height} /BitsPerComponent 8 /DataSource <{data_hex}> >>",
            width + 1
        );
        let choice = rng.below(6);
        let input = match choice {
            0 => rng.below(2) as f32,
            1 => rng.below(2) as f32,
            2 => rng.below(2) as f32,
            3 => rng.below(2) as f32,
            4 => (1 + rng.below(3)) as f32,
            _ => (1 + rng.below(3)) as f32,
        };
        let source = match choice {
            0 => format!("[{dict_a} {dict_b}] exch get image"),
            1 => format!(
                "dup 0 gt {{ {dict_a} image }} {{ {dict_b} image }} ifelse"
            ),
            2 => format!(
                "dup 0 gt {{ {dict_a} }} {{ {dict_b} }} ifelse image"
            ),
            3 => format!(
                "/d {dict_a} def dup 0 gt {{ d /Width {} put d /DataSource <{}> put }} if d image",
                width + 1,
                data_hex
            ),
            4 => format!(
                "/i 0 def dup {{ /i i 1 add def << /Width i 1 add /Height {height} /BitsPerComponent 8 /DataSource <{data_hex}> >> image }} repeat"
            ),
            _ => format!(
                "/i 0 def dup {{ /i i 1 add def << /Width i 1 add /Height {height} /BitsPerComponent 8 /DataSource <{data_hex}> >> image exch 1 sub dup 0 le {{ pop exit }} if }} loop"
            ),
        };
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_image_state_matches(&source, mode, input, case);
        }
    }
}

type HostedState = Rc<RefCell<PsJitHost>>;

fn hosted_linker(engine: &wasmi::Engine) -> wasmi::Linker<HostedState> {
    let mut linker = wasmi::Linker::new(engine);
    for (name, f) in [
        ("sin", (|x: f32| x.sin()) as fn(f32) -> f32),
        ("cos", (|x: f32| x.cos()) as fn(f32) -> f32),
        ("ln", (|x: f32| x.ln()) as fn(f32) -> f32),
        ("log", (|x: f32| x.log10()) as fn(f32) -> f32),
        ("exp", (|x: f32| x.exp()) as fn(f32) -> f32),
    ] {
        linker
            .func_wrap(
                "env",
                name,
                move |_: wasmi::Caller<'_, HostedState>, x: f32| f(x),
            )
            .unwrap();
    }
    linker
        .func_wrap(
            "env",
            "atan2",
            |_: wasmi::Caller<'_, HostedState>, y: f32, x: f32| y.atan2(x),
        )
        .unwrap();
    linker
        .func_wrap(
            "env",
            "pow",
            |_: wasmi::Caller<'_, HostedState>, a: f32, b: f32| a.powf(b),
        )
        .unwrap();
    linker
        .func_wrap(
            "env",
            HOST_IMAGE_DECODE_IMPORT,
            |mut caller: wasmi::Caller<'_, HostedState>,
             scratch: i32,
             dict_word: i32,
             out_ptr: i32|
             -> i32 {
                let host = Rc::clone(caller.data());
                let memory = caller
                    .get_export("memory")
                    .and_then(wasmi::Extern::into_memory)
                    .expect("hosted memory");
                let memory = memory.data_mut(&mut caller);
                let result = host.borrow_mut().call_image_decode(
                    memory,
                    scratch as u32,
                    dict_word as u32,
                    out_ptr as u32,
                );
                result
            },
        )
        .unwrap();
    linker
        .func_wrap(
            "env",
            HOST_FILE_OP_IMPORT,
            |mut caller: wasmi::Caller<'_, HostedState>,
             scratch: i32,
             op: i32,
             a: i32,
             b: i32,
             out_ptr: i32,
             out_cap: i32|
             -> i32 {
                let host = Rc::clone(caller.data());
                let memory = caller
                    .get_export("memory")
                    .and_then(wasmi::Extern::into_memory)
                    .expect("hosted memory");
                let memory = memory.data_mut(&mut caller);
                let result = host.borrow_mut().call_file_op(
                    memory,
                    scratch as u32,
                    op as u32,
                    a as u32,
                    b as u32,
                    out_ptr as u32,
                    out_cap as u32,
                );
                result
            },
        )
        .unwrap();
    linker
}

fn hosted_run(
    compiled: &torcular_ps_jit::Compiled,
    input: f32,
    outputs: usize,
    host: &HostedState,
) -> (i32, Vec<f32>, Vec<(u16, u16, [f32; 8])>) {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid hosted wasm");
    let mut store = wasmi::Store::new(&engine, Rc::clone(host));
    let linker = hosted_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate hosted");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let context = ContextRegisters::default();
    for register in ContextRegister::ALL {
        memory
            .write(
                &mut store,
                context_register_addr(0, register) as usize,
                &context.read(register).to_le_bytes(),
            )
            .unwrap();
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &input.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    let status = eval
        .call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1),
        )
        .expect("hosted eval");
    let mut output_bytes = vec![0u8; outputs * 4];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut output_bytes)
        .unwrap();
    let values = output_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    let mut word = [0u8; 4];
    memory
        .read(&store, host_command_count_addr(0) as usize, &mut word)
        .unwrap();
    let command_count = u32::from_le_bytes(word);
    let mut commands = Vec::with_capacity(command_count as usize);
    for index in 0..command_count {
        let base = host_command_addr(0, index) as usize;
        memory.read(&store, base, &mut word).unwrap();
        let header = u32::from_le_bytes(word);
        let opcode = (header & 0xffff) as u16;
        let argc = (header >> 16) as u16;
        let mut args = [0.0f32; 8];
        for (slot, value) in args.iter_mut().enumerate() {
            let mut bytes = [0u8; 4];
            memory
                .read(&store, base + 4 + slot * 4, &mut bytes)
                .unwrap();
            *value = f32::from_le_bytes(bytes);
        }
        commands.push((opcode, argc, args));
    }
    (status, values, commands)
}

fn vm_error_status(error: &VmError) -> i32 {
    match error {
        VmError::TypeMismatch(_) | VmError::StackUnderflow(_) => EVAL_ERROR_TYPE,
        VmError::UndefinedFilename(_) => EVAL_ERROR_UNDEFINED,
        VmError::InvalidAccess(_) => EVAL_ERROR_INVALID_ACCESS,
        VmError::RangeError(_) => EVAL_ERROR_RANGE,
        VmError::LimitExceeded => EVAL_ERROR_LIMIT,
        _ => 0,
    }
}

fn vm_scalar_outputs(vm: &Vm<()>, outputs: usize) -> Vec<f32> {
    let numbers: Vec<f32> = vm.operands().iter().filter_map(Value::as_number).collect();
    let skip = numbers.len().saturating_sub(outputs);
    let mut out = numbers[skip..].to_vec();
    out.resize(outputs, 0.0);
    out
}

fn define_files(files: &[(&str, &[u8], bool, bool)], host: &HostedState, vm: &mut Vm<()>) {
    for (name, data, readable, writable) in files {
        host.borrow_mut()
            .file_table_mut()
            .define_file(name, *data, *readable, *writable)
            .unwrap();
        vm.define_file(name, *data, *readable, *writable).unwrap();
    }
}

#[test]
fn vm_and_jit_agree_on_generated_host_file_operations() {
    let mut rng = Rng(0x5d2e_81a4_0f77_c3b9);
    for case in 0..64 {
        let initial_len = rng.below(8);
        let initial: Vec<u8> = (0..initial_len)
            .map(|_| match rng.below(5) {
                0 => b'\n',
                _ => b'a' + rng.below(26) as u8,
            })
            .collect();
        let ops_count = 1 + rng.below(6);
        let mut source = String::from("pop (f) (r+) file /h exch def ");
        for _ in 0..ops_count {
            let string_len = 1 + rng.below(4);
            let literal: String = (0..string_len)
                .map(|_| char::from(b'a' + rng.below(26) as u8))
                .collect();
            let target: String = (0..string_len).map(|_| '0').collect();
            let position = rng.below(10);
            let byte = rng.below(256);
            let op = match rng.below(13) {
                0 => format!("h {byte} write"),
                1 => format!("h ({literal}) writestring"),
                2 => format!("h ({literal}) writehexstring"),
                3 => format!("h {position} setfileposition"),
                4 => "h fileposition".to_string(),
                5 => "h read".to_string(),
                6 => format!("h ({target}) readstring exch length exch"),
                7 => format!("h ({target}) readline exch length exch"),
                8 => format!("h ({target}) readhexstring exch length exch"),
                9 => "h flushfile".to_string(),
                10 => "h status".to_string(),
                11 => "h closefile".to_string(),
                _ => format!("h ({literal}) writestring"),
            };
            source.push_str(&op);
            source.push(' ');
        }
        let outputs = 4;
        let tokens = parse_ps_program(&source).expect("parse generated file source");
        let program = compile_program(&tokens);
        let options = CompileOptions::postscript(MemoryMode::Owned).with_host_file_table();
        let compiled = match compile_ir_with_compile_options(&program, 1, outputs, options) {
            Ok(compiled) => compiled,
            Err(error) => panic!("compile generated file source {source}: {error}"),
        };
        let host = Rc::new(RefCell::new(PsJitHost::new(
            compiled.images.clone(),
            compiled.names.clone(),
        )));
        let mut vm = Vm::<()>::default();
        define_files(&[("f", &initial, true, true)], &host, &mut vm);
        let input = rng.below(5) as f32;
        let (jit_status, jit_values, _) = hosted_run(&compiled, input, outputs, &host);
        vm.push(Value::Number(input));
        vm.push_compiled(program);
        let vm_result = vm.run();
        let (expected_status, compare_outputs) = match vm_result {
            Ok(outcome) => {
                assert!(matches!(
                    outcome,
                    RunOutcome::Completed | RunOutcome::PageBoundary
                ));
                (0, true)
            }
            Err(error) => (vm_error_status(&error), false),
        };
        assert_eq!(
            jit_status, expected_status,
            "case {case} status\nsource: {source}\ninitial: {initial:?}"
        );
        if compare_outputs {
            assert_eq!(
                jit_values,
                vm_scalar_outputs(&vm, outputs),
                "case {case} outputs\nsource: {source}"
            );
        }
        assert_eq!(
            host.borrow().file_table().file_contents("f"),
            vm.file_contents("f"),
            "case {case} file contents\nsource: {source}\ninitial: {initial:?}"
        );
    }
}

#[test]
fn vm_and_jit_agree_on_generated_host_image_decodes() {
    let mut rng = Rng(0x19c4_7f2b_6a80_d5e3);
    for case in 0..48 {
        let width = 1 + rng.below(4);
        let height = 1 + rng.below(3);
        let data_len = width * height;
        let data: Vec<u8> = (0..data_len).map(|_| rng.below(256) as u8).collect();
        let data_hex: String = data.iter().map(|byte| format!("{byte:02x}")).collect();
        let matrix = if rng.below(2) == 0 {
            format!(
                "[{} {} {} {} {} {}]",
                (rng.below(5) as i32 - 2) as f32 * 0.5,
                (rng.below(5) as i32 - 2) as f32 * 0.25,
                (rng.below(5) as i32 - 2) as f32 * 0.5,
                (rng.below(5) as i32 - 2) as f32 * 0.25,
                (rng.below(21) as i32 - 10) as f32,
                (rng.below(21) as i32 - 10) as f32,
            )
        } else {
            String::new()
        };
        let matrix_field = if matrix.is_empty() {
            String::new()
        } else {
            format!(" /ImageMatrix {matrix}")
        };
        let source = format!(
            "/w exch def << /Width w /Height {height} /BitsPerComponent 8 /DataSource <{data_hex}>{matrix_field} >> image"
        );
        let tokens = parse_ps_program(&source).expect("parse generated host image source");
        let program = compile_program(&tokens);
        let options = CompileOptions::type4(MemoryMode::Owned).with_host_image_decode();
        let compiled = compile_ir_with_compile_options(&program, 1, 1, options)
            .unwrap_or_else(|error| panic!("compile host image source {source}: {error}"));
        let decoder: Arc<dyn Fn(&PsDict) -> Option<ImageSpec>> = Arc::new(move |dict| {
            let width = match dict.get("Width") {
                Some(Value::Number(number)) if number >= 1.0 => number as u32,
                _ => return None,
            };
            let height = match dict.get("Height") {
                Some(Value::Number(number)) if number >= 1.0 => number as u32,
                _ => return None,
            };
            let data = match dict.get("DataSource") {
                Some(Value::String(bytes)) => bytes.borrow().clone(),
                _ => return None,
            };
            Some(ImageSpec {
                width,
                height,
                components: 1,
                filter: ImageFilter::Raw,
                data,
                alpha: None,
            })
        });
        let input = width as f32;
        let host = Rc::new(RefCell::new(PsJitHost::new(
            compiled.images.clone(),
            compiled.names.clone(),
        )));
        host.borrow_mut().set_image_decoder(Arc::clone(&decoder));
        let (jit_status, _, jit_commands) = hosted_run(&compiled, input, 1, &host);
        assert_eq!(jit_status, 0, "case {case} JIT status\nsource: {source}");

        let mut vm = Vm::new_type4();
        vm.set_image_decoder(decoder);
        vm.push(Value::Number(input));
        vm.push_compiled(program);
        assert_eq!(vm.run().expect("run VM host image"), RunOutcome::Completed);
        let vm_commands = vm.host_commands().to_vec();
        assert_eq!(
            jit_commands.len(),
            vm_commands.len(),
            "case {case} command count\nsource: {source}"
        );
        for (index, (vm_command, jit_command)) in
            vm_commands.iter().zip(jit_commands.iter()).enumerate()
        {
            assert_eq!(
                jit_command.0, vm_command.opcode,
                "case {case} command {index} opcode\nsource: {source}"
            );
            if vm_command.opcode == torcular_content::ps_vm::HostCommandOpcode::ShowImage as u16 {
                let vm_id = vm_command.args[0] as u32;
                let jit_id = jit_command.2[0] as u32;
                let vm_spec = vm.image_spec(vm_id).expect("VM image spec");
                let jit_spec = host
                    .borrow()
                    .images()
                    .iter()
                    .find(|(id, _)| *id == jit_id)
                    .map(|(_, spec)| spec.clone())
                    .expect("hosted image spec");
                assert_eq!(
                    jit_spec, *vm_spec,
                    "case {case} image spec\nsource: {source}"
                );
                assert_eq!(
                    jit_command.2[1..7]
                        .iter()
                        .map(|value| value.to_bits())
                        .collect::<Vec<_>>(),
                    vm_command.args[1..7]
                        .iter()
                        .map(|value| value.to_bits())
                        .collect::<Vec<_>>(),
                    "case {case} image matrix\nsource: {source}"
                );
            } else {
                assert_eq!(
                    jit_command.2.map(f32::to_bits),
                    vm_command.args.map(f32::to_bits),
                    "case {case} command {index} args\nsource: {source}"
                );
            }
        }
        if case % 8 == 0 {
            let declining = Rc::new(RefCell::new(PsJitHost::new(
                compiled.images.clone(),
                compiled.names.clone(),
            )));
            let (status, _, _) = hosted_run(&compiled, input, 1, &declining);
            assert_eq!(
                status, EVAL_ERROR_IMAGE_DECODE,
                "case {case} declined decode\nsource: {source}"
            );
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_mixed_image_alternatives() {
    let mut rng = Rng(0x3c9a_71e5_d024_8fb6);
    for case in 0..48 {
        let width = 1 + rng.below(3);
        let height = 1 + rng.below(2);
        let bytes: Vec<u8> = (0..width * height).map(|_| rng.below(256) as u8).collect();
        let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let matrix = format!(
            "[{} {} {} {} {} {}]",
            (rng.below(5) as i32 - 2) as f32 * 0.5,
            (rng.below(5) as i32 - 2) as f32 * 0.25,
            (rng.below(5) as i32 - 2) as f32 * 0.5,
            (rng.below(5) as i32 - 2) as f32 * 0.25,
            (rng.below(21) as i32 - 10) as f32,
            (rng.below(21) as i32 - 10) as f32,
        );
        let dict = format!(
            "<< /Width {width} /Height {height} /BitsPerComponent 8 /DataSource <{hex}> /ImageMatrix {matrix} >>"
        );
        let scalar = match rng.below(8) {
            0 => "5",
            1 => "false",
            2 => "true",
            3 => "(abc)",
            4 => "/someName",
            5 => "[1 2]",
            6 => "7.5",
            _ => "1 array 0 get",
        };
        let source = match rng.below(3) {
            0 => format!("[ {dict} {scalar} ] exch get image"),
            1 => format!("dup 0 gt {{ {dict} }} {{ {scalar} }} ifelse image"),
            _ => format!("dup 0 gt {{ {dict} }} if image"),
        };
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let tokens = parse_ps_program(&source).expect("parse mixed image source");
            let program = compile_program(&tokens);
            let compiled =
                compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
                    .unwrap_or_else(|error| panic!("compile mixed case {case}: {error}"));
            for input in [0.0f32, 1.0] {
                let mut vm = match mode {
                    VmMode::PostScript => Vm::<()>::default(),
                    VmMode::Type4 => Vm::new_type4(),
                };
                vm.push(Value::Number(input));
                vm.push_compiled(program.clone());
                let vm_result = vm.run();
                let host = Rc::new(RefCell::new(PsJitHost::new(
                    compiled.images.clone(),
                    compiled.names.clone(),
                )));
                let (status, _, jit_commands) = hosted_run(&compiled, input, 1, &host);
                match vm_result {
                    Ok(outcome) => {
                        assert!(matches!(
                            outcome,
                            RunOutcome::Completed | RunOutcome::PageBoundary
                        ));
                        assert_eq!(status, 0, "case {case} {mode:?} input {input}\n{source}");
                        let vm_commands = vm.host_commands();
                        assert_eq!(
                            jit_commands.len(),
                            vm_commands.len(),
                            "case {case} {mode:?} input {input}\n{source}"
                        );
                        for (index, (jit, vm_command)) in
                            jit_commands.iter().zip(vm_commands.iter()).enumerate()
                        {
                            assert_eq!(jit.0, vm_command.opcode);
                            assert_eq!(
                                jit.2.map(f32::to_bits).to_vec(),
                                vm_command.args.map(f32::to_bits).to_vec(),
                                "case {case} command {index}\n{source}"
                            );
                            if vm_command.opcode
                                == torcular_content::ps_vm::HostCommandOpcode::ShowImage as u16
                            {
                                let jit_id = jit.2[0] as u32;
                                let jit_spec = host
                                    .borrow()
                                    .images()
                                    .iter()
                                    .find(|(id, _)| *id == jit_id)
                                    .map(|(_, spec)| spec.clone())
                                    .expect("mixed image spec");
                                assert_eq!(
                                    Some(&jit_spec),
                                    vm.image_spec(vm_command.args[0] as u32)
                                );
                            }
                        }
                    }
                    Err(VmError::TypeMismatch(_)) => {
                        assert_eq!(mode, VmMode::PostScript);
                        assert_eq!(status, EVAL_ERROR_TYPE, "case {case}\n{source}");
                        assert!(jit_commands.is_empty(), "case {case}\n{source}");
                    }
                    Err(error) => panic!("unexpected VM error {error:?} for case {case}\n{source}"),
                }
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_bounded_image_fields() {
    let mut rng = Rng(0x4f21_b8d3_65a9_10e4);
    for case in 0..48 {
        let source = match case % 6 {
            0 => {
                let matrix = if rng.below(2) == 0 {
                    String::new()
                } else {
                    format!(
                        " /ImageMatrix [{} 0 0 1 {} {}]",
                        (rng.below(3) + 1),
                        rng.below(7),
                        rng.below(7)
                    )
                };
                format!(
                    "/idx exch def << /Width [1 2] idx get /Height 1 /BitsPerComponent 8 /DataSource (ab){matrix} >> image"
                )
            }
            1 => {
                format!(
                    "/idx exch def << /Width 2 /Height [1 2] idx get /BitsPerComponent 8 /DataSource (ab) >> image"
                )
            }
            2 => {
                let byte = rng.below(256);
                format!(
                    "/idx exch def << /Width 1 /Height 1 /BitsPerComponent [4 8] idx get /DataSource <{byte:02x}> >> image"
                )
            }
            3 => {
                let a = rng.below(256);
                let b = rng.below(256);
                format!(
                    "/idx exch def << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource [<{a:02x}> <{a:02x}{b:02x}>] idx get >> image"
                )
            }
            4 => {
                let t = rng.below(9);
                format!(
                    "/idx exch def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) /ImageMatrix [[1 0 0 1 0 {t}] [2 0 0 2 3 4]] idx get >> image"
                )
            }
            _ => {
                format!(
                    "/idx exch def /w [1 2] idx get def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image"
                )
            }
        };
        for input in [0.0f32, 1.0] {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_image_state_matches(&source, mode, input, case);
            }
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_dynamic_for_and_suffix_images() {
    let mut rng = Rng(0x7d15_2a6c_e903_b4f8);
    for case in 0..48 {
        let width = 1 + rng.below(3);
        let height = 1 + rng.below(2);
        let bytes: Vec<u8> = (0..width * height).map(|_| rng.below(256) as u8).collect();
        let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let dict_a = format!(
            "<< /Width {width} /Height {height} /BitsPerComponent 8 /DataSource <{hex}> >>"
        );
        let dict_b = format!(
            "<< /Width {} /Height {height} /BitsPerComponent 8 /DataSource <{hex}> >>",
            width + 1
        );
        let source = match case % 7 {
            0 => format!("dup {{ {dict_a} image }} repeat {dict_b} image"),
            1 => format!("0 1 2 index {{ pop {dict_a} image }} for {dict_b} image"),
            2 => format!(
                "0 1 2 index {{ /w exch def << /Width w 1 add /Height {height} /BitsPerComponent 8 /DataSource <{hex}> >> image }} for"
            ),
            3 => format!(
                "/i 0 def dup {{ /i i 1 add def << /Width i 1 add /Height {height} /BitsPerComponent 8 /DataSource <{hex}> >> image }} repeat {dict_b} image"
            ),
            4 => format!(
                "/i 0 def dup {{ /i i 1 add def << /Width i 1 add /Height {height} /BitsPerComponent 8 /DataSource <{hex}> >> image exch 1 sub dup 0 le {{ pop exit }} if }} loop {dict_b} image"
            ),
            5 => format!(
                "/idx exch def [[ {dict_a} ] [ {dict_b} ]] idx get {{ image }} forall"
            ),
            _ => format!(
                "/i 0 def {{ /i i 1 add def << /Width i 1 add /Height {height} /BitsPerComponent 8 /DataSource <{hex}> >> image i 3 ge {{ exit }} if }} loop {dict_b} image"
            ),
        };
        let input = if case % 7 == 5 {
            rng.below(2) as f32
        } else {
            rng.below(4) as f32
        };
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_image_state_matches(&source, mode, input, case);
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_stack_polymorphic_images() {
    let mut rng = Rng(0x9a4e_17c3_5d2b_80f6);
    for case in 0..48 {
        let width = 1 + rng.below(3);
        let height = 1 + rng.below(2);
        let bytes: Vec<u8> = (0..width * height).map(|_| rng.below(256) as u8).collect();
        let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let dict = format!(
            "<< /Width {width} /Height {height} /BitsPerComponent 8 /DataSource <{hex}> >>"
        );
        let mut extra = String::new();
        for _ in 0..rng.below(5) {
            extra.push_str(&format!("{} ", rng.constant()));
        }
        let mut extra_b = String::new();
        for _ in 0..rng.below(4) {
            extra_b.push_str(&format!("{} ", rng.constant()));
        }
        let source = match case % 4 {
            0 => format!("/idx exch def idx 0 gt {{ {extra}}} if {dict} image"),
            1 => format!("/idx exch def idx 0 gt {{ {extra}}} {{ {extra_b}}} ifelse {dict} image"),
            2 => format!(
                "/idx exch def idx 0 gt {{ idx 1 gt {{ {extra}}} if {extra_b}}} if {dict} image"
            ),
            _ => format!(
                "/idx exch def idx 0 gt {{ {extra}}} if /d {dict} def d /Width {width} put d image"
            ),
        };
        let input = rng.below(2) as f32;
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_image_state_matches(&source, mode, input, case);
        }
    }
}

#[test]
fn vm_and_jit_agree_on_generated_bounded_bool_bitwise_images() {
    let mut rng = Rng(0x3c7d_5e91_a248_f60b);
    let inputs = [0.0f32, 1.0, -1.0, 2.0, -3.0, 1024.0, -1024.0, 1.0e6];
    for case in 0..48 {
        let source = match case % 6 {
            0 => "/idx exch def << /Width 2 /Height 1 /BitsPerComponent idx 0 gt 1 add /DataSource <00> >> image".to_string(),
            1 => "/idx exch def << /Width 2 /Height 1 /BitsPerComponent idx 1 and 1 add /DataSource <00> >> image".to_string(),
            2 => "/idx exch def << /Width idx 0 gt 1 add /Height 1 /BitsPerComponent 8 /DataSource <0102> >> image".to_string(),
            3 => {
                let shift = rng.below(3) + 1;
                format!(
                    "/idx exch def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource <0102> /ImageMatrix [idx 0 gt 1 add 0 0 1 {shift} 3] >> image"
                )
            }
            4 => format!(
                "/idx exch def << /Width idx cvi {} mod abs 1 add /Height 1 /BitsPerComponent 8 /DataSource <01020304> >> image",
                2 + (case % 2)
            ),
            _ => {
                format!(
                    "/idx exch def /d idx 0 gt {{ << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource <00> >> }} {{ << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource <0000> >> }} ifelse def d image"
                )
            }
        };
        let input = inputs[(case + rng.below(inputs.len())) % inputs.len()];
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_image_state_matches(&source, mode, input, case);
        }
    }
}
