use torcular_ps_jit::{
    compile, compile_ir, compile_with, parse, Error, MemoryMode, INPUT_OFFSET, OUTPUT_OFFSET,
};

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

fn eval(source: &str, inputs: usize, outputs: usize, data: &[f32]) -> Vec<f32> {
    assert_eq!(data.len() % inputs, 0);
    let compiled = compile(source, inputs, outputs).expect("compile");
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
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, count),
        )
        .expect("eval call"),
        0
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

#[test]
fn identity_and_batch_layout() {
    assert_eq!(
        eval("{}", 2, 2, &[1.0, 2.0, 3.0, 4.0]),
        vec![1.0, 2.0, 3.0, 4.0]
    );
}

#[test]
fn arithmetic_and_dup() {
    assert_eq!(eval("{dup mul}", 1, 1, &[-2.0, 3.0]), vec![4.0, 9.0]);
    assert_eq!(
        eval("{1 index 2 mul exch 1 index add}", 2, 1, &[3.0, 4.0]),
        vec![10.0]
    );
}

#[test]
fn branches_merge_by_shape_not_value() {
    assert_eq!(
        eval("{dup 0 lt {pop 0} {pop 1} ifelse}", 1, 1, &[-1.0, 0.0, 2.0]),
        vec![0.0, 1.0, 1.0]
    );
    assert_eq!(
        eval("{dup 0 lt {neg} if}", 1, 1, &[-2.0, 3.0]),
        vec![2.0, 3.0]
    );
}

#[test]
fn index_copy_and_roll() {
    assert_eq!(eval("{1 copy}", 1, 2, &[7.0]), vec![7.0, 7.0]);
    assert_eq!(
        eval("{2 copy}", 2, 4, &[0.0, 7.0]),
        vec![0.0, 7.0, 0.0, 7.0]
    );
    assert_eq!(eval("{1 2 3 3 1 roll}", 1, 3, &[9.0]), vec![3.0, 1.0, 2.0]);
    assert_eq!(eval("{0 index}", 1, 2, &[7.0]), vec![7.0, 7.0]);
    assert_eq!(eval("{mod}", 2, 1, &[5.0, -3.0]), vec![2.0]);
    assert_eq!(eval("{mod}", 2, 1, &[-5.0, 3.0]), vec![1.0]);
}

#[test]
fn repeat_and_math_imports() {
    assert_eq!(eval("{3 {2 mul} repeat}", 1, 1, &[1.0]), vec![8.0]);
    assert_eq!(eval("{sin}", 1, 1, &[90.0]), vec![1.0]);
    let atan = eval("{atan 360 div}", 2, 1, &[1.0, 1.0]);
    assert!((atan[0] - 0.125).abs() < 1e-6, "{atan:?}");
    assert_eq!(eval("{exp}", 2, 1, &[2.0, 3.0]), vec![8.0]);
    assert_eq!(eval("{mod}", 2, 1, &[-5.0, 3.0]), vec![1.0]);
    assert_eq!(eval("{round}", 1, 1, &[-2.5, 2.5]), vec![-3.0, 3.0]);
    assert_eq!(eval("{sqrt}", 1, 1, &[-4.0, 9.0]), vec![0.0, 3.0]);
    assert_eq!(eval("{not}", 1, 1, &[0.0, 2.0]), vec![1.0, 0.0]);
    assert_eq!(eval("{idiv}", 2, 1, &[5.0, 2.0]), vec![2.0]);
    assert_eq!(eval("{1 2 3}", 1, 2, &[9.0]), vec![2.0, 3.0]);
    assert_eq!(eval("{pop}", 1, 2, &[9.0]), vec![0.0, 0.0]);
}

#[test]
fn jit_consumes_the_shared_binary_ir() {
    let tokens = parse("{dup mul}").expect("parse");
    let program = torcular_content::ps_ir::compile_tokens(&tokens);
    let bytes = program.encode().expect("encode");
    let decoded = torcular_content::ps_ir::PsProgram::decode(&bytes).expect("decode");
    let compiled = compile_ir(&decoded, 1, 1).expect("compile IR");
    assert!(!compiled.pc_map.is_empty());

    let with_spans = compile_with("{dup mul}", 1, 1, MemoryMode::Owned).expect("compile");
    assert!(!with_spans.pc_map.is_empty());
    assert!(with_spans.pc_map.iter().any(|entry| entry.source.is_some()));
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    memory
        .write(&mut store, INPUT_OFFSET as usize, &3.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1)
        )
        .unwrap(),
        0
    );
    let mut output = [0u8; 4];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut output)
        .unwrap();
    assert_eq!(f32::from_le_bytes(output), 9.0);
}

#[test]
fn unsupported_programs_are_rejected() {
    assert!(matches!(compile("{foo}", 1, 1), Err(Error::Unsupported(_))));
    assert!(compile("{1 2 3 3 1 roll}", 0, 3).is_err());
    let mut deep = String::from("{");
    for _ in 0..9000 {
        deep.push_str("dup ");
    }
    deep.push('}');
    assert!(matches!(compile(&deep, 1, 1), Err(Error::Unsupported(_))));
}

#[test]
fn imported_memory_and_scratch_pointer() {
    let source = "{dup mul}";
    let compiled = compile_with(source, 1, 1, MemoryMode::Imported).expect("compile");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let memory = wasmi::Memory::new(&mut store, wasmi::MemoryType::new(4, None)).unwrap();
    let mut linker = host_linker(&engine);
    linker.define("env", "memory", memory).unwrap();
    // The module exports the imported memory too, under memory index 0.
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let scratch = 1024u32;
    let input = 65536u32;
    let output = 65536u32 + 128;
    let mut bytes = Vec::new();
    for value in [3.0f32, -4.0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    memory.write(&mut store, input as usize, &bytes).unwrap();
    let memory = instance
        .get_memory(&store, "memory")
        .expect("memory export");
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(&mut store, (scratch as i32, input as i32, output as i32, 2),)
            .expect("eval"),
        0
    );
    let mut out = [0u8; 8];
    memory.read(&store, output as usize, &mut out).unwrap();
    let values: Vec<f32> = out
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    assert_eq!(values, vec![9.0, 16.0]);
}
