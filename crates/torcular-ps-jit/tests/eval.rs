use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use torcular_content::ps_vm::{
    compile_program, parse_ps_program, CodespaceRange, ContextRegister, ContextRegisters,
    FontMetrics, HostCommand, HostCommandOpcode, HostRegister, ImageFilter, ImageSpec,
    JitPageState, PageContent, PageTarget, RunOutcome, Value, Vm, VmMode,
};
use torcular_ps_jit::{
    compile, compile_ir, compile_ir_for_mode, compile_ir_for_mode_with_fonts,
    compile_ir_instrumented, compile_ir_with_compile_options, compile_page_content,
    compile_page_content_with_fonts, compile_page_content_with_mode,
    compile_page_content_with_mode_and_fonts, compile_with, compile_with_mode,
    compile_with_mode_and_fonts, context_register_addr, gstate_depth_addr, host_command_addr,
    host_command_count_addr, host_register_addr, page_count_addr, parse, restore_page_content,
    sample_count_addr, sample_period_addr, sample_ring_addr, sample_ring_count_addr,
    text_presence_addr, CompileOptions, Compiled, Error, MemoryMode, EVAL_ERROR_COMMAND_QUEUE,
    EVAL_ERROR_RECURSION_DEPTH, EVAL_ERROR_TYPE, EVAL_ERROR_UNDEFINED, INPUT_OFFSET,
    JIT_HOST_COMMAND_CAPACITY, OUTPUT_OFFSET, SCRATCH_BYTES,
};
use torcular_ps_jit::{
    compile_ir_with_compile_options_fonts_and_decoder, PsJitHost, EVAL_ERROR_HOST_PROTOCOL,
    EVAL_ERROR_IMAGE_DECODE, EVAL_ERROR_INVALID_ACCESS, EVAL_ERROR_LIMIT, EVAL_ERROR_RANGE,
    HOST_FILE_OP_IMPORT, HOST_IMAGE_DECODE_IMPORT,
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

fn eval_compiled(
    compiled: &torcular_ps_jit::Compiled,
    inputs: usize,
    outputs: usize,
    data: &[f32],
) -> Vec<f32> {
    assert_eq!(data.len() % inputs, 0);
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
    assert_eq!(eval("{round}", 1, 1, &[-2.5, 2.5]), vec![-2.0, 3.0]);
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
    assert!(matches!(
        compile("{1 exec}", 1, 1),
        Err(Error::Unsupported(_))
    ));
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

#[test]
fn runtime_repeat_and_stack_edge_semantics() {
    assert_eq!(eval("{ {2 mul} repeat }", 2, 1, &[5.0, 3.0]), vec![40.0]);
    assert_eq!(eval("{ {2 mul} repeat }", 2, 1, &[5.0, 0.0]), vec![5.0]);
    assert_eq!(eval("{ {2 mul} repeat }", 2, 1, &[5.0, -2.0]), vec![5.0]);
    assert_eq!(eval("{ {2 mul} repeat }", 2, 1, &[5.0, 2.9]), vec![20.0]);
    assert_eq!(
        eval("{round}", 1, 1, &[8_388_609.0, -8_388_609.0, 2.5, -2.5]),
        vec![8_388_609.0, -8_388_609.0, 3.0, -2.0]
    );
    assert_eq!(eval("{1.9 copy}", 1, 2, &[7.0]), vec![7.0, 7.0]);
    assert_eq!(eval("{-1 copy}", 1, 1, &[7.0]), vec![7.0]);
    assert_eq!(eval("{5 copy}", 1, 1, &[7.0]), vec![7.0]);
    assert_eq!(eval("{-1 index}", 1, 2, &[7.0]), vec![7.0, 7.0]);
    assert_eq!(eval("{5 index}", 1, 1, &[7.0]), vec![7.0]);
    assert_eq!(eval("{2 5 roll}", 2, 2, &[7.0, 8.0]), vec![8.0, 7.0]);
    assert_eq!(eval("{3 1 roll}", 2, 2, &[7.0, 8.0]), vec![7.0, 8.0]);
    assert_eq!(
        eval("{roll}", 5, 3, &[7.0, 8.0, 9.0, 3.0, 1.0]),
        vec![9.0, 7.0, 8.0]
    );
    assert_eq!(
        eval("{roll}", 5, 3, &[7.0, 8.0, 9.0, 3.0, -1.0]),
        vec![8.0, 9.0, 7.0]
    );
    assert_eq!(
        eval("{roll}", 5, 3, &[7.0, 8.0, 9.0, 5.0, 1.0]),
        vec![7.0, 8.0, 9.0]
    );
    assert_eq!(
        eval("{roll}", 5, 3, &[7.0, 8.0, 9.0, 0.0, 1.0]),
        vec![7.0, 8.0, 9.0]
    );
    assert_eq!(eval("{2 {dup} repeat}", 1, 3, &[5.0]), vec![5.0, 5.0, 5.0]);
    assert_eq!(eval("{0 {dup} repeat}", 1, 1, &[5.0]), vec![5.0]);
    assert_eq!(
        eval("{copy}", 3, 4, &[7.0, 8.0, 2.0]),
        vec![7.0, 8.0, 7.0, 8.0]
    );
    assert_eq!(eval("{copy}", 3, 2, &[7.0, 8.0, 0.0]), vec![7.0, 8.0]);
    assert_eq!(eval("{copy}", 3, 2, &[7.0, 8.0, 5.0]), vec![7.0, 8.0]);
    assert_eq!(eval("{index}", 3, 3, &[7.0, 8.0, 1.0]), vec![7.0, 8.0, 7.0]);
    assert_eq!(eval("{index}", 3, 2, &[7.0, 8.0, 5.0]), vec![7.0, 8.0]);
    assert_eq!(
        eval("{copy add add}", 3, 2, &[7.0, 8.0, 2.0]),
        vec![7.0, 23.0]
    );
    assert_eq!(
        eval("{copy exch pop}", 3, 3, &[7.0, 8.0, 2.0]),
        vec![7.0, 8.0, 8.0]
    );
    assert_eq!(eval("{copy clear 5}", 3, 1, &[7.0, 8.0, 2.0]), vec![5.0]);
    assert_eq!(eval("{dup 0 gt {dup} if}", 1, 2, &[5.0]), vec![5.0, 5.0]);
    assert_eq!(eval("{dup 0 gt {dup} if}", 1, 2, &[0.0]), vec![0.0, 0.0]);
    assert_eq!(
        eval("{dup 0 gt {dup} {pop 2 3 add} ifelse}", 1, 2, &[5.0]),
        vec![5.0, 5.0]
    );
    assert_eq!(
        eval("{dup 0 gt {dup} {pop 2 3 add} ifelse}", 1, 2, &[-1.0]),
        vec![5.0, 0.0]
    );
    assert_eq!(
        eval("{ {dup} repeat }", 2, 3, &[5.0, 2.0]),
        vec![5.0, 5.0, 5.0]
    );
    assert_eq!(eval("{ {dup} repeat }", 2, 1, &[5.0, 0.0]), vec![5.0]);
    assert_eq!(
        eval("{1 add dup 3 ge {exit} if} loop", 1, 1, &[0.0]),
        vec![3.0]
    );
    assert_eq!(eval("{1 2 add} stopped", 1, 2, &[9.0]), vec![3.0, 0.0]);
    assert_eq!(eval("{pop 0 1 1 4 {add} for}", 1, 1, &[99.0]), vec![10.0]);
    assert_eq!(eval("{ {add} forall }", 2, 1, &[7.0, 8.0]), vec![7.0]);
    assert_eq!(eval("{7 8 counttomark}", 1, 1, &[5.0]), vec![3.0]);
    assert_eq!(
        eval("{mark 7 8 cleartomark 9}", 1, 2, &[5.0]),
        vec![5.0, 9.0]
    );
}

#[test]
fn jit_page_content_roundtrip_and_recompile() {
    let tokens = parse("{dup mul 1 add}").expect("parse");
    let program = Arc::new(torcular_content::ps_ir::compile_tokens(&tokens));
    let mut context = ContextRegisters::default();
    context.write(ContextRegister::PageIndex, 3.0);
    context.write(ContextRegister::PageWidth, 612.0);
    context.write(ContextRegister::FillAlpha, 0.25);

    let content = compile_page_content(
        Arc::clone(&program),
        1,
        1,
        MemoryMode::Owned,
        context.clone(),
    )
    .expect("compile page content");
    assert_eq!(content.target(), PageTarget::Jit);
    assert_eq!(content.mode(), VmMode::Type4);
    assert!(content.is_minimal());
    assert_eq!(content.program_digest(), program.digest());
    assert_eq!(content.context(), &context);
    let bytes = content.encode().expect("encode content");
    let decoded = PageContent::decode(&bytes).expect("decode content");
    assert_eq!(decoded.target(), PageTarget::Jit);
    assert_eq!(decoded.program_digest(), program.digest());
    assert_eq!(decoded.context(), &context);
    assert!(decoded.jit_state().unwrap().compiled_wasm().is_some());
    let restored = restore_page_content(&decoded).expect("restore compiled");
    assert_eq!(eval_compiled(&restored, 1, 1, &[3.0]), vec![10.0]);

    let lazy = PageContent::from_jit(
        Arc::clone(&program),
        context.clone(),
        JitPageState::new(1, 1, false, None).expect("jit state"),
    );
    let lazy_bytes = lazy.encode().expect("encode lazy");
    let lazy_decoded = PageContent::decode(&lazy_bytes).expect("decode lazy");
    assert!(lazy_decoded.jit_state().unwrap().compiled_wasm().is_none());
    let recompiled = restore_page_content(&lazy_decoded).expect("recompile");
    assert_eq!(eval_compiled(&recompiled, 1, 1, &[4.0]), vec![17.0]);
}

#[test]
fn gsave_grestore_and_showpage_use_numeric_host_state() {
    let compiled =
        compile("{dup 1 eq {gsave 1 showpage} {grestore 2} ifelse}", 1, 1).expect("compile");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let scratch = 0u32;
    memory
        .write(
            &mut store,
            host_register_addr(scratch, torcular_content::ps_vm::HostRegister::TextSize) as usize,
            &12.0f32.to_le_bytes(),
        )
        .unwrap();
    memory
        .write(
            &mut store,
            context_register_addr(scratch, ContextRegister::LineWidth) as usize,
            &2.5f32.to_le_bytes(),
        )
        .unwrap();

    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    let mut input = Vec::new();
    for value in [1.0f32, 0.0] {
        input.extend_from_slice(&value.to_le_bytes());
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &input)
        .unwrap();
    assert_eq!(
        eval.call(
            &mut store,
            (scratch as i32, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 2)
        )
        .unwrap(),
        0
    );
    let mut out = [0u8; 8];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut out)
        .unwrap();
    assert_eq!(
        out.as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect::<Vec<_>>(),
        vec![1.0, 2.0],
        "showpage stops the first sample; the second pops the gsave entry"
    );
    let mut word = [0u8; 4];
    memory
        .read(&store, page_count_addr(scratch) as usize, &mut word)
        .unwrap();
    assert_eq!(u32::from_le_bytes(word), 0);
    memory
        .read(&store, gstate_depth_addr(scratch) as usize, &mut word)
        .unwrap();
    assert_eq!(u32::from_le_bytes(word), 0);

    let mut value = [0u8; 4];
    memory
        .read(
            &store,
            host_register_addr(scratch, torcular_content::ps_vm::HostRegister::TextSize) as usize,
            &mut value,
        )
        .unwrap();
    assert_eq!(f32::from_le_bytes(value), 12.0);
    memory
        .read(
            &store,
            context_register_addr(scratch, ContextRegister::LineWidth) as usize,
            &mut value,
        )
        .unwrap();
    assert_eq!(f32::from_le_bytes(value), 2.5);
}

#[test]
fn graphics_state_operators_and_grestore_update_linear_memory() {
    let compiled = compile(
        "{0.5 setgray 3 setlinewidth 2 setlinecap true setstrokeadjust gsave 1 0 0 setrgbcolor 9 setlinewidth 0 setlinecap false setstrokeadjust grestore 1}",
        1,
        1,
    )
    .expect("compile");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    memory
        .write(&mut store, INPUT_OFFSET as usize, &7.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1)
        )
        .unwrap(),
        0
    );
    let read = |store: &wasmi::Store<()>, address: u32| {
        let mut bytes = [0u8; 4];
        memory.read(store, address as usize, &mut bytes).unwrap();
        f32::from_le_bytes(bytes)
    };
    use torcular_content::ps_vm::HostRegister;
    assert_eq!(
        read(&store, context_register_addr(0, ContextRegister::FillRed)),
        0.5
    );
    assert_eq!(
        read(&store, context_register_addr(0, ContextRegister::FillGreen)),
        0.5
    );
    assert_eq!(
        read(&store, context_register_addr(0, ContextRegister::FillBlue)),
        0.5
    );
    assert_eq!(
        read(&store, context_register_addr(0, ContextRegister::LineWidth)),
        3.0
    );
    assert_eq!(
        read(&store, host_register_addr(0, HostRegister::LineCap)),
        2.0
    );
    assert_eq!(
        read(&store, host_register_addr(0, HostRegister::StrokeAdjust)),
        1.0
    );
}

#[test]
fn path_operators_queue_host_commands_and_update_path_registers() {
    let compiled = compile(
        "{1 2 moveto 3 4 lineto 5 6 7 8 9 10 curveto closepath 0 0 10 20 rect fill stroke clip}",
        1,
        1,
    )
    .expect("compile");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    memory
        .write(&mut store, INPUT_OFFSET as usize, &7.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1)
        )
        .unwrap(),
        0
    );
    let mut word = [0u8; 4];
    memory
        .read(&store, host_command_count_addr(0) as usize, &mut word)
        .unwrap();
    assert_eq!(u32::from_le_bytes(word), 8);
    let expected = [
        ("moveto", 2),
        ("lineto", 2),
        ("curveto", 6),
        ("closepath", 0),
        ("rect", 4),
        ("fill", 0),
        ("stroke", 0),
        ("clip", 0),
    ];
    for (index, (name, argc)) in expected.iter().enumerate() {
        let base = host_command_addr(0, index as u32) as usize;
        let mut header = [0u8; 4];
        memory.read(&store, base, &mut header).unwrap();
        let header = u32::from_le_bytes(header);
        let opcode = (header & 0xffff) as u16;
        let count = (header >> 16) as u16;
        assert_eq!(
            torcular_content::ps_vm::HostCommandOpcode::from_u16(opcode)
                .map(torcular_content::ps_vm::HostCommandOpcode::name),
            Some(*name)
        );
        assert_eq!(count, *argc as u16);
    }
    let mut value = [0u8; 4];
    memory
        .read(
            &store,
            host_register_addr(0, torcular_content::ps_vm::HostRegister::PathX) as usize,
            &mut value,
        )
        .unwrap();
    assert_eq!(f32::from_le_bytes(value), 0.0);
    memory
        .read(
            &store,
            host_register_addr(0, torcular_content::ps_vm::HostRegister::PathY) as usize,
            &mut value,
        )
        .unwrap();
    assert_eq!(f32::from_le_bytes(value), 0.0);
}

#[test]
fn current_state_queries_match_assignments() {
    assert_eq!(
        eval("{3 setlinewidth currentlinewidth}", 1, 1, &[0.0]),
        vec![3.0]
    );
    assert_eq!(
        eval("{2 setlinecap currentlinecap}", 1, 1, &[0.0]),
        vec![2.0]
    );
    assert_eq!(
        eval(
            "{0.25 0.5 0.75 setrgbcolor currentrgbcolor add add}",
            1,
            1,
            &[0.0]
        ),
        vec![1.5]
    );
    assert_eq!(
        eval("{1 2 moveto currentpoint add}", 1, 1, &[0.0]),
        vec![3.0]
    );
    assert_eq!(
        eval("{1 0 0 setrgbcolor currentrgbcolor}", 1, 3, &[9.0]),
        vec![1.0, 0.0, 0.0]
    );
    let cmyk = eval(
        "{0.1 0.2 0.3 0.4 setcmykcolor currentcmykcolor add add add}",
        1,
        1,
        &[0.0],
    );
    assert!((cmyk[0] - 1.0).abs() < 1e-6, "{cmyk:?}");
}

#[test]
fn bind_matches_type4_edge_cases() {
    assert_eq!(eval("{1 bind 2}", 1, 1, &[9.0]), vec![2.0]);
    assert_eq!(eval("{mark bind 3}", 1, 1, &[9.0]), vec![3.0]);
    assert_eq!(eval("{{dup mul} bind exec}", 1, 1, &[9.0]), vec![81.0]);
    assert_eq!(eval("{bind 3}", 1, 1, &[9.0]), vec![3.0]);
}

#[test]
fn jit_path_and_state_stream_matches_the_vm() {
    let source = "{0.5 setgray 3 setlinewidth 2 setlinecap 1 setlinejoin 4 setflat true setstrokeadjust false setoverprint newpath 1 2 moveto 3 4 lineto 5 6 7 8 9 10 curveto closepath 0 0 10 20 rect fill stroke clip}";
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let mut vm = Vm::<()>::new_type4();
    vm.push(Value::Number(7.0));
    vm.push_compiled(program.clone());
    assert_eq!(vm.run().expect("run"), RunOutcome::Completed);
    let vm_commands: Vec<(u16, Vec<f32>)> = vm
        .host_commands()
        .iter()
        .map(|command| (command.opcode, command.args.to_vec()))
        .collect();

    let compiled = compile_ir(&program, 1, 1).expect("compile IR");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    memory
        .write(&mut store, INPUT_OFFSET as usize, &7.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1)
        )
        .unwrap(),
        0
    );
    let mut word = [0u8; 4];
    memory
        .read(&store, host_command_count_addr(0) as usize, &mut word)
        .unwrap();
    assert_eq!(u32::from_le_bytes(word), vm_commands.len() as u32);
    for (index, (opcode, args)) in vm_commands.iter().enumerate() {
        let base = host_command_addr(0, index as u32) as usize;
        memory.read(&store, base, &mut word).unwrap();
        let header = u32::from_le_bytes(word);
        assert_eq!((header & 0xffff) as u16, *opcode);
        let argc = (header >> 16) as usize;
        let mut jit_args = Vec::new();
        for argument in 0..argc {
            let mut bytes = [0u8; 4];
            memory
                .read(&store, base + 4 + argument * 4, &mut bytes)
                .unwrap();
            jit_args.push(f32::from_le_bytes(bytes));
        }
        assert_eq!(jit_args, args[..argc], "command {index}");
    }
    let read = |address: u32| {
        let mut bytes = [0u8; 4];
        memory.read(&store, address as usize, &mut bytes).unwrap();
        f32::from_le_bytes(bytes)
    };
    for register in [
        ContextRegister::LineWidth,
        ContextRegister::FillRed,
        ContextRegister::FillGreen,
        ContextRegister::FillBlue,
    ] {
        assert_eq!(
            read(context_register_addr(0, register)),
            vm.read_context(register),
            "context {register:?}"
        );
    }
    for register in [
        HostRegister::LineCap,
        HostRegister::LineJoin,
        HostRegister::Flatness,
        HostRegister::StrokeAdjust,
        HostRegister::Overprint,
        HostRegister::PathX,
        HostRegister::PathY,
        HostRegister::PathSubpathCount,
    ] {
        assert_eq!(
            read(host_register_addr(0, register)),
            vm.read_host(register),
            "host {register:?}"
        );
    }
}

#[test]
fn text_and_cmyk_state_matches_the_vm() {
    let source = "{0.25 setfillgray 1 0 0 setstrokergbcolor 0.1 0.2 0.3 0.4 setfillcmykcolor 5 setcharspacing 6 setwordspacing 90 sethorizontalscale 1 2 3 4 5 6 settextmatrix}";
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let mut vm = Vm::<()>::new_type4();
    vm.push(Value::Number(7.0));
    vm.push_compiled(program.clone());
    assert_eq!(vm.run().expect("run"), RunOutcome::Completed);

    let compiled = compile_ir(&program, 1, 1).expect("compile IR");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    memory
        .write(&mut store, INPUT_OFFSET as usize, &7.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1)
        )
        .unwrap(),
        0
    );
    for register in [
        HostRegister::FillCyan,
        HostRegister::FillMagenta,
        HostRegister::FillYellow,
        HostRegister::FillBlack,
        HostRegister::FillColorSpace,
        HostRegister::StrokeColorSpace,
        HostRegister::TextCharSpacing,
        HostRegister::TextWordSpacing,
        HostRegister::TextHorizontalScale,
        HostRegister::TextMatrixA,
        HostRegister::TextMatrixF,
    ] {
        let mut bytes = [0u8; 4];
        memory
            .read(&store, host_register_addr(0, register) as usize, &mut bytes)
            .unwrap();
        assert_eq!(
            f32::from_le_bytes(bytes),
            vm.read_host(register),
            "host {register:?}"
        );
    }
}

#[test]
fn concat_and_currentmatrix_match_the_vm_stream() {
    let source = "{2 0 0 2 1 2 concat 1 0 0 1 3 4 concat currentmatrix}";
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let mut vm = Vm::<()>::new_type4();
    vm.write_context(ContextRegister::MatrixA, 1.0);
    vm.write_context(ContextRegister::MatrixD, 1.0);
    vm.push(Value::Number(0.0));
    vm.push_compiled(program.clone());
    assert_eq!(vm.run().expect("run"), RunOutcome::Completed);
    let vm_numbers: Vec<f32> = vm
        .operands()
        .iter()
        .filter_map(Value::as_number)
        .skip(1)
        .collect();
    assert_eq!(vm_numbers, vec![2.0, 0.0, 0.0, 2.0, 7.0, 10.0]);

    let compiled = compile_ir(&program, 1, 6).expect("compile IR");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    memory
        .write(&mut store, INPUT_OFFSET as usize, &0.0f32.to_le_bytes())
        .unwrap();
    for register in [ContextRegister::MatrixA, ContextRegister::MatrixD] {
        memory
            .write(
                &mut store,
                context_register_addr(0, register) as usize,
                &1.0f32.to_le_bytes(),
            )
            .unwrap();
    }
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1)
        )
        .unwrap(),
        0
    );
    let mut output = [0u8; 6 * 4];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut output)
        .unwrap();
    let values: Vec<f32> = output
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    assert_eq!(values, vec![2.0, 0.0, 0.0, 2.0, 7.0, 10.0]);
    let mut word = [0u8; 4];
    memory
        .read(&store, host_command_count_addr(0) as usize, &mut word)
        .unwrap();
    assert_eq!(u32::from_le_bytes(word), 2);
    let mut header = [0u8; 4];
    memory
        .read(&store, host_command_addr(0, 0) as usize, &mut header)
        .unwrap();
    assert_eq!(
        u32::from_le_bytes(header) & 0xffff,
        torcular_content::ps_vm::HostCommandOpcode::Concat as u32
    );
}

#[test]
fn instrumented_jit_records_a_pc_sample_ring() {
    let program = Arc::new(torcular_content::ps_ir::compile_tokens(
        &parse("{1 2 add 3 mul}").expect("parse"),
    ));
    let compiled = compile_ir_instrumented(&program, 1, 1, MemoryMode::Owned).expect("compile");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    memory
        .write(&mut store, INPUT_OFFSET as usize, &0.0f32.to_le_bytes())
        .unwrap();
    memory
        .write(
            &mut store,
            sample_period_addr(0) as usize,
            &1u32.to_le_bytes(),
        )
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1)
        )
        .unwrap(),
        0
    );
    let mut word = [0u8; 4];
    memory
        .read(&store, sample_count_addr(0) as usize, &mut word)
        .unwrap();
    assert!(u32::from_le_bytes(word) > 0);
    memory
        .read(&store, sample_ring_count_addr(0) as usize, &mut word)
        .unwrap();
    let samples = u32::from_le_bytes(word);
    assert!(samples > 0);
    let mut indices = Vec::new();
    for index in 0..samples.min(8) {
        memory
            .read(&store, sample_ring_addr(0, index) as usize, &mut word)
            .unwrap();
        indices.push(u32::from_le_bytes(word));
    }
    assert!(indices
        .iter()
        .all(|index| (*index as usize) < compiled.pc_map.len()));
}

#[test]
fn tagged_names_strings_dicts_arrays_and_save_restore() {
    // Literal names and strings.
    assert_eq!(eval("{/x 5 def /x load}", 1, 1, &[0.0]), vec![5.0]);
    assert_eq!(
        eval("{/x 1 def /x 2 store /x load}", 1, 1, &[0.0]),
        vec![2.0]
    );
    assert_eq!(eval("{(abc) length}", 1, 1, &[0.0]), vec![3.0]);
    assert_eq!(eval("{/hello length}", 1, 1, &[0.0]), vec![5.0]);
    assert_eq!(eval("{(abc) 0 get}", 1, 1, &[0.0]), vec![97.0]);
    // Arrays and dictionaries (containers are fetched with `load`, since
    // executable names are still rejected).
    assert_eq!(
        eval("{[10 20 30] dup 1 get exch 0 get add}", 1, 1, &[0.0]),
        vec![30.0]
    );
    assert_eq!(
        eval("{<< /a 4 /b 5 >> dup /a get exch /b get add}", 1, 1, &[0.0]),
        vec![9.0]
    );
    assert_eq!(
        eval(
            "{/d 1 dict def /d load /a 3 put /d load /a get}",
            1,
            1,
            &[0.0]
        ),
        vec![3.0]
    );
    assert_eq!(
        eval(
            "{/d 1 dict def /d load /a 3 put /d load /a known}",
            1,
            1,
            &[0.0]
        ),
        vec![1.0]
    );
    assert_eq!(
        eval(
            "{/d 1 dict def /d load /a 3 put /d load /a undef /d load /a known}",
            1,
            1,
            &[0.0]
        ),
        vec![0.0]
    );
    assert_eq!(
        eval(
            "{/d 1 dict def /d load /a 1 put /d load maxlength}",
            1,
            1,
            &[0.0]
        ),
        vec![1.0]
    );
    assert_eq!(eval("{3 dict maxlength}", 1, 1, &[0.0]), vec![3.0]);
    assert_eq!(eval("{<< >> maxlength}", 1, 1, &[0.0]), vec![0.0]);
    assert_eq!(
        eval(
            "{/d 3 dict def /d load /a 1 put /d load maxlength}",
            1,
            1,
            &[0.0]
        ),
        vec![3.0]
    );
    assert_eq!(
        eval(
            "{1 dict begin countdictstack end countdictstack}",
            1,
            2,
            &[0.0]
        ),
        vec![3.0, 2.0]
    );
    assert_eq!(
        eval("{1 dict begin cleardictstack countdictstack}", 1, 1, &[0.0]),
        vec![2.0]
    );
    assert_eq!(
        eval("{/a 1 def /a where pop pop 4}", 1, 1, &[0.0]),
        vec![4.0]
    );
    assert_eq!(eval("{/missing where pop 5}", 1, 1, &[0.0]), vec![5.0]);
    // Shared and cyclic containers.
    assert_eq!(
        eval(
            "{/a 2 array def /b /a load def /b load 0 7 put /a load 0 get}",
            1,
            1,
            &[0.0]
        ),
        vec![7.0]
    );
    assert_eq!(
        eval(
            "{/a 1 array def /a load 0 /a load put /a load 0 get 0 get length}",
            1,
            1,
            &[0.0]
        ),
        vec![1.0]
    );
    assert_eq!(
        eval(
            "{/d 1 dict def /d load /self /d load put /d load /self get /self get /x known}",
            1,
            1,
            &[0.0]
        ),
        vec![0.0]
    );
    assert_eq!(
        eval(
            "{/d 1 dict def /d load /self /d load put /d load /self get /self get /self known}",
            1,
            1,
            &[0.0]
        ),
        vec![1.0]
    );
    assert_eq!(
        eval(
            "{/s (abc) def /s load 1 90 put /s load 1 get}",
            1,
            1,
            &[0.0]
        ),
        vec![90.0]
    );
    // save/restore reverts dictionary/array/string mutations and the dict stack.
    assert_eq!(
        eval(
            "{/a 1 def save /a 9 store /a load exch restore /a load}",
            1,
            2,
            &[0.0]
        ),
        vec![9.0, 1.0]
    );
    assert_eq!(
        eval(
            "{/a 2 array def /a load 0 5 put save /a load 0 9 put /a load 0 get exch restore /a load 0 get}",
            1,
            2,
            &[0.0]
        ),
        vec![9.0, 5.0]
    );
    assert_eq!(
        eval(
            "{/s (abc) def save /s load 0 65 put /s load 0 get exch restore /s load 0 get}",
            1,
            2,
            &[0.0]
        ),
        vec![65.0, 97.0]
    );
    assert_eq!(
        eval(
            "{/a 1 def /d 1 dict def save /d load begin /z 3 def end restore /d load /z known /a load}",
            1,
            2,
            &[0.0]
        ),
        vec![0.0, 1.0]
    );
    assert_eq!(
        eval(
            "{/d 1 dict def save /d load begin end restore countdictstack}",
            1,
            1,
            &[0.0]
        ),
        vec![2.0]
    );
}

#[test]
fn imported_memory_supplied_scratch_keeps_heap_relative_and_resets_per_sample() {
    let compiled = compile_with("{/x 5 def /x load}", 1, 1, MemoryMode::Imported)
        .expect("compile imported data program");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let scratch = 4096u32;
    let scratch_end = scratch + SCRATCH_BYTES;
    let input = scratch_end + 64;
    let output = input + 16;
    let pages = (output + 64).div_ceil(65536);
    let memory = wasmi::Memory::new(&mut store, wasmi::MemoryType::new(pages, None)).unwrap();
    let mut linker = host_linker(&engine);
    linker.define("env", "memory", memory).unwrap();
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let guard = [0xABu8; 16];
    memory
        .write(&mut store, (scratch - guard.len() as u32) as usize, &guard)
        .unwrap();
    memory
        .write(&mut store, scratch_end as usize, &guard)
        .unwrap();
    memory
        .write(&mut store, input as usize, &0.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(&mut store, (scratch as i32, input as i32, output as i32, 2))
            .unwrap(),
        0
    );
    assert_eq!(
        memory.size(&store),
        u64::from(pages),
        "the JIT must not grow host memory"
    );
    let mut before = [0u8; 16];
    memory
        .read(&store, (scratch - guard.len() as u32) as usize, &mut before)
        .unwrap();
    assert_eq!(before, guard);
    let mut after = [0u8; 16];
    memory
        .read(&store, scratch_end as usize, &mut after)
        .unwrap();
    assert_eq!(after, guard, "heap writes must stay inside SCRATCH_BYTES");
    let mut output_bytes = [0u8; 8];
    memory
        .read(&store, output as usize, &mut output_bytes)
        .unwrap();
    let values: Vec<f32> = output_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    assert_eq!(values, vec![5.0, 5.0]);
}

#[test]
fn imported_memory_keeps_large_font_tables_inside_scratch() {
    let widths: Vec<f32> = (0..65_536)
        .map(|index| if index % 2 == 0 { 1.0 } else { 2.0 })
        .collect();
    let fonts = vec![(1, FontMetrics::new_with_code_bytes(widths, 0.0, 2))];
    let source = "{1 setfontid 10 setfontsize 1 0 0 1 0 0 settextmatrix <00410042fffeffff> show}";
    let compiled = compile_with_mode_and_fonts(
        source,
        1,
        1,
        MemoryMode::Imported,
        VmMode::PostScript,
        &fonts,
    )
    .expect("compile imported font table");
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let scratch = 4096u32;
    let scratch_end = scratch + SCRATCH_BYTES;
    let input = scratch_end + 64;
    let output = input + 64;
    let pages = (output + 64).div_ceil(65_536);
    let memory = wasmi::Memory::new(&mut store, wasmi::MemoryType::new(pages, None)).unwrap();
    let mut linker = host_linker(&engine);
    linker.define("env", "memory", memory).unwrap();
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate imported font module");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let guard = [0xCDu8; 16];
    memory
        .write(&mut store, (scratch - 16) as usize, &guard)
        .unwrap();
    memory
        .write(&mut store, scratch_end as usize, &guard)
        .unwrap();
    memory
        .write(&mut store, input as usize, &0.0f32.to_le_bytes())
        .unwrap();
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(&mut store, (scratch as i32, input as i32, output as i32, 1))
            .unwrap(),
        0
    );
    assert_eq!(memory.size(&store), u64::from(pages));
    let mut before = [0u8; 16];
    memory
        .read(&store, (scratch - 16) as usize, &mut before)
        .unwrap();
    assert_eq!(before, guard);
    let mut after = [0u8; 16];
    memory
        .read(&store, scratch_end as usize, &mut after)
        .unwrap();
    assert_eq!(after, guard, "font tables must stay inside SCRATCH_BYTES");
}

#[test]
fn tagged_heap_edge_cases() {
    // Indirect name values still report their character length.
    assert_eq!(
        eval("{/n /abc def /n load length}", 1, 1, &[0.0]),
        vec![3.0]
    );
    // `where` yields a usable dictionary on the found branch.
    assert_eq!(
        eval("{/a 1 def /a where pop /a known}", 1, 1, &[0.0]),
        vec![1.0]
    );
    assert_eq!(
        eval("{/a 1 def currentdict /a known}", 1, 1, &[0.0]),
        vec![1.0]
    );
    // Nested saves restore to the requested frame.
    assert_eq!(
        eval(
            "{/a 1 def save /a 2 store save /a 3 store restore /a load exch restore /a load}",
            1,
            2,
            &[0.0]
        ),
        vec![2.0, 1.0]
    );
    // restore also accepts the numeric save id (first save in a sample is 1).
    assert_eq!(
        eval(
            "{/a 1 def save pop /a 2 store 1 restore /a load}",
            1,
            1,
            &[0.0]
        ),
        vec![1.0]
    );
    // Per-sample reset: each sample starts with a fresh heap and dictionary.
    assert_eq!(
        eval(
            "{/a 1 array def /a load 0 /a load put /a load 0 get 0 get length}",
            1,
            1,
            &[0.0, 0.0]
        ),
        vec![1.0, 1.0]
    );
}

fn vm_page_state_with_fonts_and_context_input(
    source: &str,
    mode: VmMode,
    fonts: &[(u32, FontMetrics)],
    context: Option<&ContextRegisters>,
    input: f32,
) -> (Vec<HostCommand>, Vec<f32>, Vec<f32>) {
    let tokens = parse_ps_program(source).expect("parse VM page source");
    let program = compile_program(&tokens);
    let mut vm = match mode {
        VmMode::PostScript => Vm::<()>::default(),
        VmMode::Type4 => Vm::new_type4(),
    };
    if let Some(context) = context {
        for register in ContextRegister::ALL {
            vm.write_context(register, context.read(register));
        }
    }
    for (id, metrics) in fonts {
        vm.define_font(*id, metrics.clone());
    }
    vm.push(Value::Number(input));
    vm.push_compiled(program);
    let outcome = vm.run().expect("run VM page program");
    assert!(
        matches!(outcome, RunOutcome::Completed | RunOutcome::PageBoundary),
        "unexpected VM outcome {outcome:?}"
    );
    let commands = vm.host_commands().to_vec();
    let context = ContextRegister::ALL
        .iter()
        .map(|register| vm.read_context(*register))
        .collect();
    let host = HostRegister::ALL
        .iter()
        .map(|register| vm.read_host(*register))
        .collect();
    (commands, context, host)
}

fn jit_page_state(
    compiled: &Compiled,
    inputs: usize,
    outputs: usize,
    data: &[f32],
) -> (Vec<(u16, u16, [f32; 8])>, Vec<f32>, Vec<f32>) {
    jit_page_state_with_context(compiled, inputs, outputs, data, None)
}

fn jit_page_state_with_context(
    compiled: &Compiled,
    inputs: usize,
    _outputs: usize,
    data: &[f32],
    context: Option<&ContextRegisters>,
) -> (Vec<(u16, u16, [f32; 8])>, Vec<f32>, Vec<f32>) {
    assert_eq!(data.len() % inputs, 0);
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, ());
    let linker = host_linker(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let default_context = ContextRegisters::default();
    let context = context.unwrap_or(&default_context);
    for register in ContextRegister::ALL {
        memory
            .write(
                &mut store,
                context_register_addr(0, register) as usize,
                &context.read(register).to_le_bytes(),
            )
            .unwrap();
    }
    let mut input_bytes = Vec::with_capacity(data.len() * 4);
    for value in data {
        input_bytes.extend_from_slice(&value.to_le_bytes());
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &input_bytes)
        .unwrap();
    let count = (data.len() / inputs) as i32;
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, count)
        )
        .unwrap(),
        0
    );
    let mut word = [0u8; 4];
    memory
        .read(&store, host_command_count_addr(0) as usize, &mut word)
        .unwrap();
    let command_count = u32::from_le_bytes(word);
    let mut commands = Vec::new();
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
    let read = |store: &wasmi::Store<()>, address: u32| {
        let mut bytes = [0u8; 4];
        memory.read(store, address as usize, &mut bytes).unwrap();
        f32::from_le_bytes(bytes)
    };
    let context = ContextRegister::ALL
        .iter()
        .map(|register| read(&store, context_register_addr(0, *register)))
        .collect();
    let host = HostRegister::ALL
        .iter()
        .map(|register| read(&store, host_register_addr(0, *register)))
        .collect();
    (commands, context, host)
}

fn assert_page_state_matches(source: &str, mode: VmMode) {
    assert_page_state_matches_with_fonts(source, mode, &[]);
}

fn assert_page_state_matches_with_fonts(source: &str, mode: VmMode, fonts: &[(u32, FontMetrics)]) {
    assert_page_state_matches_with_fonts_and_context(source, mode, fonts, None);
}

fn assert_page_state_matches_with_fonts_and_context(
    source: &str,
    mode: VmMode,
    fonts: &[(u32, FontMetrics)],
    context: Option<&ContextRegisters>,
) {
    assert_page_state_matches_input(source, mode, fonts, context, 0.0);
}

fn assert_page_state_matches_input(
    source: &str,
    mode: VmMode,
    fonts: &[(u32, FontMetrics)],
    context: Option<&ContextRegisters>,
    input: f32,
) {
    let tokens = parse_ps_program(source).expect("parse page source");
    let program = compile_program(&tokens);
    let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, fonts)
        .expect("compile");
    let (vm_commands, vm_context, vm_host) =
        vm_page_state_with_fonts_and_context_input(source, mode, fonts, context, input);
    let (jit_commands, jit_context, jit_host) =
        jit_page_state_with_context(&compiled, 1, 1, &[input], context);
    assert_eq!(
        jit_commands.len(),
        vm_commands.len(),
        "command count mismatch for {mode:?}\nsource: {source}\nvm: {vm_commands:?}\njit: {jit_commands:?}"
    );
    for (index, (vm_command, jit_command)) in
        vm_commands.iter().zip(jit_commands.iter()).enumerate()
    {
        let (jit_op, jit_argc, jit_args) = jit_command;
        assert_eq!(
            *jit_op, vm_command.opcode,
            "opcode mismatch at command {index} for {mode:?}\nsource: {source}\nvm: {vm_commands:?}\njit: {jit_commands:?}"
        );
        assert!(
            (*jit_argc as usize) <= 8,
            "invalid JIT argc at command {index}"
        );
        assert_eq!(
            jit_args.map(f32::to_bits),
            vm_command.args.map(f32::to_bits),
            "args mismatch at command {index} ({}) for {mode:?}\nsource: {source}",
            vm_command.opcode_name().unwrap_or("?")
        );
    }
    assert_eq!(jit_context.len(), vm_context.len());
    for (register, (vm_value, jit_value)) in ContextRegister::ALL
        .iter()
        .zip(vm_context.iter().zip(jit_context.iter()))
    {
        assert_eq!(
            jit_value.to_bits(),
            vm_value.to_bits(),
            "context {register:?} mismatch for {mode:?}\nsource: {source}"
        );
    }
    for (register, (vm_value, jit_value)) in HostRegister::ALL
        .iter()
        .zip(vm_host.iter().zip(jit_host.iter()))
    {
        assert_eq!(
            jit_value.to_bits(),
            vm_value.to_bits(),
            "host {register:?} mismatch for {mode:?}\nsource: {source}"
        );
    }
}

#[test]
fn postscript_state_command_stream_matches_vm() {
    let source = "0.5 setgray 3 setlinewidth 2 setlinecap 1 setlinejoin 4 setflat \
5 setmiterlimit true setstrokeadjust false setoverprint [1 /x 2 3 4 5 6 7] 1.5 setdash \
0.25 setfillgray 1 0 0 setstrokergbcolor 0.1 0.2 0.3 0.4 setfillcmykcolor \
gsave 9 setlinewidth 1 0 0 setrgbcolor 0.2 0.3 0.4 setcmykcolor grestore \
newpath 1 2 moveto 3 4 lineto 5 6 7 8 9 10 curveto closepath 0 0 10 20 rect \
fill stroke clip";
    assert_page_state_matches(source, VmMode::PostScript);

    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let compiled = compile_ir_for_mode(&program, 1, 1, MemoryMode::Owned, VmMode::PostScript)
        .expect("compile PostScript");
    let (commands, _, _) = jit_page_state(&compiled, 1, 1, &[0.0]);
    let opcodes: Vec<u16> = commands.iter().map(|(opcode, _, _)| *opcode).collect();
    for expected in [
        HostCommandOpcode::SaveState,
        HostCommandOpcode::RestoreState,
        HostCommandOpcode::SetFillColorSpace,
        HostCommandOpcode::SetStrokeColorSpace,
        HostCommandOpcode::SetFillColor,
        HostCommandOpcode::SetStrokeColor,
        HostCommandOpcode::SetLineWidth,
        HostCommandOpcode::SetLineCap,
        HostCommandOpcode::SetLineJoin,
        HostCommandOpcode::SetMiterLimit,
        HostCommandOpcode::SetDash,
        HostCommandOpcode::SetFlat,
        HostCommandOpcode::SetStrokeAdjust,
        HostCommandOpcode::SetOverprint,
    ] {
        assert!(
            opcodes.contains(&(expected as u16)),
            "missing {} in {opcodes:?}",
            expected.name()
        );
    }
    // Paint colour commands carry five args (space + up to four components).
    let color = commands
        .iter()
        .find(|(opcode, _, _)| *opcode == HostCommandOpcode::SetStrokeColor as u16)
        .expect("stroke colour command");
    assert_eq!(color.1, 5);
    let dash = commands
        .iter()
        .find(|(opcode, _, _)| *opcode == HostCommandOpcode::SetDash as u16)
        .expect("setdash command");
    assert_eq!(dash.1, 8);
    assert_eq!(dash.2[0], 1.5);
    assert_eq!(dash.2[1], 6.0);
    assert_eq!(dash.2[2..8], [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
}

#[test]
fn type4_mode_suppresses_state_commands_but_matches_vm() {
    let source = "0.5 setgray 3 setlinewidth 2 setlinecap 1 setlinejoin 4 setflat \
true setstrokeadjust false setoverprint [1 2] 0.5 setdash 0.25 setfillgray \
1 0 0 setstrokergbcolor 0.1 0.2 0.3 0.4 setfillcmykcolor \
gsave 9 setlinewidth 1 0 0 setrgbcolor grestore newpath 1 2 moveto 3 4 lineto \
fill stroke clip";
    assert_page_state_matches(source, VmMode::Type4);
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let compiled = compile_ir_for_mode(&program, 1, 1, MemoryMode::Owned, VmMode::Type4)
        .expect("compile Type4");
    let (commands, _, _) = jit_page_state(&compiled, 1, 1, &[0.0]);
    for (opcode, _, _) in &commands {
        for forbidden in [
            HostCommandOpcode::SaveState,
            HostCommandOpcode::RestoreState,
            HostCommandOpcode::SetFillColorSpace,
            HostCommandOpcode::SetStrokeColorSpace,
            HostCommandOpcode::SetFillColor,
            HostCommandOpcode::SetStrokeColor,
            HostCommandOpcode::SetLineWidth,
            HostCommandOpcode::SetLineCap,
            HostCommandOpcode::SetLineJoin,
            HostCommandOpcode::SetMiterLimit,
            HostCommandOpcode::SetDash,
            HostCommandOpcode::SetFlat,
            HostCommandOpcode::SetStrokeAdjust,
            HostCommandOpcode::SetOverprint,
        ] {
            assert_ne!(
                *opcode,
                forbidden as u16,
                "Type4 stream unexpectedly contained {}",
                forbidden.name()
            );
        }
    }
}

#[test]
fn fidelity_state_ops_match_vm_in_both_modes() {
    let sources = [
        "0.25 setfillalpha 0.75 setstrokealpha 1 setblendmode 2 settextrendermode \
currentfillalpha currentstrokealpha currentblendmode currenttextrendermode",
        "/Multiply setblendmode currentblendmode",
        "(Screen) setblendmode currentblendmode",
        "/m /Overlay def /m load setblendmode currentblendmode",
        "/m (HardLight) def /m load setblendmode currentblendmode",
        "(ColorBurn) 0 get pop /m (ColorBurn) def /m load setblendmode currentblendmode",
        "-2.5 setblendmode currentblendmode 0.5 setblendmode currentblendmode",
        "gsave 0.25 setfillalpha 0.5 setstrokealpha /Lighten setblendmode 4 settextrendermode \
grestore currentfillalpha currentstrokealpha currentblendmode currenttextrendermode",
        "/p { 0.2 setfillalpha /Darken setblendmode } def /p load exec \
currentfillalpha currentblendmode",
        "1.5 setfillalpha -3 settextrendermode currentfillalpha currenttextrendermode",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches(source, mode);
        }
    }
}

#[test]
fn group_pattern_and_shading_ops_match_vm_in_both_modes() {
    let sources = [
        "0 0 10 20 rect fillstroke eofillstroke",
        "1 2 3 4 5 6 7 setfillpattern 8 9 10 11 12 13 14 setstrokepattern",
        "-2.5 1 2 3 4 5 6 setfillpattern 1.5 2 3 4 5 6 7 setstrokepattern",
        "1 begingroup 0.5 setlinewidth 7 endgroup",
        "1.9 begingroup -3.7 begingroup 255 endgroup endgroup",
        "1 setsoftmask clearsoftmask",
        "-2.5 setsoftmask 3.7 setsoftmask clearsoftmask",
        "2 0 0 2 10 20 concat 1 showshading",
        "-2.5 0 0 1 5 6 concat 7 showshading 0.5 setlinewidth 2 showshading",
        "1e20 begingroup 1e20 1 2 3 4 5 6 setfillpattern 1e20 setsoftmask 1e20 showshading",
        "1e-45 begingroup 1e-45 1 2 3 4 5 6 setfillpattern 1e-45 setsoftmask 1e-45 showshading",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches(source, mode);
        }
    }
}

#[test]
fn command_queue_capacity_is_enforced_at_compile_time() {
    let capacity = JIT_HOST_COMMAND_CAPACITY as usize;
    let over_state = format!("{}1", "0 setlinewidth ".repeat(capacity + 1));
    assert!(matches!(
        compile_with_mode(&over_state, 1, 1, MemoryMode::Owned, VmMode::PostScript),
        Err(Error::Unsupported(_))
    ));
    assert!(compile_with_mode(&over_state, 1, 1, MemoryMode::Owned, VmMode::Type4).is_ok());

    let exact_state = format!("{}1", "0 setlinewidth ".repeat(capacity));
    let compiled = compile_with_mode(&exact_state, 1, 1, MemoryMode::Owned, VmMode::PostScript)
        .expect("exactly capacity commands fit");
    let (commands, _, _) = jit_page_state(&compiled, 1, 1, &[0.0]);
    assert_eq!(commands.len(), capacity);

    let over_path = format!("{}1", "newpath ".repeat(capacity + 1));
    assert!(matches!(
        compile_with_mode(&over_path, 1, 1, MemoryMode::Owned, VmMode::PostScript),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        compile_with_mode(&over_path, 1, 1, MemoryMode::Owned, VmMode::Type4),
        Err(Error::Unsupported(_))
    ));

    let loop_state = format!("{} {{gsave grestore}} repeat", capacity);
    assert!(matches!(
        compile_with_mode(&loop_state, 1, 1, MemoryMode::Owned, VmMode::PostScript),
        Err(Error::Unsupported(_))
    ));
    assert!(compile_with_mode(&loop_state, 1, 1, MemoryMode::Owned, VmMode::Type4).is_ok());
}

#[test]
fn compile_options_and_page_content_preserve_postscript_protocol() {
    let options = CompileOptions::postscript(MemoryMode::Owned);
    assert_eq!(options.mode, VmMode::PostScript);
    let tokens =
        parse_ps_program("{3 setlinewidth 0.5 0 0 setrgbcolor gsave 1 setlinecap grestore}")
            .expect("parse");
    let program = compile_program(&tokens);
    let compiled = compile_ir_with_compile_options(&program, 1, 1, options).expect("compile");
    let (commands, _, _) = jit_page_state(&compiled, 1, 1, &[0.0]);
    assert!(commands
        .iter()
        .any(|(opcode, _, _)| *opcode == HostCommandOpcode::SaveState as u16));

    let content = compile_page_content_with_mode(
        program,
        1,
        1,
        MemoryMode::Owned,
        ContextRegisters::default(),
        VmMode::PostScript,
    )
    .expect("compile page content");
    assert_eq!(content.mode(), VmMode::PostScript);
    let restored = restore_page_content(&content).expect("restore page content");
    let (restored_commands, _, _) = jit_page_state(&restored, 1, 1, &[0.0]);
    assert_eq!(restored_commands.len(), commands.len());
    assert_eq!(
        restored_commands
            .iter()
            .map(|(opcode, _, _)| *opcode)
            .collect::<Vec<_>>(),
        commands
            .iter()
            .map(|(opcode, _, _)| *opcode)
            .collect::<Vec<_>>()
    );

    let decoded = PageContent::decode(&content.encode().expect("encode")).expect("decode");
    assert_eq!(decoded.mode(), VmMode::PostScript);
    let lazy = PageContent::from_jit_with_mode(
        decoded.shared_program(),
        decoded.context().clone(),
        JitPageState::new(1, 1, false, None).expect("lazy JIT state"),
        VmMode::PostScript,
    );
    let recompiled = restore_page_content(&lazy).expect("recompile lazy page content");
    let (lazy_commands, _, _) = jit_page_state(&recompiled, 1, 1, &[0.0]);
    assert_eq!(lazy_commands, restored_commands);
}

#[test]
fn showpage_command_argument_matches_vm() {
    let source = "{newpath 1 2 moveto 3 4 lineto stroke showpage}";
    assert_page_state_matches(source, VmMode::PostScript);
    assert_page_state_matches(source, VmMode::Type4);
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    for mode in [VmMode::PostScript, VmMode::Type4] {
        let compiled =
            compile_ir_for_mode(&program, 1, 1, MemoryMode::Owned, mode).expect("compile showpage");
        let (commands, _, _) = jit_page_state(&compiled, 1, 1, &[0.0]);
        let showpage = commands
            .iter()
            .find(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowPage as u16)
            .expect("showpage command");
        assert_eq!(showpage.2[0], 1.0);
    }
}

#[test]
fn show_matches_vm_for_baked_encodings_and_modes() {
    let mut one_widths = vec![0.0f32; 256];
    one_widths[b' ' as usize] = 0.25;
    one_widths[b'A' as usize] = 0.5;
    one_widths[b'B' as usize] = 1.0;
    let one = FontMetrics::new(one_widths, 0.0);

    let mut two_widths = vec![0.0f32; 65_536];
    two_widths[0x0102] = 0.25;
    two_widths[0x0041] = 0.5;
    two_widths[0x0020] = 0.75;
    let two = FontMetrics::new_with_code_bytes(two_widths, 0.0, 2);

    let mut sjis_widths = vec![0.0f32; 65_536];
    sjis_widths[0x82a0] = 0.75;
    sjis_widths[0x0041] = 0.5;
    sjis_widths[0x0020] = 0.25;
    let sjis = FontMetrics::new_with_encoding(sjis_widths, 0.0, 3, false);

    let mut gbk_widths = vec![0.0f32; 65_536];
    gbk_widths[0xb0a1] = 0.25;
    gbk_widths[0x0042] = 0.5;
    let gbk = FontMetrics::new_with_encoding(gbk_widths, 0.0, 4, false);

    let mut vertical_widths = vec![0.0f32; 65_536];
    vertical_widths[1] = -1.0;
    vertical_widths[0x0020] = 0.5;
    let vertical = FontMetrics::new_with_encoding(vertical_widths, 0.0, 2, true);

    let fonts = vec![(1, one), (2, two), (3, sjis), (4, gbk), (5, vertical)];
    let sources = [
        "(AB) show",
        "1 setfontid 12 setfontsize (A B) show",
        "1 setfontid 12 setfontsize 2 setcharspacing 3 setwordspacing 80 sethorizontalscale (A B) show",
        "2 setfontid 10 setfontsize (\\001\\002\\000A) show",
        "2 setfontid 10 setfontsize 100 setwordspacing (\\000\\040) show",
        "3 setfontid 10 setfontsize (\\202\\240A) show",
        "4 setfontid 10 setfontsize (\\260\\241B) show",
        "5 setfontid 10 setfontsize 1 0 1 0 10 20 settextmatrix (\\000\\001) show",
        "5 setfontid 10 setfontsize 2 setcharspacing 3 setwordspacing 80 sethorizontalscale 1 0 1 0 10 20 settextmatrix (\\000\\040\\000\\001) show",
        "1 setfontid 10 setfontsize 1 2 3 4 5 6 settextmatrix gsave 20 setfontsize 5 setcharspacing 90 sethorizontalscale 0 0 1 0 7 8 settextmatrix 2 setfontid (\\001\\002) show grestore (AB) show",
        "0 setfontid 0 setfontsize 0 sethorizontalscale (A) show",
        "9 setfontid 10 setfontsize (AB) show",
        "1 setfontid 10 setfontsize (AB) /show exec",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }
}

#[test]
fn runtime_procedure_show_matches_vm_with_fonts() {
    let mut widths = vec![0.0f32; 256];
    widths[b'A' as usize] = 0.5;
    widths[b' ' as usize] = 0.25;
    let fonts = vec![(7, FontMetrics::new(widths, 0.0))];
    let sources = [
        "{/p { 7 setfontid 10 setfontsize (A A) show } def /p load exec}",
        "{/p { 7 setfontid 10 setfontsize 2 setcharspacing (A) show } def /p load exec}",
        "{/p { 7 setfontid 10 setfontsize gsave 2 setcharspacing (A A) show grestore (A) show } def /p load exec}",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }
}

#[test]
fn jit_page_content_restores_fonts_for_show() {
    let source = "{7 setfontid 10 setfontsize 2 setcharspacing 3 setwordspacing 80 sethorizontalscale 1 0 0 1 5 6 settextmatrix gsave 7 setfontsize 2 0 0 2 1 2 concat (A B) show grestore (AB) show}";
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let mut widths = vec![0.0f32; 256];
    widths[b'A' as usize] = 0.5;
    widths[b'B' as usize] = 1.0;
    widths[b' ' as usize] = 0.25;
    let fonts = vec![(7, FontMetrics::new(widths, 0.0))];
    assert_page_state_matches_with_fonts(source, VmMode::PostScript, &fonts);

    let content = compile_page_content_with_mode_and_fonts(
        Arc::clone(&program),
        1,
        1,
        MemoryMode::Owned,
        ContextRegisters::default(),
        VmMode::PostScript,
        &fonts,
    )
    .expect("compile JIT page content with fonts");
    assert_eq!(content.fonts(), fonts.as_slice());
    let decoded = PageContent::decode(&content.encode().expect("encode")).expect("decode");
    assert_eq!(decoded.fonts(), fonts.as_slice());
    let restored = restore_page_content(&decoded).expect("restore content");
    let direct = compile_ir_for_mode_with_fonts(
        &program,
        1,
        1,
        MemoryMode::Owned,
        VmMode::PostScript,
        &fonts,
    )
    .expect("compile direct");
    assert_eq!(
        jit_page_state(&restored, 1, 1, &[0.0]),
        jit_page_state(&direct, 1, 1, &[0.0])
    );

    let lazy = PageContent::from_jit_with_mode(
        Arc::clone(&program),
        ContextRegisters::default(),
        JitPageState::new(1, 1, false, None).expect("lazy state"),
        VmMode::PostScript,
    )
    .with_fonts(fonts.clone());
    let lazy_decoded =
        PageContent::decode(&lazy.encode().expect("encode lazy")).expect("decode lazy");
    let lazy_restored = restore_page_content(&lazy_decoded).expect("restore lazy content");
    assert_eq!(
        jit_page_state(&lazy_restored, 1, 1, &[0.0]),
        jit_page_state(&direct, 1, 1, &[0.0])
    );

    let page_type4 = compile_page_content_with_fonts(
        Arc::clone(&program),
        1,
        1,
        MemoryMode::Owned,
        ContextRegisters::default(),
        &fonts,
    )
    .expect("compile Type4 page content with fonts");
    assert_eq!(page_type4.mode(), VmMode::Type4);
    let restored_type4 = restore_page_content(&page_type4).expect("restore Type4 content");
    assert_eq!(restored_type4.memory, MemoryMode::Owned);
}

#[test]
fn show_rejects_unbakeable_font_tables() {
    let source = "{1 setfontid 10 setfontsize (A) show}";
    let mut bad_shape = FontMetrics::new(vec![0.0; 256], 0.0);
    bad_shape.code_bytes = 5;
    assert!(matches!(
        compile_with_mode_and_fonts(
            source,
            1,
            1,
            MemoryMode::Owned,
            VmMode::PostScript,
            &[(1, bad_shape)],
        ),
        Err(Error::Unsupported(_))
    ));

    let mut dense = vec![0.0f32; 65_536];
    for (index, width) in dense.iter_mut().enumerate() {
        *width = if index % 2 == 0 { 1.0 } else { 2.0 };
    }
    let huge = FontMetrics::new_with_code_bytes(dense, 0.0, 2);
    let huge_fonts = vec![(1, huge)];
    let dense_source =
        "1 setfontid 10 setfontsize 1 0 0 1 5 6 settextmatrix <00410042fffeffff> show";
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches_with_fonts(dense_source, mode, &huge_fonts);
    }

    let mut huge_overrides = Vec::new();
    for index in 0..12_000u32 {
        let code = 0x0100 + index * 3;
        let width = (index % 9) as f32 * 0.25;
        huge_overrides.push((code, width));
    }
    let sparse = FontMetrics::new_with_code_bytes(vec![0.0; 256], 0.25, 2)
        .with_width_overrides(huge_overrides);
    let sparse_fonts = vec![(1, sparse)];
    let sparse_source =
        "1 setfontid 10 setfontsize 1 0 0 1 5 6 settextmatrix <010001030100022c0100b808> show";
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches_with_fonts(sparse_source, mode, &sparse_fonts);
    }

    let over_budget_widths: Vec<f32> = (0..200_000)
        .map(|index| if index % 2 == 0 { 1.0 } else { 2.0 })
        .collect();
    let over_budget = FontMetrics::new_with_code_bytes(over_budget_widths, 0.0, 2);
    assert!(matches!(
        compile_with_mode_and_fonts(
            source,
            1,
            1,
            MemoryMode::Owned,
            VmMode::PostScript,
            &[(1, over_budget)],
        ),
        Err(Error::Unsupported(_))
    ));

    assert!(
        compile_with_mode("{1 2 setfont}", 1, 1, MemoryMode::Owned, VmMode::PostScript).is_ok()
    );
    assert!(compile_with_mode_and_fonts(
        "{1 2 /setfont exec}",
        1,
        1,
        MemoryMode::Owned,
        VmMode::PostScript,
        &[],
    )
    .is_ok());
}

#[test]
fn show_and_setfont_match_vm_for_unknown_fonts_without_baked_metrics() {
    let sources = [
        "10 setfontsize (AB) show",
        "1 setfontid 12 setfontsize (A B) show",
        "2 setfont 10 setfontsize (AB) show",
        "<< /FontId 2 /CodeBytes 2 >> setfont 10 setfontsize (\\001\\002) show",
        "1 setfontid 10 setfontsize 2 setcharspacing 3 setwordspacing 80 sethorizontalscale (A B) show",
        "gsave 1 setfontid 10 setfontsize (A) show grestore (B) show",
        "1 setfontid 10 setfontsize 1 2 3 4 5 6 settextmatrix (AB) show",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &[]);
        }
    }
}

#[test]
fn runtime_procedure_values_and_dynamic_exec() {
    assert_eq!(
        eval("{/p {dup mul} def /p load exec}", 1, 1, &[9.0]),
        vec![81.0]
    );
    assert_eq!(eval("{[{2 mul}] 0 get exec}", 1, 1, &[9.0]), vec![18.0]);
    assert_eq!(
        eval(
            "{/d 1 dict def /d load /fn {1 2 add} put /d load /fn get exec}",
            1,
            1,
            &[0.0]
        ),
        vec![3.0]
    );
    assert_eq!(eval("{{2 mul} dup pop exec}", 1, 1, &[9.0]), vec![18.0]);
    assert_eq!(
        eval("{/p {10 add} def dup 0 gt /p load if}", 1, 1, &[5.0, -1.0]),
        vec![15.0, -1.0]
    );
    assert_eq!(
        eval(
            "{/p {10 add} def /q {20 add} def dup 0 gt /p load /q load ifelse}",
            1,
            1,
            &[5.0, -1.0]
        ),
        vec![15.0, 19.0]
    );
    assert_eq!(
        eval(
            "{/fact { dup 1 le { pop 1 } { dup 1 sub /fact load exec mul } ifelse } def 5 /fact load exec}",
            1,
            1,
            &[0.0]
        ),
        vec![120.0]
    );
}

fn eval_for_mode(
    source: &str,
    inputs: usize,
    outputs: usize,
    data: &[f32],
    mode: VmMode,
) -> Vec<f32> {
    assert_eq!(data.len() % inputs, 0);
    let compiled =
        compile_with_mode(source, inputs, outputs, MemoryMode::Owned, mode).expect("compile mode");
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
        .unwrap();
    let count = (data.len() / inputs) as i32;
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    assert_eq!(
        eval.call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, count)
        )
        .unwrap(),
        0
    );
    let mut output_bytes = vec![0u8; count as usize * outputs * 4];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut output_bytes)
        .unwrap();
    output_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect()
}

fn vm_outputs_for_mode(
    source: &str,
    inputs: usize,
    outputs: usize,
    data: &[f32],
    mode: VmMode,
) -> Vec<f32> {
    assert_eq!(data.len() % inputs, 0);
    let tokens = parse_ps_program(source).expect("parse VM source");
    let program = compile_program(&tokens);
    let mut out = Vec::new();
    for row in data.chunks_exact(inputs) {
        let mut vm = match mode {
            VmMode::PostScript => Vm::<()>::default(),
            VmMode::Type4 => Vm::new_type4(),
        };
        for value in row {
            vm.push(Value::Number(*value));
        }
        vm.push_compiled(program.clone());
        let outcome = vm.run().expect("run VM source");
        assert!(matches!(
            outcome,
            RunOutcome::Completed | RunOutcome::PageBoundary
        ));
        let numbers: Vec<f32> = vm.operands().iter().filter_map(Value::as_number).collect();
        let skip = numbers.len().saturating_sub(outputs);
        let mut row_out = numbers[skip..].to_vec();
        row_out.resize(outputs, 0.0);
        out.extend(row_out);
    }
    out
}

#[test]
fn runtime_procedure_values_match_vm_in_both_modes() {
    let output_cases: &[(&str, usize, usize, &[f32])] = &[
        ("{/p {dup mul} def /p load exec}", 1, 1, &[9.0, -4.0]),
        ("{[{2 mul}] 0 get exec}", 1, 1, &[9.0, -4.0]),
        (
            "{/d 1 dict def /d load /fn {1 2 add} put /d load /fn get exec}",
            1,
            1,
            &[0.0, 5.0],
        ),
        ("{{2 mul} dup pop exec}", 1, 1, &[9.0, -2.0]),
        (
            "{/p {3 add} def /p load bind exec}",
            1,
            1,
            &[4.0, -2.0],
        ),
        (
            "{/p {10 add} def dup 0 gt /p load if}",
            1,
            1,
            &[5.0, -1.0],
        ),
        (
            "{/p {10 add} def /q {20 add} def dup 0 gt /p load /q load ifelse}",
            1,
            1,
            &[5.0, -1.0],
        ),
        (
            "{/a 1 array def /a load 0 {3 mul} put save /a load 0 5 put restore /a load 0 get exec}",
            1,
            1,
            &[7.0, -2.0],
        ),
        (
            "{/a 2 array def /a load 0 /a load put /a load 1 {4 mul} put /a load 1 get exec}",
            1,
            1,
            &[6.0, 3.0],
        ),
        (
            "{/p {3 {2 mul} repeat} def /p load exec}",
            1,
            1,
            &[2.0, -1.0],
        ),
        (
            "{/p { dup 0 gt { 1 sub } { exit } ifelse } def /p load loop}",
            1,
            1,
            &[5.0, 0.0, -1.0],
        ),
        (
            "{/p {2 mul} def 1 1 3 /p load for}",
            1,
            3,
            &[0.0],
        ),
        ("{/p {1 2 add} def /p load stopped}", 1, 2, &[0.0]),
        (
            "{/p {2 mul} def [1 2 3] /p load forall}",
            1,
            3,
            &[0.0],
        ),
        ("{/p {1 add} def (AB) /p load forall}", 1, 2, &[0.0]),
        (
            "{/p { exch pop } def << /b 2 /a 1 /c 3 >> /p load forall}",
            1,
            3,
            &[0.0],
        ),
        (
            "{/a [1 2 3] def /p { dup 1 eq { /a load 2 99 put } if 10 mul } def /a load /p load forall}",
            1,
            3,
            &[0.0],
        ),
        (
            "{/s (abc) def /p { dup 65 eq { /s load 2 90 put } if } def /s load /p load forall}",
            1,
            3,
            &[0.0],
        ),
        (
            "{/d << /a 1 /b 2 /c 3 >> def /p { dup 1 eq { /d load /c 99 put } if exch pop } def /d load /p load forall}",
            1,
            3,
            &[0.0],
        ),
        (
            "{/inner [1 2] def /outer [/inner load] def /p { 0 99 put } def /outer load /p load forall /inner load 0 get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/inner [1 2] def /outer [/inner load /inner load] def /p { 0 99 put } def /outer load /p load forall /inner load 0 get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/inner << /x 1 >> def /outer [/inner load] def /p { /x 5 put } def /outer load /p load forall /inner load /x get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/inner << /x 1 >> def /outer << /k /inner load >> def /p { /x 5 put pop } def /outer load /p load forall /inner load /x get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/inner (ab) def /outer [/inner load] def /p { 0 90 put } def /outer load /p load forall /inner load 0 get}",
            1,
            1,
            &[0.0],
        ),
        (
            "{/p {1 add} def /q {2 mul} def /p load /q load exch pop exec}",
            1,
            1,
            &[5.0, 3.0],
        ),
        ("{[{7 add}] 0 get}", 1, 1, &[3.0, 4.0]),
        (
            "{/fact { dup 1 le { pop 1 } { dup 1 sub /fact load exec mul } ifelse } def /fact load exec}",
            1,
            1,
            &[5.0, 1.0, 0.0, 3.0],
        ),
    ];
    for &(source, inputs, outputs, data) in output_cases {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let expected = vm_outputs_for_mode(source, inputs, outputs, data, mode);
            let actual = eval_for_mode(source, inputs, outputs, data, mode);
            assert_eq!(
                actual.len(),
                expected.len(),
                "source {source} mode {mode:?}"
            );
            for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
                let same = if left.is_nan() && right.is_nan() {
                    true
                } else {
                    left == right
                };
                assert!(
                    same,
                    "source {source} mode {mode:?} output {index}: vm={left:?} jit={right:?}"
                );
            }
        }
    }
}

#[test]
fn runtime_procedure_support_and_precise_rejections() {
    // Runtime procedure helpers can carry host state commands in page mode.
    assert!(compile_with_mode(
        "{/p {1 setlinewidth} def /p load exec}",
        1,
        1,
        MemoryMode::Owned,
        VmMode::PostScript,
    )
    .is_ok());
    assert!(compile_with_mode(
        "{/p {1 setlinewidth} def /p load exec}",
        1,
        1,
        MemoryMode::Owned,
        VmMode::Type4,
    )
    .is_ok());
    // Runtime repeat is supported in dynamically dispatched helpers.
    assert!(compile_with_mode(
        "{/p {3 {2 mul} repeat} def /p load exec}",
        1,
        1,
        MemoryMode::Owned,
        VmMode::Type4,
    )
    .is_ok());
    // Operators that cannot be baked remain precise compile-time rejections
    // when reachable from runtime dispatch.
    assert!(compile_with_mode(
        "{/p { (abc) show } def /p load exec}",
        1,
        1,
        MemoryMode::Owned,
        VmMode::Type4,
    )
    .is_ok());
    for source in ["{/p { << >> image } def /p load exec}"] {
        assert!(
            matches!(
                compile_with_mode(source, 1, 1, MemoryMode::Owned, VmMode::Type4),
                Err(Error::Unsupported(_))
            ),
            "expected rejection for {source}"
        );
    }
    // Dynamic setfont in a runtime procedure now compiles.
    assert!(compile_with_mode(
        "{/p { 1 2 setfont } def /p load exec}",
        1,
        1,
        MemoryMode::Owned,
        VmMode::Type4
    )
    .is_ok());
    // Executable dynamic names now compile and resolve at runtime.
    assert!(compile_with_mode("{ xyz }", 1, 1, MemoryMode::Owned, VmMode::PostScript).is_ok());
}

fn eval_status_for_mode(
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
        .unwrap();
    let count = (data.len() / inputs) as i32;
    let eval = instance
        .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
        .expect("eval export");
    let status = eval
        .call(
            &mut store,
            (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, count),
        )
        .unwrap();
    let mut output_bytes = vec![0u8; count as usize * outputs * 4];
    memory
        .read(&store, OUTPUT_OFFSET as usize, &mut output_bytes)
        .unwrap();
    let values = output_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    (status, values)
}

#[test]
fn runtime_procedure_commands_match_vm_in_both_modes() {
    let sources = [
        "{/p {3 setlinewidth 1 0 0 setrgbcolor 10 20 moveto 30 40 lineto stroke newpath 0 0 10 10 rect fill} def /p load exec 7 setlinecap}",
        "{/p {gsave 2 setlinewidth 0.25 setgray 0.1 0.2 0.3 0.4 setfillcmykcolor 1 0 0 setstrokergbcolor [1 2 3] 0.5 setdash grestore} def /p load exec}",
        "{/p {0.5 setfillgray 0.25 setstrokegray 0.1 0.2 0.3 setfillrgbcolor 0.4 0.5 0.6 setstrokergbcolor 0.1 0.2 0.3 0.4 setfillcmykcolor 0.4 0.3 0.2 0.1 setstrokecmykcolor 1 setlinejoin 2 setmiterlimit 3 setflat true setstrokeadjust false setoverprint} def /p load exec}",
        "{/p {newpath 1 2 moveto 3 4 lineto 5 6 7 8 9 10 curveto closepath 0 0 4 5 rect fill eofill stroke clip eoclip} def /p load exec}",
        "{/p {2 0 0 2 1 2 concat} def /p load exec}",
        "{/p {newpath 1 2 moveto 3 4 lineto stroke showpage} def /p load exec}",
        "{/a {2 setlinewidth} def /b {3 setlinecap} def true /a load /b load ifelse}",
        "{/p {3 {1 setlinewidth} repeat} def /p load exec}",
        "{/p {true {2 setlinewidth} {3 setlinecap} ifelse} def /p load exec}",
        "{/p {dup 0 gt {1 sub 2 setlinewidth} {exit} ifelse} def 4 /p load loop}",
        "{/p {2 setlinewidth} def 1 1 3 /p load for}",
        "{/p {2 setlinewidth pop} def [1 2 3] /p load forall}",
        "{/p {2 setlinewidth} def /p load stopped}",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches(source, mode);
        }
    }
}

#[test]
fn exit_in_for_and_forall_matches_vm_in_both_modes() {
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_eq!(
            eval_for_mode(
                "{0 1 1 5 {dup 3 eq {pop exit} if add} for}",
                1,
                1,
                &[0.0],
                mode,
            ),
            vec![3.0]
        );
        assert_eq!(
            eval_for_mode(
                "{0 [1 2 3] {dup 2 eq {pop exit} if add} forall}",
                1,
                1,
                &[0.0],
                mode,
            ),
            vec![1.0]
        );
    }
}

#[test]
fn runtime_procedure_failures_return_error_codes() {
    for mode in [VmMode::Type4, VmMode::PostScript] {
        let (status, _) =
            eval_status_for_mode("{/p { /p load exec } def /p load exec}", 1, 1, &[0.0], mode);
        assert_eq!(status, EVAL_ERROR_RECURSION_DEPTH, "mode {mode:?}");
    }
    let (status, _) = eval_status_for_mode(
        "{/p {100 {1 setlinewidth} repeat} def /p load exec}",
        1,
        1,
        &[0.0],
        VmMode::PostScript,
    );
    assert_eq!(status, EVAL_ERROR_COMMAND_QUEUE);

    let (status, _) =
        eval_status_for_mode("{/x 5 def /x load exec}", 1, 1, &[0.0], VmMode::PostScript);
    assert_eq!(status, EVAL_ERROR_TYPE);
    let (status, _) = eval_status_for_mode("{/x 5 def /x load exec}", 1, 1, &[0.0], VmMode::Type4);
    assert_eq!(status, 0);
    let (status, _) = eval_status_for_mode(
        "{/p {exit} def /p load exec}",
        1,
        1,
        &[0.0],
        VmMode::PostScript,
    );
    assert_eq!(status, EVAL_ERROR_TYPE);
    let (status, _) =
        eval_status_for_mode("{/p {exit} def /p load exec}", 1, 1, &[0.0], VmMode::Type4);
    assert_eq!(status, 0);

    let (status, _) = eval_status_for_mode("{ xyz }", 1, 1, &[0.0], VmMode::PostScript);
    assert_eq!(status, EVAL_ERROR_UNDEFINED);
    let (status, _) = eval_status_for_mode("{ xyz }", 1, 1, &[0.0], VmMode::Type4);
    assert_eq!(status, 0);
    let (status, _) = eval_status_for_mode(
        "{/n /xyz def /n load exec}",
        1,
        1,
        &[0.0],
        VmMode::PostScript,
    );
    assert_eq!(status, EVAL_ERROR_UNDEFINED);
    let (status, _) = eval_status_for_mode("{ /xyz load }", 1, 1, &[0.0], VmMode::PostScript);
    assert_eq!(status, EVAL_ERROR_UNDEFINED);

    // Cyclic container snapshots exceed the depth bound deterministically.
    let (status, _) = eval_status_for_mode(
        "{/a 1 array def /a load 0 /a load put /p {pop} def /a load /p load forall}",
        1,
        1,
        &[0.0],
        VmMode::Type4,
    );
    assert_eq!(status, EVAL_ERROR_RECURSION_DEPTH);
}

#[test]
fn dynamic_names_and_operator_aliases_match_vm_in_both_modes() {
    let cases: &[(&str, usize, usize, &[f32])] = &[
        ("{/foo {1 2 add} def foo}", 1, 1, &[0.0]),
        ("{/foo 5 def foo}", 1, 1, &[0.0]),
        ("{/n /foo def /foo 7 def /n load exec}", 1, 1, &[0.0]),
        (
            "{/n /bar def /bar {3 mul} def /n load exec}",
            1,
            1,
            &[4.0, -2.0],
        ),
        ("{/n /foo def /foo 6 def /n load load}", 1, 1, &[0.0]),
        ("{/p {foo} def /foo 4 def /p load exec}", 1, 1, &[0.0]),
        ("{/foo /bar def /bar 9 def foo exec}", 1, 1, &[0.0]),
        ("{2 3 /add exec}", 1, 1, &[0.0]),
        ("{/n /add def 2 3 /n load exec}", 1, 1, &[0.0]),
        ("{5 /dup exec}", 1, 2, &[0.0]),
    ];
    for &(source, inputs, outputs, data) in cases {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let expected = vm_outputs_for_mode(source, inputs, outputs, data, mode);
            let actual = eval_for_mode(source, inputs, outputs, data, mode);
            assert_eq!(
                actual.len(),
                expected.len(),
                "source {source} mode {mode:?}"
            );
            for (index, (left, right)) in expected.iter().zip(actual.iter()).enumerate() {
                assert_eq!(
                    left.to_bits(),
                    right.to_bits(),
                    "source {source} mode {mode:?} output {index}: vm={left:?} jit={right:?}"
                );
            }
        }
    }
}

#[test]
fn showimageid_matches_vm_with_context_and_commands() {
    let mut context = ContextRegisters::default();
    context.write(ContextRegister::MatrixA, 2.5);
    context.write(ContextRegister::MatrixB, 0.25);
    context.write(ContextRegister::MatrixC, -0.5);
    context.write(ContextRegister::MatrixD, 3.0);
    context.write(ContextRegister::MatrixE, 12.0);
    context.write(ContextRegister::MatrixF, -4.0);
    let sources = [
        "7 showimageid",
        "1 2 3 4 5 6 concat 9 showimageid",
        "0.5 2 1.5 3 10 20 concat 9.9 showimageid",
        "/p { 7 showimageid } def /p load exec",
        "/p { 2 0 0 2 5 6 concat 7 showimageid } def /p load exec",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts_and_context(source, mode, &[], Some(&context));
        }
    }

    let source = "7 showimageid";
    let tokens = parse_ps_program(source).expect("parse showimageid");
    let program = compile_program(&tokens);
    let compiled = compile_ir_for_mode(&program, 1, 1, MemoryMode::Owned, VmMode::PostScript)
        .expect("compile showimageid");
    let (commands, _, _) = jit_page_state_with_context(&compiled, 1, 1, &[0.0], Some(&context));
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].0, HostCommandOpcode::ShowImage as u16);
    assert_eq!(commands[0].1, 8);
    assert_eq!(
        commands[0].2.map(f32::to_bits),
        [7.0f32, 2.5, 0.25, -0.5, 3.0, 12.0, -4.0, 0.0,].map(f32::to_bits)
    );

    for mode in [VmMode::Type4, VmMode::PostScript] {
        let (status, _) = eval_status_for_mode("{7 /showimageid exec}", 1, 1, &[0.0], mode);
        let expected = match mode {
            VmMode::Type4 => 0,
            VmMode::PostScript => EVAL_ERROR_UNDEFINED,
        };
        assert_eq!(status, expected, "literal exec in {mode:?}");
    }
}

fn vm_image_specs(
    source: &str,
    mode: VmMode,
    context: Option<&ContextRegisters>,
) -> (Vm<()>, Vec<u32>) {
    let tokens = parse_ps_program(source).expect("parse image VM source");
    let program = compile_program(&tokens);
    let mut vm = match mode {
        VmMode::PostScript => Vm::<()>::default(),
        VmMode::Type4 => Vm::new_type4(),
    };
    if let Some(context) = context {
        for register in ContextRegister::ALL {
            vm.write_context(register, context.read(register));
        }
    }
    vm.push(Value::Number(0.0));
    vm.push_compiled(program);
    let outcome = vm.run().expect("run VM image source");
    assert!(matches!(
        outcome,
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    let ids = vm
        .host_commands()
        .iter()
        .filter(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
        .map(|command| command.args[0] as u32)
        .collect();
    (vm, ids)
}

#[test]
fn image_dictionary_matches_vm_in_both_modes() {
    let mut context = ContextRegisters::default();
    context.write(ContextRegister::MatrixA, 2.0);
    context.write(ContextRegister::MatrixB, 0.5);
    context.write(ContextRegister::MatrixC, -0.25);
    context.write(ContextRegister::MatrixD, 3.0);
    context.write(ContextRegister::MatrixE, 14.0);
    context.write(ContextRegister::MatrixF, -6.0);
    let sources = [
        "<< /Width 2 /Height 2 /BitsPerComponent 8 /DataSource (abcd) /ImageMatrix [1 2 3 4 5 6] >> image",
        "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (\\000\\100\\200\\377) /ColorSpace /DeviceGray >> image",
        "<< /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /DataSource (\\377\\000\\000) /ImageMatrix [1 0 0 1 10 20] >> image",
        "<< /Width 8 /Height 1 /ImageMask true /DataSource <80> /ImageMatrix [2 0 0 2 10 20] >> image",
        "/im << /Width 2 /Height 2 /BitsPerComponent 8 /DataSource (abcd) /ImageMatrix [1 0 0 1 3 4] >> def im image",
        "/im << /Width 2 /Height 2 /BitsPerComponent 8 /DataSource (abcd) /ImageMatrix [1 0 0 1 3 4] >> def /im load image",
        "/p { << /Width 2 /Height 2 /BitsPerComponent 8 /DataSource (abcd) /ImageMatrix [1 0 0 1 3 4] >> image } def /p load exec",
        "/p { << /Width 2 /Height 2 /BitsPerComponent 8 /DataSource (abcd) /ImageMatrix [1 0 0 1 3 4] >> image } def p",
        "/im << /Width 2 /Height 2 /BitsPerComponent 8 /DataSource (abcd) /ImageMatrix [1 0 0 1 3 4] >> def /p { im image } def /p load exec",
        "<< /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (a) /ImageMatrix [1 0 0 1 0 0] /Filter /DCTDecode >> image << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (b) /ImageMatrix [1 0 0 1 1 1] >> image",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts_and_context(source, mode, &[], Some(&context));
            let tokens = parse_ps_program(source).expect("parse image source");
            let program = compile_program(&tokens);
            let compiled =
                compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
                    .expect("compile image dictionary");
            let (vm, show_ids) = vm_image_specs(source, mode, Some(&context));
            assert_eq!(
                compiled
                    .images
                    .iter()
                    .map(|(id, _)| *id)
                    .collect::<Vec<_>>(),
                show_ids,
                "baked image ids mismatch for {mode:?}\nsource: {source}"
            );
            assert_eq!(compiled.images.len(), show_ids.len());
            for (image_id, spec) in &compiled.images {
                assert_eq!(
                    vm.image_spec(*image_id),
                    Some(spec),
                    "image spec mismatch for id {image_id} in {mode:?}\nsource: {source}"
                );
            }
        }
    }

    let source = "<< /Width 2 /Height 2 /BitsPerComponent 8 /DataSource (abcd) /ImageMatrix [1 2 3 4 5 6] >> image";
    let tokens = parse_ps_program(source).expect("parse image page source");
    let program = Arc::new(torcular_content::ps_ir::compile_tokens(&tokens));
    let content = compile_page_content_with_mode_and_fonts(
        Arc::clone(&program),
        1,
        1,
        MemoryMode::Owned,
        context,
        VmMode::PostScript,
        &[],
    )
    .expect("compile image page content");
    assert_eq!(content.images().len(), 1);
    let bytes = content.encode().expect("encode image page content");
    let decoded = PageContent::decode(&bytes).expect("decode image page content");
    assert_eq!(decoded.images(), content.images());
    let restored = restore_page_content(&decoded).expect("restore image page content");
    assert_eq!(restored.images, content.images());
}

#[test]
fn runtime_image_dictionaries_and_control_flow_match_vm() {
    let sources = [
        "/d 1 dict def d /Width 2 put d /Height 1 put d /BitsPerComponent 8 put d /DataSource (ab) put /d load image",
        "/d 1 dict def /d load /Width 2 put /d load /Height 1 put /d load /BitsPerComponent 8 put /d load /DataSource (ab) put /d load image",
        "1 dict dup /Width 2 put dup /Height 1 put dup /BitsPerComponent 8 put dup /DataSource (ab) put image",
        "1 dict dup 2 /Width exch put dup /Height 1 put dup /BitsPerComponent 8 put dup /DataSource (ab) put image",
        "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> dup /Width 1 put image",
        "1 dict begin /Width 2 def /Height 1 def /BitsPerComponent 8 def /DataSource (ab) def currentdict end image",
        "<< /Width 1 1 add /Height 2 1 sub /BitsPerComponent 4 4 add /DataSource (ab) >> image",
        "<< /Width [2 1] 0 get /Height [1] 0 get /BitsPerComponent 8 /DataSource (ab) >> image",
        "true { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } if",
        "false { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } if 1 1 add",
        "1 1 eq { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } if",
        "1 2 lt { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } { (skip) pop } ifelse",
        "3 { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } repeat",
        "/p { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } def /p load exec /p load exec",
        "1 1 2 { pop << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } for",
        "[1 2] { pop << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } forall",
        "1 << /Width exch /Height 1 /BitsPerComponent 8 /DataSource (x) >> image",
        "/dec 2 array def dec 0 0 put dec 1 1 put << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (\\000\\377) /Decode dec >> image",
        "/sm << /Width 1 /Height 1 /DataSource <80> >> def /im << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource <0102> /SMask sm >> def /im load image",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &[]);
            let tokens = parse_ps_program(source).expect("parse dynamic image source");
            let program = compile_program(&tokens);
            let compiled =
                compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
                    .expect("compile dynamic image source");
            let (vm, show_ids) = vm_image_specs(source, mode, None);
            assert_eq!(
                compiled
                    .images
                    .iter()
                    .map(|(id, _)| *id)
                    .collect::<Vec<_>>(),
                show_ids,
                "baked image ids mismatch for {mode:?}\nsource: {source}"
            );
            for (image_id, spec) in &compiled.images {
                assert_eq!(
                    vm.image_spec(*image_id),
                    Some(spec),
                    "image spec mismatch for id {image_id} in {mode:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn dynamic_conditional_images_match_vm_for_both_paths() {
    let sources = [
        "dup 0 gt { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } if",
        "dup 0 gt { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } { } ifelse",
        "dup 0 gt { } { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } ifelse",
    ];
    for source in sources {
        let tokens = parse_ps_program(source).expect("parse dynamic conditional source");
        let program = compile_program(&tokens);
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let compiled =
                compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
                    .expect("compile dynamic conditional source");
            assert_eq!(compiled.images.len(), 1);
            for input in [0.0f32, 5.0] {
                let (jit_commands, _, _) =
                    jit_page_state_with_context(&compiled, 1, 1, &[input], None);
                let mut vm = match mode {
                    VmMode::PostScript => Vm::<()>::default(),
                    VmMode::Type4 => Vm::new_type4(),
                };
                vm.push(Value::Number(input));
                vm.push_compiled(program.clone());
                let outcome = vm.run().expect("run VM dynamic conditional");
                assert!(matches!(
                    outcome,
                    RunOutcome::Completed | RunOutcome::PageBoundary
                ));
                let vm_commands = vm.host_commands().to_vec();
                assert_eq!(
                    jit_commands.len(),
                    vm_commands.len(),
                    "source {source} mode {mode:?} input {input} command count"
                );
                for (index, (jit_command, vm_command)) in
                    jit_commands.iter().zip(vm_commands.iter()).enumerate()
                {
                    assert_eq!(jit_command.0, vm_command.opcode);
                    assert_eq!(
                        jit_command.2.map(f32::to_bits),
                        vm_command.args.map(f32::to_bits),
                        "source {source} mode {mode:?} input {input} command {index}"
                    );
                }
            }
        }
    }
}

#[test]
fn static_nondictionary_image_operands_match_vm() {
    let sources = [
        "5 image",
        "false image",
        "(abc) image",
        "/x image",
        "[1] image",
        "pop image",
        "1 2 3 image",
    ];
    for source in sources {
        assert_page_state_matches(source, VmMode::Type4);
        let tokens = parse_ps_program(source).expect("parse non-dict image");
        let program = compile_program(&tokens);
        let mut vm = Vm::<()>::default();
        vm.push(Value::Number(0.0));
        vm.push_compiled(program);
        assert!(
            vm.run().is_err(),
            "expected VM image type error for {source}"
        );
        let (status, _) = eval_status_for_mode(source, 1, 1, &[0.0], VmMode::PostScript);
        assert_eq!(status, EVAL_ERROR_TYPE, "status for {source}");
    }
}

#[test]
fn postscript_file_operators_reject_without_host_file_table() {
    for source in [
        "(%stdout) (w) file",
        "(%missing) (r) file closefile",
        "(%stdout) (w) file (x) writestring",
        "currentfile",
    ] {
        assert!(
            matches!(
                compile_with_mode(source, 1, 1, MemoryMode::Owned, VmMode::PostScript),
                Err(Error::Unsupported(_))
            ),
            "expected PostScript file rejection for {source}"
        );
        assert!(compile_with_mode(source, 1, 1, MemoryMode::Owned, VmMode::Type4).is_ok());
    }
    // Every VM file operator is rejected in PostScript mode with the precise
    // host-interface reason; Type 4 keeps the VM's safe no-op shape.
    for operator in [
        "file",
        "closefile",
        "read",
        "readline",
        "readstring",
        "readhexstring",
        "write",
        "writestring",
        "writehexstring",
        "flushfile",
        "fileposition",
        "setfileposition",
        "status",
        "currentfile",
        "deletefile",
        "renamefile",
    ] {
        match compile_with_mode(operator, 1, 1, MemoryMode::Owned, VmMode::PostScript) {
            Err(Error::Unsupported(message)) => {
                assert!(
                    message.contains(operator) && message.contains("file-table host interface"),
                    "unexpected rejection message for {operator}: {message}"
                );
            }
            other => panic!("expected PostScript file rejection for {operator}: {other:?}"),
        }
        assert!(
            compile_with_mode(operator, 1, 1, MemoryMode::Owned, VmMode::Type4).is_ok(),
            "Type 4 file operator {operator} should compile"
        );
        assert_page_state_matches(operator, VmMode::Type4);
    }
    for source in ["(%stdout) (w) file", "currentfile"] {
        assert_page_state_matches(source, VmMode::Type4);
    }
    let program =
        compile_program(&parse_ps_program("(%missing) (r) file").expect("parse file page source"));
    assert!(matches!(
        compile_page_content_with_mode(
            program,
            1,
            1,
            MemoryMode::Owned,
            ContextRegisters::default(),
            VmMode::PostScript,
        ),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn unsupported_image_dictionaries_are_rejected_for_vm_fallback() {
    let sources = [
        "<< /Width 1 /Height 1 /BitsPerComponent 8 /DataSource 5 >> image",
        "<< /ImageMask true /Width 8 /Height 1 /DataSource (x) /SMask (y) >> image",
        "<< /Width 1 /Height 1 /BitsPerComponent 3 /DataSource (x) >> image",
        "/d 1 dict def /d /Width 1 put /d /Height 1 put /d /BitsPerComponent 8 put /d /DataSource (x) put /d load image",
        "1 dict dup /Width 3 index put dup /Height 1 put dup /BitsPerComponent 8 put dup /DataSource (x) put exch pop image",
        "<< /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace [/Indexed /DeviceRGB 1 <000000FFFFFF>] /Filter /DCTDecode /DataSource <FFD8FFD9> /SMask << /Width 1 /Height 1 /DataSource <80> >> >> image",
        "/p {/p load exec} def /p load exec << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert!(
                matches!(
                    compile_with_mode(source, 1, 1, MemoryMode::Owned, mode),
                    Err(Error::Unsupported(_))
                ),
                "expected image rejection for {source} in {mode:?}"
            );
        }
    }
}

#[test]
fn runtime_repeat_loop_and_dynamic_exec_images_match_vm() {
    let image_dict = "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >>";
    let repeat_source = format!("dup {{ {image_dict} image }} repeat");
    for mode in [VmMode::Type4, VmMode::PostScript] {
        for input in [0.0f32, 1.0, 3.0] {
            assert_page_state_matches_input(&repeat_source, mode, &[], None, input);
        }
        let tokens = parse_ps_program(&repeat_source).expect("parse repeat image source");
        let program = compile_program(&tokens);
        let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
            .expect("compile repeat image source");
        assert_eq!(
            compiled.images.len(),
            JIT_HOST_COMMAND_CAPACITY as usize,
            "runtime repeat pre-bakes the full queue pattern in {mode:?}"
        );
        assert_eq!(
            compiled
                .images
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>(),
            (1..=JIT_HOST_COMMAND_CAPACITY).collect::<Vec<_>>()
        );
        for input in [1.0f32, 3.0] {
            let mut vm = match mode {
                VmMode::PostScript => Vm::<()>::default(),
                VmMode::Type4 => Vm::new_type4(),
            };
            vm.push(Value::Number(input));
            vm.push_compiled(program.clone());
            let outcome = vm.run().expect("run VM repeat image source");
            assert!(matches!(
                outcome,
                RunOutcome::Completed | RunOutcome::PageBoundary
            ));
            let commands = vm.host_commands().to_vec();
            assert!(!commands.is_empty());
            for command in commands {
                if command.opcode != HostCommandOpcode::ShowImage as u16 {
                    continue;
                }
                let image_id = command.args[0] as u32;
                let baked = compiled
                    .images
                    .iter()
                    .find(|(candidate, _)| *candidate == image_id)
                    .map(|(_, spec)| spec);
                assert_eq!(
                    baked,
                    vm.image_spec(image_id),
                    "runtime repeat image table mismatch for id {image_id} in {mode:?}"
                );
            }
        }
    }

    let loop_source = format!("{{ {image_dict} image exit }} loop");
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches(&loop_source, mode);
        let tokens = parse_ps_program(&loop_source).expect("parse loop image source");
        let program = compile_program(&tokens);
        let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
            .expect("compile loop image source");
        let (vm, show_ids) = vm_image_specs(&loop_source, mode, None);
        assert_eq!(compiled.images.len(), 1);
        assert_eq!(
            compiled
                .images
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>(),
            show_ids
        );
        for (image_id, spec) in &compiled.images {
            assert_eq!(vm.image_spec(*image_id), Some(spec));
        }
    }

    let array_source = format!("[{{ {image_dict} image }} {{ {image_dict} image }}] exch get exec");
    for mode in [VmMode::Type4, VmMode::PostScript] {
        for input in [0.0f32, 1.0] {
            assert_page_state_matches_input(&array_source, mode, &[], None, input);
        }
        let known_index = format!("[{{ {image_dict} image }} {{ {image_dict} image }}] 0 get exec");
        assert_page_state_matches(&known_index, mode);
        let tokens = parse_ps_program(&array_source).expect("parse dynamic exec image source");
        let program = compile_program(&tokens);
        let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
            .expect("compile dynamic exec image source");
        assert_eq!(compiled.images.len(), 1);
        assert_eq!(compiled.images[0].0, 1);
    }

    let recursive_source =
        format!(
            "/p {{ dup 0 gt {{ 1 sub /p load exec }} {{ {image_dict} image }} ifelse }} def 1 /p load exec"
        );
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches(&recursive_source, mode);
        let tokens = parse_ps_program(&recursive_source).expect("parse recursive image source");
        let program = compile_program(&tokens);
        let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
            .expect("compile recursive image source");
        let (vm, show_ids) = vm_image_specs(&recursive_source, mode, None);
        assert_eq!(compiled.images.len(), 1);
        assert_eq!(
            compiled
                .images
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>(),
            show_ids
        );
        for (image_id, spec) in &compiled.images {
            assert_eq!(vm.image_spec(*image_id), Some(spec));
        }
    }
}

#[test]
fn ambiguous_runtime_images_still_reject_to_vm() {
    let rejected = [
        (
            "/w exch def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (xx) >> image",
            "image dictionary contains non-static values",
        ),
        (
            "/s exch def << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource s >> image",
            "image dictionary contains non-static values",
        ),
        (
            "/d 1 dict def /w exch def d /Width w put d /Height 1 put d /BitsPerComponent 8 put d /DataSource (x) put d image",
            "image dictionary contains non-static values",
        ),
        (
            "<< /OnlyHostDecoder 1 >> image",
            "host image decoder/rasterizer import",
        ),
    ];
    for (source, expected) in rejected {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            match compile_with_mode(source, 1, 1, MemoryMode::Owned, mode) {
                Err(Error::Unsupported(message)) => assert!(
                    message.contains(expected),
                    "unexpected rejection message for {source} in {mode:?}: {message}"
                ),
                other => {
                    panic!("expected rejection ({expected}) for {source} in {mode:?}: {other:?}")
                }
            }
        }
    }
}

#[test]
fn unbounded_image_fields_report_precise_diagnostics() {
    let rejected = [
        (
            "/w exch def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (x) >> image",
            "image dictionary contains non-static values",
        ),
        (
            "/h exch def << /Width 1 /Height h /BitsPerComponent 8 /DataSource (x) >> image",
            "unbounded runtime value",
        ),
        (
            "/b exch def << /Width 1 /Height 1 /BitsPerComponent b /DataSource (x) >> image",
            "image dictionary contains non-static values",
        ),
        (
            "/s exch def << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource s >> image",
            "unbounded runtime value",
        ),
        (
            "/m exch def << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) /ImageMatrix m >> image",
            "image dictionary contains non-static values",
        ),
    ];
    for (source, expected) in rejected {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            match compile_with_mode(source, 1, 1, MemoryMode::Owned, mode) {
                Err(Error::Unsupported(message)) => {
                    assert!(
                        message.contains(expected) && message.contains("host image decoder"),
                        "unexpected diagnostic for {source} in {mode:?}: {message}"
                    );
                }
                other => panic!("expected rejection for {source} in {mode:?}: {other:?}"),
            }
        }
    }

    let values: Vec<String> = (1..=300).map(|value| value.to_string()).collect();
    let oversized = format!(
        "/idx exch def << /Width [{}] idx get /Height 1 /BitsPerComponent 8 /DataSource (xx) >> image",
        values.join(" ")
    );
    for mode in [VmMode::Type4, VmMode::PostScript] {
        match compile_with_mode(&oversized, 1, 1, MemoryMode::Owned, mode) {
            Err(Error::Unsupported(message)) => assert!(
                message.contains("bounded choice expansion")
                    && message.contains("static limit of 256 variants"),
                "unexpected bounded-limit diagnostic in {mode:?}: {message}"
            ),
            other => panic!("expected bounded choice rejection in {mode:?}: {other:?}"),
        }
    }
}

#[test]
fn mixed_runtime_image_alternatives_match_vm() {
    let dict =
        "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) /ImageMatrix [1 0 0 1 3 4] >>";
    let cases: &[String] = &[
        format!("[ {dict} 5 ] exch get image"),
        format!("[ 5 {dict} ] exch get image"),
        format!("dup 0 gt {{ {dict} }} {{ 5 }} ifelse image"),
        format!("dup 0 gt {{ {dict} }} {{ (abc) }} ifelse image"),
        format!("dup 0 gt {{ {dict} }} {{ /name }} ifelse image"),
        format!("dup 0 gt {{ {dict} }} {{ [1 2] }} ifelse image"),
        format!("dup 0 gt {{ {dict} }} {{ false }} ifelse image"),
        format!("dup 0 gt {{ {dict} }} {{ 1 array 0 get }} ifelse image"),
        "dup image".to_string(),
        format!("dup 0 gt {{ {dict} }} if image"),
        format!("dup 0 gt {{ }} {{ {dict} }} ifelse image"),
    ];
    for source in cases {
        for input in [0.0f32, 1.0] {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                let tokens = parse_ps_program(source).expect("parse mixed image source");
                let program = compile_program(&tokens);
                let mut vm = match mode {
                    VmMode::PostScript => Vm::<()>::default(),
                    VmMode::Type4 => Vm::new_type4(),
                };
                vm.push(Value::Number(input));
                vm.push_compiled(program.clone());
                let outcome = vm.run();
                match outcome {
                    Ok(outcome) => {
                        assert!(matches!(
                            outcome,
                            RunOutcome::Completed | RunOutcome::PageBoundary
                        ));
                        assert_dynamic_image_stream_matches(source, mode, input, None);
                    }
                    Err(torcular_content::ps_vm::VmError::TypeMismatch(_)) => {
                        assert_eq!(mode, VmMode::PostScript);
                        let (status, _) = eval_status_for_mode(source, 1, 1, &[input], mode);
                        assert_eq!(status, EVAL_ERROR_TYPE, "source {source}");
                    }
                    Err(error) => panic!("unexpected VM error {error:?} for {source}"),
                }
            }
        }
    }
}

#[test]
fn bounded_runtime_image_fields_match_vm() {
    let sources = [
        "/idx exch def << /Width [1 2] idx get /Height 1 /BitsPerComponent 8 /DataSource (xx) >> image",
        "/idx exch def << /Width 2 /Height [1 2] idx get /BitsPerComponent 8 /DataSource (xxxx) >> image",
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent [4 8] idx get /DataSource (xx) >> image",
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource [(a) (bbb)] idx get >> image",
        "/idx exch def << /Width [1 2] idx get 1 add /Height 1 /BitsPerComponent 8 /DataSource (xxx) >> image",
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource [(ab) (cd)] idx get /ImageMatrix [[1 0 0 1 3 4] [1 0 0 1 5 6]] idx get >> image",
        "/idx exch def << /Width [1 2] idx get /Height [1 2] idx get /BitsPerComponent 8 /DataSource (xxxx) >> image",
        "/idx exch def /w idx 0 gt { 1 } { 2 } ifelse def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image",
        "/idx exch def /s idx 0 gt { (ab) } { (cd) } ifelse def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource s >> image",
    ];
    for source in sources {
        for input in [0.0f32, 1.0] {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(source, mode, input, None);
            }
        }
    }
}

#[test]
fn dynamic_for_and_post_loop_images_match_vm() {
    let dict_a = "<< /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >>";
    let dict_b = "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >>";
    let cases: &[(&str, &[f32])] = &[
        (
            "0 1 2 index { pop << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } for",
            &[0.0, 1.0, 3.0, 5.0],
        ),
        (
            "dup 1 2 { pop << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } for",
            &[0.0, 1.0, 2.0],
        ),
        (
            "0 1 2 index { /w exch def << /Width w 1 add /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } for",
            &[0.0, 1.0, 3.0],
        ),
        (
            "dup { << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } repeat << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image",
            &[0.0, 1.0, 3.0],
        ),
        (
            "0 1 2 index { pop << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } for << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image",
            &[-1.0, 0.0, 1.0, 2.0],
        ),
        (
            "0 -1 2 index { pop << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } for << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image",
            &[-1.0, 0.0, 1.0],
        ),
        (
            "/i 0 def dup { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } repeat << /Width 9 /Height 1 /BitsPerComponent 8 /DataSource (123456789) >> image",
            &[0.0, 1.0, 3.0],
        ),
        (
            "/i 0 def dup { /i i 1 add def i 2 ge { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image } if } repeat << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image",
            &[0.0, 1.0, 2.0, 3.0],
        ),
        (
            "0 { << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } repeat << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image",
            &[0.0],
        ),
        (
            "0 1 2 index { /w exch def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image } for << /Width 3 /Height 1 /BitsPerComponent 8 /DataSource (abc) >> image",
            &[0.0, 2.0],
        ),
        (
            "/i 0 def { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image i 3 ge { exit } if } loop << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image",
            &[0.0],
        ),
        (
            "/idx exch def [[ << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> ] [ << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> ]] idx get { image } forall",
            &[0.0, 1.0],
        ),
        (
            "/idx exch def [[ << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> ] [ << /Width 3 /Height 1 /BitsPerComponent 8 /DataSource (xyz) >> ]] idx get { image } forall",
            &[0.0, 1.0],
        ),
    ];
    for (source, inputs) in cases {
        for input in *inputs {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(source, mode, *input, None);
            }
        }
    }
    let (status, _) =
        eval_status_for_mode("{ {2 mul} repeat }", 2, 1, &[5.0, -2.0], VmMode::PostScript);
    assert_eq!(status, EVAL_ERROR_RANGE);
    for (source, inputs, data, expected) in [
        ("{div}", 2, vec![1.0f32, 0.0], EVAL_ERROR_RANGE),
        ("{idiv}", 2, vec![1.0, 0.0], EVAL_ERROR_RANGE),
        ("{mod}", 2, vec![1.0, 0.0], EVAL_ERROR_RANGE),
        ("{idiv}", 2, vec![1.5, 1.0], EVAL_ERROR_TYPE),
        ("{mod}", 2, vec![1.0, 1.5], EVAL_ERROR_TYPE),
        ("{sqrt}", 1, vec![-1.0], EVAL_ERROR_RANGE),
        ("{ln}", 1, vec![0.0], EVAL_ERROR_RANGE),
        ("{log}", 1, vec![-1.0], EVAL_ERROR_RANGE),
        ("{atan}", 2, vec![0.0, 0.0], EVAL_ERROR_RANGE),
        ("{exp}", 2, vec![2.0, 3000.0], EVAL_ERROR_RANGE),
    ] {
        let (status, _) = eval_status_for_mode(source, inputs, 1, &data, VmMode::PostScript);
        assert_eq!(status, expected, "PostScript {source} on {data:?}");
        let (status, _) = eval_status_for_mode(source, inputs, 1, &data, VmMode::Type4);
        assert_eq!(status, 0, "Type 4 {source} on {data:?}");
    }
    for (source, inputs, data) in [
        ("{copy}", 1, vec![-1.0f32]),
        ("{index}", 1, vec![-1.0]),
        ("{index}", 1, vec![0.0]),
        ("{roll}", 2, vec![-1.0, 1.0]),
        ("{roll}", 2, vec![2.0, 1.5]),
        ("{roll}", 2, vec![5.0, 1.0]),
    ] {
        let (status, _) = eval_status_for_mode(source, inputs, 1, &data, VmMode::PostScript);
        assert_eq!(status, EVAL_ERROR_RANGE, "PostScript {source} on {data:?}");
        let (status, _) = eval_status_for_mode(source, inputs, 1, &data, VmMode::Type4);
        assert_eq!(status, 0, "Type 4 {source} on {data:?}");
    }
    let capacity = JIT_HOST_COMMAND_CAPACITY as f32;
    for (source, exact_input, overflow_input) in [
        (
            format!("dup {{ {dict_a} image }} repeat {dict_b} image"),
            capacity - 1.0,
            capacity,
        ),
        (
            format!("0 1 2 index {{ pop {dict_a} image }} for {dict_b} image"),
            capacity - 2.0,
            capacity - 1.0,
        ),
    ] {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (full_status, _) = eval_status_for_mode(&source, 1, 1, &[exact_input], mode);
            assert_eq!(
                full_status, 0,
                "exact capacity success for {mode:?} input {exact_input}\n{source}"
            );
            let (status, _) = eval_status_for_mode(&source, 1, 1, &[overflow_input], mode);
            assert_eq!(
                status, EVAL_ERROR_COMMAND_QUEUE,
                "expected queue overflow for {mode:?} input {overflow_input}\n{source}"
            );
        }
    }
}

#[test]
fn dynamic_image_ids_match_vm_for_sequential_loops() {
    let cases: &[(&str, &[f32])] = &[
        (
            "dup { << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } repeat",
            &[0.0, 1.0, 3.0],
        ),
        (
            "0 1 2 index { pop << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } for",
            &[0.0, 1.0, 3.0],
        ),
        (
            "/i 0 def dup { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } repeat",
            &[0.0, 1.0, 3.0],
        ),
        (
            "0 1 2 index { /w exch def << /Width w 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } for",
            &[0.0, 1.0, 3.0],
        ),
    ];
    for (source, inputs) in cases {
        for input in *inputs {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                let tokens = parse_ps_program(source).expect("parse id image source");
                let program = compile_program(&tokens);
                let compiled =
                    compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
                        .expect("compile id image source");
                let ids: Vec<u32> = compiled.images.iter().map(|(id, _)| *id).collect();
                assert!(
                    ids.windows(2).all(|pair| pair[0] < pair[1]),
                    "baked ids not increasing for {source}: {ids:?}"
                );
                let mut vm = match mode {
                    VmMode::PostScript => Vm::<()>::default(),
                    VmMode::Type4 => Vm::new_type4(),
                };
                vm.push(Value::Number(*input));
                vm.push_compiled(program);
                assert!(matches!(
                    vm.run().expect("run VM id image source"),
                    RunOutcome::Completed | RunOutcome::PageBoundary
                ));
                let vm_commands = vm.host_commands().to_vec();
                let (jit_commands, _, _) =
                    jit_page_state_with_context(&compiled, 1, 1, &[*input], None);
                assert_eq!(
                    jit_commands.len(),
                    vm_commands.len(),
                    "command count for {source} input {input} {mode:?}"
                );
                for (index, (jit, vm_command)) in
                    jit_commands.iter().zip(vm_commands.iter()).enumerate()
                {
                    assert_eq!(jit.0, vm_command.opcode);
                    assert_eq!(
                        jit.2.map(f32::to_bits).to_vec(),
                        vm_command.args.map(f32::to_bits).to_vec(),
                        "command {index} args/id for {source} input {input} {mode:?}"
                    );
                    if vm_command.opcode == HostCommandOpcode::ShowImage as u16 {
                        let jit_id = jit.2[0] as u32;
                        let vm_id = vm_command.args[0] as u32;
                        assert_eq!(jit_id, vm_id);
                        let jit_spec = compiled
                            .images
                            .iter()
                            .find(|(id, _)| *id == jit_id)
                            .map(|(_, spec)| spec);
                        assert_eq!(jit_spec, vm.image_spec(vm_id));
                    }
                }
            }
        }
    }
}

#[test]
fn boolean_provenance_through_stack_containers_and_procedures_matches_vm() {
    let fonts = show_fonts();
    let setfont_sources = [
        "/p { true dup pop setfont } def /p load exec",
        "/p { false dup pop setfont } def /p load exec",
        "/p { 7 true exch pop setfont } def /p load exec",
        "/p { true 1 copy pop setfont } def /p load exec",
        "/p { true 0 index setfont } def /p load exec",
        "/p { 7 true 2 1 roll pop setfont } def /p load exec",
        "/p { [true] 0 get setfont } def /p load exec",
        "/p { [false] 0 get setfont } def /p load exec",
        "/p { << /b true >> /b get setfont } def /p load exec",
        "/p { /q { true } def /q load exec setfont } def /p load exec",
        "/p { /a 1 array def /a load 0 true put /a load 0 get setfont } def /p load exec",
    ];
    for source in setfont_sources {
        assert_page_state_matches_with_fonts(source, VmMode::Type4, &fonts);
        let tokens = parse_ps_program(source).expect("parse dynamic boolean setfont source");
        let program = compile_program(&tokens);
        let mut vm = Vm::<()>::default();
        for (id, metrics) in &fonts {
            vm.define_font(*id, metrics.clone());
        }
        vm.push(Value::Number(0.0));
        vm.push_compiled(program);
        assert!(vm.run().is_err(), "expected VM error for {source}");
        let status =
            eval_status_with_fonts_for_mode(source, 1, 1, &[0.0], VmMode::PostScript, &fonts);
        assert_eq!(
            status, EVAL_ERROR_TYPE,
            "unexpected JIT runtime error status for {source}"
        );
    }

    let conditional_sources = [
        "{ true dup pop { 3 setlinewidth } if }",
        "{ false dup pop { 3 setlinewidth } { 5 setmiterlimit } ifelse }",
        "/p { [true] 0 get { 3 setlinewidth } if } def /p load exec",
        "/p { [false] 0 get { 3 setlinewidth } { 5 setmiterlimit } ifelse } def /p load exec",
        "/p { << /b false >> /b get { 3 setlinewidth } { 5 setmiterlimit } ifelse } def /p load exec",
        "/p { /q { true } def /q load exec { 2 setlinecap } if } def /p load exec",
        "/p { 7 true 2 1 roll pop { 1 setlinewidth } if } def /p load exec",
        "/p { true 1 copy pop { 4 setlinejoin } if } def /p load exec",
        "/p { true 0 index { 2 setflat } if } def /p load exec",
    ];
    for source in conditional_sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }

    assert_eq!(eval("{true}", 1, 1, &[0.0]), vec![1.0]);
    assert_eq!(eval("{false}", 1, 1, &[0.0]), vec![0.0]);
    assert_eq!(
        eval("{true 2 add false 1 add}", 1, 2, &[0.0]),
        vec![3.0, 1.0]
    );
}

#[test]
fn image_dictionary_boolean_fields_through_values_match_vm() {
    let sources = [
        "<< /Width 8 /Height 1 /ImageMask [true] 0 get /DataSource <80> >> image",
        "/flags << /mask true >> def << /Width 8 /Height 1 /ImageMask flags /mask get /DataSource <80> >> image",
        "/flag { true } def << /Width 8 /Height 1 /ImageMask flag /DataSource <80> >> image",
        "<< /Width 8 /Height 1 /ImageMask false dup pop true exch pop /DataSource <80> >> image",
        "/p { [true] 0 get } def << /Width 8 /Height 1 /ImageMask p /DataSource <80> >> image",
        "/p { << /mask true >> /mask get } def << /Width 8 /Height 1 /ImageMask p /DataSource <80> >> image",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches(source, mode);
            let tokens = parse_ps_program(source).expect("parse boolean image dictionary source");
            let program = compile_program(&tokens);
            let compiled =
                compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
                    .expect("compile boolean image dictionary source");
            let (vm, show_ids) = vm_image_specs(source, mode, None);
            assert_eq!(
                compiled
                    .images
                    .iter()
                    .map(|(id, _)| *id)
                    .collect::<Vec<_>>(),
                show_ids,
                "boolean image ids mismatch for {mode:?}\nsource: {source}"
            );
            for (image_id, spec) in &compiled.images {
                assert_eq!(
                    vm.image_spec(*image_id),
                    Some(spec),
                    "boolean image spec mismatch for id {image_id} in {mode:?}\nsource: {source}"
                );
            }
        }
    }
}

#[test]
fn setfont_matches_vm_for_baked_fonts_and_shapes() {
    let mut widths = vec![0.0f32; 256];
    widths[b' ' as usize] = 0.25;
    widths[b'A' as usize] = 0.5;
    widths[b'B' as usize] = 1.0;
    let fonts = vec![(1, FontMetrics::new_with_code_bytes(widths, 7.0, 1))];
    let sources = [
        "1 setfont 10 setfontsize (AB) show",
        "1.9 setfont 10 setfontsize (AB) show",
        "1 setfontid 10 setfontsize << /FontId 1 >> setfont (AB) show",
        "1 setfontid 10 setfontsize << /FontId 1.9 >> setfont (AB) show",
        "1 setfontid 10 setfontsize << /FontId 1 /CodeBytes 2 >> setfont (\\001\\002) show",
        "1 setfontid 10 setfontsize << /FontId 1 /CodeBytes 2 >> setfont (\\001\\002) show << /FontId 1 /CodeBytes 1 >> setfont (AB) show",
        "1 setfontid 10 setfontsize << /FontId 1 /CodeBytes 2.9 >> setfont (\\001\\002) show",
        "1 setfontid 10 setfontsize << /FontId 1 /CodeLength 2 >> setfont (\\001\\002) show",
        "1 setfontid 10 setfontsize << /FontId 1 /CodeBytes 1 /CodeLength 2 >> setfont (AB) show",
        "1 setfontid 10 setfontsize << /FontId 1 /CodeBytes 3 >> setfont (AB) show",
        "1 setfontid 10 setfontsize << /FontId /x >> setfont (AB) show",
        "1 setfontid 10 setfontsize << /Other 1 >> setfont (AB) show",
        "1 setfontid 10 setfontsize << /FontId 1 /CodeBytes 2 >> setfont gsave 5 setfontsize (\\001\\002) show grestore (\\001\\002) show",
        "/p { (\\001\\002) show } def 1 setfontid 10 setfontsize << /FontId 1 /CodeBytes 2 >> setfont /p load exec",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }
}

#[test]
fn setfont_matches_vm_for_unbaked_unknown_fonts_and_static_operand_types() {
    let fonts = vec![(1, FontMetrics::new_with_code_bytes(vec![0.0; 256], 0.0, 1))];
    for source in [
        "2 setfont",
        "<< /FontId 2 >> setfont",
        "<< /FontId 2 /CodeBytes 2 >> setfont",
    ] {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }
    for source in [
        "/x setfont",
        "(abc) setfont",
        "[1] setfont",
        "pop setfont",
        "true setfont",
        "false setfont",
        "1 2 eq setfont",
    ] {
        assert_page_state_matches_with_fonts(source, VmMode::Type4, &fonts);
        let tokens = parse_ps_program(source).expect("parse setfont source");
        let program = compile_program(&tokens);
        let mut vm = Vm::<()>::default();
        for (id, metrics) in &fonts {
            vm.define_font(*id, metrics.clone());
        }
        vm.push(Value::Number(0.0));
        vm.push_compiled(program);
        assert!(vm.run().is_err(), "expected VM error for {source}");
        let (status, _) = eval_status_for_mode(source, 1, 1, &[0.0], VmMode::PostScript);
        assert_eq!(status, EVAL_ERROR_TYPE, "status for {source}");
    }
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert!(compile_with_mode("1 setfont", 1, 1, MemoryMode::Owned, mode).is_ok());
    }
}

fn show_fonts() -> Vec<(u32, FontMetrics)> {
    let mut one_widths = vec![0.0f32; 256];
    one_widths[b' ' as usize] = 0.25;
    one_widths[b'A' as usize] = 0.5;
    one_widths[b'B' as usize] = 1.0;
    let one = FontMetrics::new_with_code_bytes(one_widths, 7.0, 1);

    let mut two_widths = vec![0.0f32; 65_536];
    two_widths[0x0102] = 0.25;
    two_widths[0x0041] = 0.5;
    two_widths[0x0042] = 1.0;
    two_widths[0x0020] = 0.75;
    let two = FontMetrics::new_with_code_bytes(two_widths, 0.0, 2);

    let mut sjis_widths = vec![0.0f32; 65_536];
    sjis_widths[0x82a0] = 0.75;
    sjis_widths[0x0041] = 0.5;
    sjis_widths[0x0020] = 0.25;
    let sjis = FontMetrics::new_with_encoding(sjis_widths, 0.0, 3, false);

    let mut gbk_widths = vec![0.0f32; 65_536];
    gbk_widths[0xb0a1] = 0.25;
    gbk_widths[0x0042] = 0.5;
    let gbk = FontMetrics::new_with_encoding(gbk_widths, 0.0, 4, false);

    let mut vertical_widths = vec![0.0f32; 65_536];
    vertical_widths[1] = -1.0;
    vertical_widths[0x0020] = 0.5;
    let vertical = FontMetrics::new_with_encoding(vertical_widths, 0.0, 2, true);

    vec![(1, one), (2, two), (3, sjis), (4, gbk), (5, vertical)]
}

#[test]
fn codespace_ranges_match_vm() {
    let widths = vec![0.0f32; 256];
    let metrics = FontMetrics::new_with_code_bytes(widths, 0.25, 1)
        .with_width_overrides(vec![(0x41, 0.5), (0x81a0, 0.75), (0x42, 0.4)])
        .with_codespaces(vec![
            CodespaceRange::new(0x20, 0x7e, 1),
            CodespaceRange::new(0x8100, 0x81ff, 2),
        ]);
    let fonts = vec![(1, metrics)];
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches_with_fonts(
            "1 setfontid 10 setfontsize 1 0 0 1 0 0 settextmatrix (A\\201\\240B) show",
            mode,
            &fonts,
        );
        assert_page_state_matches_with_fonts(
            "1 setfontid 10 setfontsize 1 0 0 1 0 0 settextmatrix (\\201\\240) show",
            mode,
            &fonts,
        );
    }
}

#[test]
fn wide_codespaces_match_vm_beyond_show_text_range() {
    let widths = vec![0.0f32; 256];
    let metrics = FontMetrics::new_with_code_bytes(widths, 0.25, 1)
        .with_width_overrides(vec![(0x0102_0304, 0.75), (0x41, 0.5)])
        .with_codespaces(vec![
            CodespaceRange::new(0x20, 0x7e, 1),
            CodespaceRange::new(0x0100_0000, 0x01ff_ffff, 4),
        ]);
    let fonts = vec![(1, metrics)];
    let sources = [
        "1 setfontid 10 setfontsize 1 0 0 1 10 20 settextmatrix <0102030401020305> show",
        "1 setfontid 10 setfontsize 1 0 0 1 10 20 settextmatrix <0102030441> show",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }
}

#[test]
fn wide_sparse_width_overrides_match_vm() {
    let widths = vec![0.0f32; 256];
    let metrics = FontMetrics::new_with_code_bytes(widths, 0.25, 4)
        .with_codespaces(vec![CodespaceRange::new(0x0100_0000, 0xffff_ffff, 4)])
        .with_width_overrides(vec![(0x8000_0000, 0.75), (0xffff_ffff, 1.5)]);
    let fonts = vec![(1, metrics)];
    let source = "1 setfontid 10 setfontsize 1 0 0 1 10 20 settextmatrix <80000000ffffffff> show";
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches_with_fonts(source, mode, &fonts);
    }
}

#[test]
fn vertical_origins_match_vm() {
    let widths = vec![0.0f32; 256];
    let metrics = FontMetrics::new_with_encoding(widths, 0.5, 1, true).with_vertical_origins(
        vec![(0x41, 0.3, 0.8)],
        0.9,
        0.4,
        vec![(0x42, 0.6)],
    );
    let fonts = vec![(1, metrics)];
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches_with_fonts(
            "1 setfontid 10 setfontsize 1 0 1 0 10 20 settextmatrix (AB) show",
            mode,
            &fonts,
        );
    }
}

#[test]
fn sparse_width_overrides_match_vm() {
    let widths = vec![0.6f32, 0.1, 0.2, 0.4];
    let metrics = FontMetrics::new_with_code_bytes(widths, 0.5, 1).with_width_overrides(vec![
        (2, 0.9),
        (10, 0.3),
        (100, 0.8),
    ]);
    let fonts = vec![(1, metrics)];
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches_with_fonts(
            "1 setfontid 10 setfontsize 1 0 0 1 0 0 settextmatrix (\\001\\002\\012\\144) show",
            mode,
            &fonts,
        );
    }
}

#[test]
fn runtime_setfont_matches_vm_for_numeric_dict_and_shapes() {
    let fonts = show_fonts();
    let sources = [
        "1 0 add setfont 10 setfontsize (AB) show",
        "4 2 sub setfont 10 setfontsize (\\001\\002\\000A) show",
        "3 0 add setfont 10 setfontsize (\\202\\240A) show",
        "4 0 add setfont 10 setfontsize (\\260\\241B) show",
        "5 0 add setfont 10 setfontsize 1 0 1 0 10 20 settextmatrix (\\000\\001) show",
        "5 0 add setfont 10 setfontsize 2 setcharspacing 3 setwordspacing 80 sethorizontalscale 1 0 1 0 10 20 settextmatrix (\\000\\040\\000\\001) show",
        "1 0 add 1 copy pop setfont 10 setfontsize (AB) show",
        "1 0 add 0 index setfont 10 setfontsize (AB) show",
        "/d << /FontId 1 /CodeBytes 2 >> def /d load setfont 10 setfontsize (\\001\\002) show",
        "/d << /FontId 2 /CodeBytes 1 >> def /d load setfont 10 setfontsize (AB) show",
        "/d << /FontId 2 /CodeLength 1 >> def /d load setfont 10 setfontsize (AB) show",
        "/d << /FontId 2 /CodeBytes 1 /CodeLength 2 >> def /d load setfont 10 setfontsize (AB) show",
        "2 setfontid 10 setfontsize /d << /FontId 2 /CodeBytes 3 /CodeLength 2 >> def /d load setfont (\\001\\002\\000A) show",
        "2 setfontid 10 setfontsize /d << /FontId 2 /CodeBytes /x /CodeLength 1 >> def /d load setfont (\\001\\002\\000A) show",
        "1 setfontid 10 setfontsize /d << /CodeBytes 2 >> def /d load setfont (AB) show",
        "1 setfontid 10 setfontsize /d << /FontId /x /CodeBytes 2 >> def /d load setfont (AB) show",
        "[<< /FontId 1 /CodeBytes 2 >>] 0 get setfont 10 setfontsize (\\001\\002) show",
        "1 dict begin /FontId 1 def /CodeBytes 2 def currentdict end setfont 10 setfontsize (\\001\\002) show",
        "1 2 /setfont exec 10 setfontsize (\\001\\002) show",
        "9 0 add setfont 10 setfontsize (AB) show",
        "0 5 sub setfont 10 setfontsize (AB) show",
        "/d << /FontId 9 /CodeBytes 2 >> def /d load setfont 10 setfontsize (AB) show",
        "/d << /FontId 2 /CodeBytes 2 >> def gsave 5 setfontsize /d load setfont 10 setfontsize (\\001\\002) show grestore (\\001\\002) show",
        "gsave /d << /FontId 2 /CodeBytes 1 >> def /d load setfont 10 setfontsize (AB) show grestore 10 setfontsize (AB) show",
        "2 setfontid 10 setfontsize gsave /d << /FontId 2 /CodeBytes 1 >> def /d load setfont 15 setfontsize (AB) show grestore (AB) show",
        "/f 2 def /f load setfont 10 setfontsize (\\001\\002\\000A) show",
        "/p { 1 setfont } def /p load exec 10 setfontsize (AB) show",
        "1 2 add setfont 10 setfontsize (\\001\\002\\000A) show",
        "<< /FontId 2 index >> setfont",
        "<< /FontId 1 /CodeBytes 4 index >> setfont",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }
}

#[test]
fn runtime_setfont_in_dynamic_procedures_and_loops_matches_vm() {
    let fonts = show_fonts();
    let sources = [
        "{/p {1 setfont 10 setfontsize (AB) show} def /p load exec}",
        "{/p {<< /FontId 1 /CodeBytes 2 >> setfont 10 setfontsize (\\001\\002) show} def /p load exec}",
        "{/p {/d << /FontId 2 /CodeLength 1 >> def /d load setfont 10 setfontsize (AB) show} def /p load exec}",
        "{/p {1 2 /setfont exec 10 setfontsize (\\001\\002) show} def /p load exec}",
        "{/p {5 setfont 10 setfontsize 1 0 1 0 10 20 settextmatrix (\\000\\001) show} def /p load exec}",
        "{/p {1 0 add {dup pop 1 setfont} repeat 10 setfontsize (AB) show} def /p load exec}",
        "{/p {2 setfontid 10 setfontsize gsave /d << /FontId 2 /CodeBytes 1 >> def /d load setfont 15 setfontsize (AB) show grestore (AB) show} def /p load exec}",
        "{/p {/d << /FontId 9 /CodeBytes 2 >> def /d load setfont 10 setfontsize (AB) show} def /p load exec}",
    ];
    for source in sources {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            assert_page_state_matches_with_fonts(source, mode, &fonts);
        }
    }
}

fn eval_status_with_fonts_for_mode(
    source: &str,
    inputs: usize,
    outputs: usize,
    data: &[f32],
    mode: VmMode,
    fonts: &[(u32, FontMetrics)],
) -> i32 {
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let compiled =
        compile_ir_for_mode_with_fonts(&program, inputs, outputs, MemoryMode::Owned, mode, fonts)
            .expect("compile status source with fonts");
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
    eval.call(
        &mut store,
        (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, count),
    )
    .expect("eval call")
}

#[test]
fn runtime_setfont_error_cases_match_vm_semantics() {
    let fonts = show_fonts();
    // Type 4 ignores a dynamically supplied non-number/non-dict operand.
    for source in [
        "/x (abc) def 1 setfontid 10 setfontsize /x load setfont (AB) show",
        "/x /name def 1 setfontid 10 setfontsize /x load setfont (AB) show",
        "/p {pop setfont} def /p load exec",
        "/p {true setfont} def /p load exec",
        "/p {false setfont} def /p load exec",
        "/p {1 2 eq setfont} def /p load exec",
        "/p {1 2 add 2 eq setfont} def /p load exec",
        "/x (abc) def /p {/x load setfont} def /p load stopped",
        "/x (abc) def /p {true /x load setfont} def /p load stopped",
        "/p {pop setfont} def /p load stopped",
    ] {
        assert_page_state_matches_with_fonts(source, VmMode::Type4, &fonts);
    }
    for source in [
        "/x (abc) def /p {/x load setfont} def /p load stopped",
        "/p {pop setfont} def /p load stopped",
        "/p {true setfont} def /p load stopped",
        "/p {1 2 eq setfont} def /p load stopped",
    ] {
        assert_page_state_matches_with_fonts(source, VmMode::PostScript, &fonts);
    }
    // PostScript mode reports a runtime type error for the same invalid operands.
    for source in [
        "/x (abc) def /x load setfont",
        "/x /name def /x load setfont",
        "/p {pop setfont} def /p load exec",
        "/p {true setfont} def /p load exec",
        "/p {1 2 eq setfont} def /p load exec",
        "/p {1 2 add 2 eq setfont} def /p load exec",
    ] {
        let tokens = parse_ps_program(source).expect("parse");
        let program = compile_program(&tokens);
        let mut vm = Vm::<()>::default();
        for (id, metrics) in &fonts {
            vm.define_font(*id, metrics.clone());
        }
        vm.push(Value::Number(0.0));
        vm.push_compiled(program);
        assert!(vm.run().is_err(), "expected VM error for {source}");
        let status =
            eval_status_with_fonts_for_mode(source, 1, 1, &[0.0], VmMode::PostScript, &fonts);
        assert_eq!(
            status, EVAL_ERROR_TYPE,
            "unexpected JIT runtime error status for {source}"
        );
    }
}

#[test]
fn runtime_setfont_marks_and_grestore_restores_text_presence() {
    let fonts = show_fonts();
    let presence_after = |source: &str| -> u32 {
        let tokens = parse_ps_program(source).expect("parse");
        let program = compile_program(&tokens);
        let compiled = compile_ir_for_mode_with_fonts(
            &program,
            1,
            1,
            MemoryMode::Owned,
            VmMode::PostScript,
            &fonts,
        )
        .expect("compile presence source");
        let engine = wasmi::Engine::default();
        let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
        let mut store = wasmi::Store::new(&engine, ());
        let linker = host_linker(&engine);
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .expect("instantiate");
        let memory = instance.get_memory(&store, "memory").expect("memory");
        memory
            .write(&mut store, INPUT_OFFSET as usize, &0.0f32.to_le_bytes())
            .expect("write input");
        let eval = instance
            .get_typed_func::<(i32, i32, i32, i32), i32>(&store, "eval")
            .expect("eval export");
        assert_eq!(
            eval.call(
                &mut store,
                (0, INPUT_OFFSET as i32, OUTPUT_OFFSET as i32, 1),
            )
            .expect("eval call"),
            0
        );
        let mut bytes = [0u8; 4];
        memory
            .read(&store, text_presence_addr(0) as usize, &mut bytes)
            .expect("read presence");
        u32::from_le_bytes(bytes)
    };
    assert_eq!(
        presence_after("/d << /FontId 2 >> def /d load setfont"),
        1u32 << HostRegister::TextFont.index()
    );
    assert_eq!(
        presence_after("/d << /FontId 2 >> def gsave /d load setfont grestore"),
        0
    );
}

#[test]
fn endtext_matches_vm_in_both_modes() {
    let metrics = FontMetrics::new_with_code_bytes(vec![0.5; 128], 0.5, 1);
    let source = "1 setfontid 12 setfontsize 1 0 0 1 10 20 settextmatrix (A) show endtext";
    for mode in [VmMode::Type4, VmMode::PostScript] {
        assert_page_state_matches_with_fonts(source, mode, &[(1, metrics.clone())]);
    }
}

fn assert_dynamic_image_stream_matches(
    source: &str,
    mode: VmMode,
    input: f32,
    context: Option<&ContextRegisters>,
) {
    let tokens = parse_ps_program(source).expect("parse dynamic image source");
    let program = compile_program(&tokens);
    let compiled = compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
        .unwrap_or_else(|error| panic!("compile failed for {mode:?}\n{source}\n{error}"));
    let image_ids: Vec<u32> = compiled.images.iter().map(|(id, _)| *id).collect();
    assert!(
        image_ids.windows(2).all(|pair| pair[0] < pair[1]),
        "baked image ids are not strictly increasing for {source}: {image_ids:?}"
    );
    let (vm_commands, vm_context, vm_host) =
        vm_page_state_with_fonts_and_context_input(source, mode, &[], context, input);
    let (jit_commands, jit_context, jit_host) =
        jit_page_state_with_context(&compiled, 1, 1, &[input], context);
    // Re-run VM to recover specs.
    let tokens = parse_ps_program(source).expect("parse");
    let program = compile_program(&tokens);
    let mut vm = match mode {
        VmMode::PostScript => Vm::<()>::default(),
        VmMode::Type4 => Vm::new_type4(),
    };
    if let Some(ctx) = context {
        for reg in ContextRegister::ALL {
            vm.write_context(reg, ctx.read(reg));
        }
    }
    vm.push(Value::Number(input));
    vm.push_compiled(program);
    let outcome = vm.run().expect("run vm");
    assert!(matches!(
        outcome,
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    assert_eq!(
        jit_commands.len(),
        vm_commands.len(),
        "command count mismatch for {mode:?} input {input}\n{source}\nvm={vm_commands:?}\njit={jit_commands:?}"
    );
    for (index, (vm_cmd, jit_cmd)) in vm_commands.iter().zip(jit_commands.iter()).enumerate() {
        let (jit_op, jit_argc, jit_args) = jit_cmd;
        assert_eq!(*jit_op, vm_cmd.opcode, "opcode {index} for {source}");
        assert!((*jit_argc as usize) <= 8);
        if vm_cmd.opcode == HostCommandOpcode::ShowImage as u16 {
            let vm_id = vm_cmd.args[0] as u32;
            let jit_id = jit_args[0] as u32;
            let jit_spec = compiled
                .images
                .iter()
                .find(|(id, _)| *id == jit_id)
                .map(|(_, spec)| spec)
                .unwrap_or_else(|| panic!("jit image id {jit_id} not baked for {source}"));
            let vm_spec = vm
                .image_spec(vm_id)
                .unwrap_or_else(|| panic!("vm image id {vm_id} missing for {source}"));
            assert_eq!(
                jit_spec, vm_spec,
                "image spec mismatch at cmd {index} mode {mode:?} input {input}\n{source}\nvm_id={vm_id} jit_id={jit_id}"
            );
            assert_eq!(
                (1..8).map(|i| jit_args[i].to_bits()).collect::<Vec<_>>(),
                (1..8).map(|i| vm_cmd.args[i].to_bits()).collect::<Vec<_>>(),
                "image matrix mismatch at cmd {index} mode {mode:?} input {input}\n{source}"
            );
        } else {
            assert_eq!(
                jit_args.map(f32::to_bits),
                vm_cmd.args.map(f32::to_bits),
                "args mismatch at cmd {index} mode {mode:?} input {input}\n{source}"
            );
        }
    }
    for (register, (vm_value, jit_value)) in ContextRegister::ALL
        .iter()
        .zip(vm_context.iter().zip(jit_context.iter()))
    {
        assert_eq!(
            jit_value.to_bits(),
            vm_value.to_bits(),
            "context {register:?} mismatch {mode:?} input {input}\n{source}"
        );
    }
    for (register, (vm_value, jit_value)) in HostRegister::ALL
        .iter()
        .zip(vm_host.iter().zip(jit_host.iter()))
    {
        assert_eq!(
            jit_value.to_bits(),
            vm_value.to_bits(),
            "host {register:?} mismatch {mode:?} input {input}\n{source}"
        );
    }
}

#[test]
fn runtime_selected_image_dictionaries_match_vm() {
    let cases: &[(&str, &[f32])] = &[
        (
            "[ << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> ] exch get image",
            &[0.0, 1.0],
        ),
        (
            "<< /a << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> /b << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> >> exch 0 gt { /b } { /a } ifelse get image",
            &[0.0, 1.0],
        ),
        (
            "dup 0 gt { << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) /ImageMatrix [1 0 0 1 3 4] >> image } { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) /ImageMatrix [1 0 0 1 5 6] >> image } ifelse",
            &[0.0, 1.0],
        ),
        (
            "[{ << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image }] exch get exec",
            &[0.0, 1.0],
        ),
        (
            "/p { dup 0 gt { << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image } { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image } ifelse } def /p load exec",
            &[0.0, 1.0],
        ),
        (
            "dup 0 gt { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) /ImageMatrix [1 0 0 1 7 8] >> } { << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) /ImageMatrix [1 0 0 1 9 10] >> } ifelse image",
            &[0.0, 1.0],
        ),
        (
            "/d << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> def dup 0 gt { d /Width 2 put } if d image",
            &[0.0, 1.0],
        ),
        (
            "/d << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> def dup 0 gt { d /Width 2 put } { d /Width 1 put } ifelse d image",
            &[0.0, 1.0],
        ),
        (
            "/d << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> def dup 0 gt { d /Width 1 put d /Width 2 put } if d image",
            &[0.0, 1.0],
        ),
        (
            "[ << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) /SMask << /Width 1 /Height 1 /DataSource <80> >> >> << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> ] exch get image",
            &[0.0, 1.0],
        ),
    ];
    for (source, inputs) in cases {
        for input in *inputs {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(source, mode, *input, None);
            }
        }
    }
}

#[test]
fn state_mutating_runtime_repeat_and_loop_match_vm_and_capacity() {
    let cases: &[(&str, &[f32])] = &[
        (
            "/i 0 def dup { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } repeat",
            &[0.0, 1.0, 3.0, 8.0],
        ),
        (
            "/i 0 def dup { /i i 1 add def i setlinewidth << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } repeat",
            &[0.0, 1.0, 3.0],
        ),
        (
            "/i 0 def dup { /i i 1 add def i setlinewidth } repeat",
            &[0.0, 3.0, 10.0],
        ),
        (
            "/i 0 def { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image i 3 ge { exit } if } loop",
            &[0.0],
        ),
        (
            "/i 0 def dup { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image exch 1 sub dup 0 le { pop exit } if } loop",
            &[0.0, 1.0, 3.0],
        ),
        (
            "/i 0 def dup { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) /ImageMatrix [i 0 0 1 0 0] >> image } repeat",
            &[0.0, 1.0, 3.0],
        ),
    ];
    for (source, inputs) in cases {
        for input in *inputs {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(source, mode, *input, None);
            }
        }
    }

    for source in [
        "/i 0 def dup { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } repeat",
        "/i 0 def dup { /i i 1 add def << /Width i 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) /ImageMatrix [i 0 0 1 0 0] >> image } repeat",
    ] {
        for mode in [VmMode::Type4, VmMode::PostScript] {
            let (full_status, _) =
                eval_status_for_mode(source, 1, 1, &[JIT_HOST_COMMAND_CAPACITY as f32], mode);
            assert_eq!(
                full_status, 0,
                "expected exact-capacity success for {mode:?}\n{source}"
            );
            let (status, _) = eval_status_for_mode(
                source,
                1,
                1,
                &[(JIT_HOST_COMMAND_CAPACITY + 1) as f32],
                mode,
            );
            assert_eq!(
                status, EVAL_ERROR_COMMAND_QUEUE,
                "expected queue overflow for {mode:?}\n{source}"
            );
        }
    }
    let (status, _) = eval_status_for_mode(
        "/i 0 def dup { /i i 1 add def i setlinewidth } repeat",
        1,
        1,
        &[80.0],
        VmMode::PostScript,
    );
    assert_eq!(status, EVAL_ERROR_COMMAND_QUEUE);
}

#[test]
fn save_restore_image_mutations_match_vm() {
    let cases: &[(&str, &[f32])] = &[
        (
            "save /s exch def /d << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> def d /Width 2 put d image /s load restore",
            &[0.0],
        ),
        (
            "/d << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> def d image save /s exch def d /Width 2 put d image /s load restore d image",
            &[0.0],
        ),
    ];
    for (source, inputs) in cases {
        for input in *inputs {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(source, mode, *input, None);
            }
        }
    }
}

#[test]
fn dynamic_image_page_content_roundtrip() {
    let source = "[ << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> ] exch get image";
    let tokens = parse_ps_program(source).expect("parse page image source");
    let program = Arc::new(torcular_content::ps_ir::compile_tokens(&tokens));
    for mode in [VmMode::Type4, VmMode::PostScript] {
        let content = compile_page_content_with_mode_and_fonts(
            Arc::clone(&program),
            1,
            1,
            MemoryMode::Owned,
            ContextRegisters::default(),
            mode,
            &[],
        )
        .expect("compile dynamic image page content");
        assert_eq!(content.images().len(), 2);
        assert!(content
            .images()
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0));
        let bytes = content.encode().expect("encode dynamic image page content");
        let decoded = PageContent::decode(&bytes).expect("decode dynamic image page content");
        assert_eq!(decoded.images(), content.images());
        let restored = restore_page_content(&decoded).expect("restore dynamic image page content");
        assert_eq!(restored.images, content.images());
    }
}

#[test]
fn host_image_decoder_hook_is_vm_only_diagnostic() {
    let source = "<< /OnlyHostDecoder 1 >> image";
    let tokens = parse_ps_program(source).expect("parse host-decoder image source");
    let program = compile_program(&tokens);
    let expected = ImageSpec {
        width: 2,
        height: 1,
        components: 1,
        filter: ImageFilter::Raw,
        data: vec![7, 9],
        alpha: None,
    };
    let mut vm = Vm::<()>::default();
    let decoded = expected.clone();
    vm.set_image_decoder(Arc::new(move |_dict| Some(decoded.clone())));
    vm.push_compiled(program);
    let outcome = vm.run().expect("run VM host-decoder image source");
    assert!(matches!(
        outcome,
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    let command = vm
        .host_commands()
        .iter()
        .find(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
        .expect("VM host-decoder ShowImage command");
    let id = command.args[0] as u32;
    assert_eq!(vm.image_spec(id), Some(&expected));

    for mode in [VmMode::Type4, VmMode::PostScript] {
        match compile_with_mode(source, 1, 1, MemoryMode::Owned, mode) {
            Err(Error::Unsupported(message)) => {
                assert!(
                    message.contains("host image decoder/rasterizer import"),
                    "missing wasm host-decoder diagnostic for {mode:?}: {message}"
                );
                assert!(message.contains("set_image_decoder"));
            }
            other => panic!("expected host-decoder rejection in {mode:?}: {other:?}"),
        }
    }
}

type HostedState = Rc<RefCell<PsJitHost>>;

fn host_linker_with_state(engine: &wasmi::Engine) -> wasmi::Linker<HostedState> {
    let mut linker = wasmi::Linker::new(engine);
    linker
        .func_wrap("env", "sin", |_: wasmi::Caller<'_, HostedState>, x: f32| {
            x.sin()
        })
        .unwrap();
    linker
        .func_wrap("env", "cos", |_: wasmi::Caller<'_, HostedState>, x: f32| {
            x.cos()
        })
        .unwrap();
    linker
        .func_wrap("env", "ln", |_: wasmi::Caller<'_, HostedState>, x: f32| {
            x.ln()
        })
        .unwrap();
    linker
        .func_wrap("env", "log", |_: wasmi::Caller<'_, HostedState>, x: f32| {
            x.log10()
        })
        .unwrap();
    linker
        .func_wrap("env", "exp", |_: wasmi::Caller<'_, HostedState>, x: f32| {
            x.exp()
        })
        .unwrap();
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

fn run_hosted(
    compiled: &Compiled,
    inputs: usize,
    outputs: usize,
    data: &[f32],
    host: &HostedState,
    context: Option<&ContextRegisters>,
) -> (i32, Vec<f32>, Vec<(u16, u16, [f32; 8])>) {
    assert_eq!(data.len() % inputs, 0);
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, &compiled.bytes).expect("valid wasm");
    let mut store = wasmi::Store::new(&engine, Rc::clone(host));
    let linker = host_linker_with_state(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiate hosted");
    let memory = instance.get_memory(&store, "memory").expect("memory");
    if let Some(context) = context {
        for register in ContextRegister::ALL {
            memory
                .write(
                    &mut store,
                    context_register_addr(0, register) as usize,
                    &context.read(register).to_le_bytes(),
                )
                .unwrap();
        }
    }
    let mut input_bytes = Vec::with_capacity(data.len() * 4);
    for value in data {
        input_bytes.extend_from_slice(&value.to_le_bytes());
    }
    memory
        .write(&mut store, INPUT_OFFSET as usize, &input_bytes)
        .unwrap();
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
    let mut commands = Vec::new();
    for index in 0..command_count {
        let mut bytes = [0u8; 40];
        memory
            .read(&store, host_command_addr(0, index) as usize, &mut bytes)
            .unwrap();
        let opcode = u16::from_le_bytes([bytes[0], bytes[1]]);
        let argc = u16::from_le_bytes([bytes[2], bytes[3]]);
        let mut args = [0.0f32; 8];
        for (slot, arg) in args.iter_mut().enumerate() {
            let start = 4 + slot * 4;
            *arg = f32::from_le_bytes([
                bytes[start],
                bytes[start + 1],
                bytes[start + 2],
                bytes[start + 3],
            ]);
        }
        commands.push((opcode, argc, args));
    }
    (status, values, commands)
}

fn compiled_view(compiled: &Compiled) -> PsJitHost {
    PsJitHost::new(compiled.images.clone(), compiled.names.clone())
}

#[test]
fn host_image_decoder_compile_hook_bakes_and_preserves_import_abi() {
    let source = "<< /OnlyHostDecoder 1 >> image";
    let tokens = parse_ps_program(source).expect("parse host image source");
    let program = compile_program(&tokens);
    let expected = ImageSpec {
        width: 2,
        height: 1,
        components: 1,
        filter: ImageFilter::Raw,
        data: vec![7, 9],
        alpha: None,
    };
    let mut vm = Vm::<()>::default();
    let decoded = expected.clone();
    vm.set_image_decoder(Arc::new(move |_dict| Some(decoded.clone())));
    vm.push(Value::Number(0.0));
    vm.push_compiled(program.clone());
    let outcome = vm.run().expect("run VM host-decoder image source");
    assert!(matches!(
        outcome,
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    let vm_command = vm
        .host_commands()
        .iter()
        .find(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
        .expect("VM ShowImage command");
    let vm_id = vm_command.args[0] as u32;
    assert_eq!(vm.image_spec(vm_id), Some(&expected));

    let decoder_spec = expected.clone();
    let decoder: Arc<dyn Fn(&torcular_content::ps_vm::PsDict) -> Option<ImageSpec>> =
        Arc::new(move |_dict| Some(decoder_spec.clone()));
    let options = CompileOptions::type4(MemoryMode::Owned).with_host_image_decode();
    let compiled = compile_ir_with_compile_options_fonts_and_decoder(
        &program,
        1,
        1,
        options,
        &[],
        Some(decoder),
    )
    .expect("compile with compile-time decoder");
    assert_eq!(compiled.images.len(), 1);
    assert_eq!(compiled.images[0].1, expected);
    assert_eq!(
        wasm_imports(&compiled.bytes),
        ["sin", "cos", "ln", "log", "exp", "atan2", "pow"],
        "a statically decoded image must keep the seven-import ABI"
    );
    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    let default_context = ContextRegisters::default();
    let (status, _, commands) = run_hosted(&compiled, 1, 1, &[0.0], &host, Some(&default_context));
    assert_eq!(status, 0);
    let command = commands
        .iter()
        .find(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
        .expect("JIT ShowImage command");
    assert_eq!(command.2[0], 1.0);
    assert_eq!(
        command.2[1..7]
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>(),
        vm_command.args[1..7]
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>()
    );
}

fn wasm_imports(bytes: &[u8]) -> Vec<String> {
    fn uleb(bytes: &[u8], pos: &mut usize) -> u32 {
        let mut result = 0u32;
        let mut shift = 0u32;
        loop {
            let byte = bytes[*pos];
            *pos += 1;
            result |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return result;
            }
            shift += 7;
        }
    }
    let mut pos = 8usize;
    let mut imports = Vec::new();
    while pos < bytes.len() {
        let id = bytes[pos];
        pos += 1;
        let len = uleb(bytes, &mut pos) as usize;
        let end = pos + len;
        if id == 2 {
            let count = uleb(bytes, &mut pos);
            for _ in 0..count {
                let module_len = uleb(bytes, &mut pos) as usize;
                pos += module_len;
                let name_len = uleb(bytes, &mut pos) as usize;
                imports.push(String::from_utf8_lossy(&bytes[pos..pos + name_len]).into_owned());
                pos += name_len;
                let kind = bytes[pos];
                pos += 1;
                match kind {
                    0 => {
                        let _ = uleb(bytes, &mut pos);
                    }
                    1 => {
                        let _ = bytes[pos];
                        pos += 1;
                        let _ = uleb(bytes, &mut pos);
                        let flags = uleb(bytes, &mut pos);
                        if flags & 1 != 0 {
                            let _ = uleb(bytes, &mut pos);
                        }
                    }
                    2 => {
                        let flags = uleb(bytes, &mut pos);
                        let _ = uleb(bytes, &mut pos);
                        if flags & 1 != 0 {
                            let _ = uleb(bytes, &mut pos);
                        }
                    }
                    3 => {
                        let _ = bytes[pos];
                        let _ = bytes[pos + 1];
                        pos += 2;
                    }
                    _ => panic!("unknown import kind {kind}"),
                }
            }
            break;
        }
        pos = end;
    }
    imports
}

#[test]
fn host_image_decoder_runtime_import_matches_vm() {
    let source = "/w exch def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image";
    let tokens = parse_ps_program(source).expect("parse runtime image source");
    let program = compile_program(&tokens);
    let decoder: Arc<dyn Fn(&torcular_content::ps_vm::PsDict) -> Option<ImageSpec>> =
        Arc::new(|dict| {
            let width = match dict.get("Width") {
                Some(Value::Number(number)) if number >= 1.0 => number as u32,
                _ => return None,
            };
            Some(ImageSpec {
                width,
                height: 1,
                components: 1,
                filter: ImageFilter::Raw,
                data: vec![7, width as u8],
                alpha: None,
            })
        });
    let mut vm = Vm::<()>::default();
    vm.set_image_decoder(Arc::clone(&decoder));
    vm.push(Value::Number(2.0));
    vm.push_compiled(program.clone());
    assert!(matches!(
        vm.run().expect("run VM runtime image"),
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    let vm_command = vm
        .host_commands()
        .iter()
        .find(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
        .expect("VM ShowImage runtime image");
    let vm_id = vm_command.args[0] as u32;
    let vm_spec = vm.image_spec(vm_id).expect("VM image spec").clone();

    let options = CompileOptions::type4(MemoryMode::Owned).with_host_image_decode();
    let compiled =
        compile_ir_with_compile_options(&program, 1, 1, options).expect("compile runtime image");
    let imports = wasm_imports(&compiled.bytes);
    assert_eq!(imports.len(), 8, "{imports:?}");
    assert_eq!(imports[7], HOST_IMAGE_DECODE_IMPORT);

    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    host.borrow_mut().set_image_decoder(Arc::clone(&decoder));
    let context = ContextRegisters::default();
    let (status, _, commands) = run_hosted(&compiled, 1, 1, &[2.0], &host, Some(&context));
    assert_eq!(status, 0);
    let jit_command = commands
        .iter()
        .find(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
        .expect("JIT runtime ShowImage");
    let jit_id = jit_command.2[0] as u32;
    assert_eq!(
        host.borrow()
            .images()
            .iter()
            .find(|(id, _)| *id == jit_id)
            .map(|(_, spec)| spec),
        Some(&vm_spec)
    );
    assert_eq!(
        jit_command.2[1..7]
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>(),
        vm_command.args[1..7]
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>()
    );

    // Without a host decoder the runtime import declines and the sample
    // reports the bounded image-decode error instead of trapping.
    let no_decoder = Rc::new(RefCell::new(compiled_view(&compiled)));
    let (status, _, commands) = run_hosted(&compiled, 1, 1, &[2.0], &no_decoder, Some(&context));
    assert_eq!(status, EVAL_ERROR_IMAGE_DECODE);
    assert!(!commands
        .iter()
        .any(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16));

    // A decoder that rejects a custom dictionary follows the same path.
    let declining: Arc<dyn Fn(&torcular_content::ps_vm::PsDict) -> Option<ImageSpec>> =
        Arc::new(|_| None);
    let declining_host = Rc::new(RefCell::new(compiled_view(&compiled)));
    declining_host.borrow_mut().set_image_decoder(declining);
    let (status, _, _) = run_hosted(&compiled, 1, 1, &[2.0], &declining_host, Some(&context));
    assert_eq!(status, EVAL_ERROR_IMAGE_DECODE);
}

#[test]
fn host_image_decode_option_preserves_imports_for_decodable_images() {
    let source = "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image";
    let tokens = parse_ps_program(source).expect("parse static image source");
    let program = compile_program(&tokens);
    let options = CompileOptions::type4(MemoryMode::Owned).with_host_image_decode();
    let compiled =
        compile_ir_with_compile_options(&program, 1, 1, options).expect("compile static image");
    assert_eq!(
        wasm_imports(&compiled.bytes),
        ["sin", "cos", "ln", "log", "exp", "atan2", "pow"]
    );
}

fn vm_numeric_outputs(vm: &Vm<()>, outputs: usize) -> Vec<f32> {
    let numbers: Vec<f32> = vm.operands().iter().filter_map(Value::as_number).collect();
    let skip = numbers.len().saturating_sub(outputs);
    let mut out = numbers[skip..].to_vec();
    out.resize(outputs, 0.0);
    out
}

fn compile_postscript_with_file_table(
    source: &str,
    outputs: usize,
) -> (Arc<torcular_content::ps_ir::PsProgram>, Compiled) {
    let tokens = parse_ps_program(source).expect("parse file source");
    let program = compile_program(&tokens);
    let options = CompileOptions::postscript(MemoryMode::Owned).with_host_file_table();
    let compiled = compile_ir_with_compile_options(&program, 1, outputs, options)
        .unwrap_or_else(|error| panic!("compile file source {source}: {error}"));
    (program, compiled)
}

fn assert_file_case(source: &str, outputs: usize, input: f32, files: &[(&str, &[u8], bool, bool)]) {
    let (program, compiled) = compile_postscript_with_file_table(source, outputs);
    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    for (name, data, readable, writable) in files {
        host.borrow_mut()
            .file_table_mut()
            .define_file(name, data, *readable, *writable)
            .expect("define host file");
    }
    let context = ContextRegisters::default();
    let (status, jit_out, _) = run_hosted(&compiled, 1, outputs, &[input], &host, Some(&context));
    let mut vm = Vm::<()>::default();
    for (name, data, readable, writable) in files {
        vm.define_file(name, data, *readable, *writable)
            .expect("define VM file");
    }
    vm.push(Value::Number(input));
    vm.push_compiled(program);
    let outcome = vm.run().expect("run VM file program");
    assert!(
        matches!(outcome, RunOutcome::Completed | RunOutcome::PageBoundary),
        "unexpected VM outcome {outcome:?} for {source}"
    );
    assert_eq!(status, 0, "JIT status for {source}");
    let vm_out = vm_numeric_outputs(&vm, outputs);
    assert_eq!(jit_out, vm_out, "outputs for {source}");
    let host_files = host.borrow().file_table().clone();
    assert_eq!(
        host_files.file_names(),
        vm.file_names(),
        "file names for {source}"
    );
    for name in host_files.file_names() {
        assert_eq!(
            host_files.file_contents(name),
            vm.file_contents(name),
            "contents of {name} for {source}"
        );
    }
}

#[test]
fn host_file_table_operators_match_vm_and_bounded_host_interface() {
    // file_procedure_case
    assert_file_case(
        "pop (m) (w) file /h exch def /p { h (pq) writestring } def p p h fileposition h closefile",
        1,
        0.0,
        &[("m", b"", true, true)],
    );
    assert_file_case(
        "pop (m) (w) file /h exch def h (xy) writestring h fileposition h flushfile h closefile",
        1,
        0.0,
        &[("m", b"old", true, true)],
    );
    assert_file_case(
        "pop (m) (a) file /h exch def h 1 setfileposition h (Z) writestring h fileposition h closefile",
        1,
        0.0,
        &[("m", b"abc", true, true)],
    );
    assert_file_case(
        "pop (ab) (r) file /h exch def h read h read h read",
        5,
        0.0,
        &[("ab", b"ab", true, false)],
    );
    assert_file_case(
        "pop (text) (r) file /h exch def h (012) readstring exch length exch h (0) readstring exch length exch",
        4,
        0.0,
        &[("text", b"ab\ncd", true, false)],
    );
    assert_file_case(
        "pop (sf) (r+) file /h exch def h 1 setfileposition save /s exch def h (Z) writestring h fileposition s restore h fileposition h status h (Q) writestring 0",
        4,
        0.0,
        &[("sf", b"abc", true, true)],
    );
    assert_file_case(
        "pop /buf (012) def (text) (r) file /h exch def h buf readstring pop pop buf 0 get",
        1,
        0.0,
        &[("text", b"xyz", true, false)],
    );
    assert_file_case(
        "pop (rl) (r) file /h exch def h (0123456789) readline exch length exch h (0123456789) readline exch length exch h (0123456789) readline exch length exch",
        6,
        0.0,
        &[("rl", b"hello\nworld\nlast", true, false)],
    );
    assert_file_case(
        "pop (hx) (r) file /h exch def h (01234567) readhexstring exch length exch h (0) readhexstring exch length exch",
        4,
        0.0,
        &[("hx", b"0A ff10 2 123G", true, false)],
    );
    assert_file_case(
        "pop (w) (w) file /h exch def h 65 write h (BC) writestring h (D) writehexstring h fileposition h closefile",
        1,
        0.0,
        &[("w", b"", true, true)],
    );
    assert_file_case(
        "pop (del) status /a exch def (missing) status /b exch def (del) (renamed) renamefile (del) status (renamed) status (renamed) deletefile (renamed) status",
        5,
        0.0,
        &[("del", b"x", true, true)],
    );
    assert_file_case(
        "pop currentfile (01) readstring exch length exch currentfile read",
        4,
        0.0,
        &[("%stdin", b"xy", true, false)],
    );
    assert_file_case(
        "pop (d) (r+) file /h exch def h (01) readstring pop pop h 1 setfileposition h (AB) writestring h fileposition h closefile",
        1,
        0.0,
        &[("d", b"1234", true, true)],
    );
    assert_file_case(
        "pop (d) (r+) file /h exch def h (hello) writestring 1",
        1,
        0.0,
        &[("d", b"", true, true)],
    );

    let (_, compiled) = compile_postscript_with_file_table("pop (x) (r) file", 1);
    let imports = wasm_imports(&compiled.bytes);
    assert_eq!(imports.len(), 8, "{imports:?}");
    assert_eq!(imports[7], HOST_FILE_OP_IMPORT);

    let tokens = parse_ps_program("pop (x) (r) file").expect("parse");
    let program = compile_program(&tokens);
    let type4 = CompileOptions::type4(MemoryMode::Owned).with_host_file_table();
    let compiled_type4 = compile_ir_with_compile_options(&program, 1, 1, type4)
        .expect("Type 4 file operator stays a safe no-op");
    assert_eq!(
        wasm_imports(&compiled_type4.bytes),
        ["sin", "cos", "ln", "log", "exp", "atan2", "pow"]
    );
}

#[test]
fn host_file_table_error_paths_return_bounded_status_codes() {
    let cases = [
        ("pop (%missing) (r) file", EVAL_ERROR_UNDEFINED),
        ("pop (%stdout) (r) file", EVAL_ERROR_INVALID_ACCESS),
        ("pop (ro) (rer) file", EVAL_ERROR_INVALID_ACCESS),
        ("pop 1 2 file", EVAL_ERROR_TYPE),
        (
            "pop (ro) (r) file /h exch def h (x) writestring",
            EVAL_ERROR_INVALID_ACCESS,
        ),
        (
            "pop (f) (r) file /h exch def h () readstring",
            EVAL_ERROR_RANGE,
        ),
        (
            "pop (f) (r) file /h exch def h -1 setfileposition",
            EVAL_ERROR_RANGE,
        ),
        (
            "pop (f) (r) file /h exch def h 999999999999 setfileposition",
            EVAL_ERROR_LIMIT,
        ),
        (
            "pop (f) (r) file /h exch def h closefile h read",
            EVAL_ERROR_INVALID_ACCESS,
        ),
        (
            "pop (f) (r) file /h exch def h read pop h 1 write",
            EVAL_ERROR_INVALID_ACCESS,
        ),
        ("pop (f) (r) file /h exch def h 999 close", EVAL_ERROR_TYPE),
        (
            "pop (f) (r) file /h exch def h (01) readline",
            EVAL_ERROR_RANGE,
        ),
        (
            "pop (f) (r) file /h exch def h () readhexstring",
            EVAL_ERROR_RANGE,
        ),
        ("pop 1 status", EVAL_ERROR_TYPE),
    ];
    for (source, expected) in cases {
        let (_, compiled) = compile_postscript_with_file_table(source, 1);
        let host = Rc::new(RefCell::new(compiled_view(&compiled)));
        host.borrow_mut()
            .file_table_mut()
            .define_file("ro", b"abc", true, false)
            .unwrap();
        host.borrow_mut()
            .file_table_mut()
            .define_file("f", b"abc\n", true, false)
            .unwrap();
        let context = ContextRegisters::default();
        let engine = wasmi::Engine::default();
        if let Err(error) = wasmi::Module::new(&engine, &compiled.bytes) {
            panic!("invalid wasm for {source}: {error}");
        }
        let (status, _, _) = run_hosted(&compiled, 1, 1, &[0.0], &host, Some(&context));
        if source == "pop (f) (r) file /h exch def h 999 close" {
            // `close` is an unknown operator, not a file-table error.
            assert_ne!(status, 0, "{source}");
            continue;
        }
        assert_eq!(status, expected, "status for {source}");
    }
}

#[test]
fn host_image_decode_option_handles_runtime_image_edges() {
    let expected = ImageSpec {
        width: 1,
        height: 1,
        components: 1,
        filter: ImageFilter::Raw,
        data: vec![3],
        alpha: None,
    };
    let decoder_spec = expected.clone();
    let checked_decoder: Arc<dyn Fn(&torcular_content::ps_vm::PsDict) -> Option<ImageSpec>> =
        Arc::new(move |dict| {
            match dict.get("DataSource") {
                Some(Value::String(bytes)) if bytes.borrow().as_slice() == b"host" => {}
                Some(Value::String(bytes)) if bytes.borrow().as_slice() == b"ab" => {}
                _ => return None,
            }
            match dict.get("Tag") {
                Some(Value::String(bytes)) if bytes.borrow().as_slice() == b"ok" => {}
                Some(_) => return None,
                None => {}
            }
            Some(decoder_spec.clone())
        });
    for source in [
        "<< /Width 1 /Height 1 /BitsPerComponent 3 /DataSource (host) /Tag (ok) >> image",
        "/w exch def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image",
    ] {
        let tokens = parse_ps_program(source).expect("parse edge image source");
        let program = compile_program(&tokens);
        let mut vm = Vm::<()>::default();
        vm.set_image_decoder(Arc::clone(&checked_decoder));
        vm.push(Value::Number(2.0));
        vm.push_compiled(program.clone());
        let outcome = vm.run().expect("run VM edge image source");
        assert!(matches!(
            outcome,
            RunOutcome::Completed | RunOutcome::PageBoundary
        ));
        let vm_command = vm
            .host_commands()
            .iter()
            .find(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
            .expect("VM edge ShowImage");
        let vm_id = vm_command.args[0] as u32;
        let vm_spec = vm.image_spec(vm_id).expect("VM edge spec").clone();

        let options = CompileOptions::type4(MemoryMode::Owned).with_host_image_decode();
        let compiled = compile_ir_with_compile_options(&program, 1, 1, options)
            .unwrap_or_else(|error| panic!("compile edge source {source}: {error}"));
        assert!(wasm_imports(&compiled.bytes).contains(&HOST_IMAGE_DECODE_IMPORT.to_string()));
        let host = Rc::new(RefCell::new(compiled_view(&compiled)));
        host.borrow_mut()
            .set_image_decoder(Arc::clone(&checked_decoder));
        let context = ContextRegisters::default();
        let (status, _, commands) = run_hosted(&compiled, 1, 1, &[2.0], &host, Some(&context));
        assert_eq!(status, 0, "edge source {source}");
        let jit_command = commands
            .iter()
            .find(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
            .expect("JIT edge ShowImage");
        let jit_id = jit_command.2[0] as u32;
        assert_eq!(
            host.borrow()
                .images()
                .iter()
                .find(|(id, _)| *id == jit_id)
                .map(|(_, spec)| spec),
            Some(&vm_spec),
            "edge spec {source}"
        );
        assert_eq!(
            jit_command.2[1..7]
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>(),
            vm_command.args[1..7]
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>()
        );
    }

    let choice =
        "[ << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> 5 ] exch get image";
    let tokens = parse_ps_program(choice).expect("parse choice image source");
    let program = compile_program(&tokens);
    let options = CompileOptions::postscript(MemoryMode::Owned).with_host_image_decode();
    let compiled = compile_ir_with_compile_options(&program, 1, 1, options)
        .expect("compile dynamic choice with host fallback");
    assert!(wasm_imports(&compiled.bytes).contains(&HOST_IMAGE_DECODE_IMPORT.to_string()));
    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    let context = ContextRegisters::default();
    let (status, _, commands) = run_hosted(&compiled, 1, 1, &[0.0], &host, Some(&context));
    assert_eq!(status, 0);
    assert_eq!(
        commands
            .iter()
            .filter(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
            .count(),
        1
    );
    let (status, _, commands) = run_hosted(&compiled, 1, 1, &[1.0], &host, Some(&context));
    assert_eq!(status, EVAL_ERROR_TYPE);
    assert_eq!(
        commands
            .iter()
            .filter(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
            .count(),
        0
    );
    let mut vm = Vm::<()>::default();
    vm.push(Value::Number(0.0));
    vm.push_compiled(program.clone());
    assert_eq!(
        vm.run().expect("run VM choice image"),
        RunOutcome::Completed
    );
    let mut vm_error = Vm::<()>::default();
    vm_error.push(Value::Number(1.0));
    vm_error.push_compiled(program);
    assert!(vm_error.run().is_err());
}

#[test]
fn host_image_protocol_error_maps_to_host_protocol_status() {
    let source = "/w exch def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image";
    let tokens = parse_ps_program(source).expect("parse runtime image source");
    let program = compile_program(&tokens);
    let options = CompileOptions::type4(MemoryMode::Owned).with_host_image_decode();
    let compiled =
        compile_ir_with_compile_options(&program, 1, 1, options).expect("compile runtime image");
    assert!(wasm_imports(&compiled.bytes).contains(&HOST_IMAGE_DECODE_IMPORT.to_string()));
    let decoder: Arc<dyn Fn(&torcular_content::ps_vm::PsDict) -> Option<ImageSpec>> =
        Arc::new(|_| {
            Some(ImageSpec {
                width: 1,
                height: 1,
                components: 1,
                filter: ImageFilter::Raw,
                data: vec![1],
                alpha: None,
            })
        });
    let host = Rc::new(RefCell::new(PsJitHost::new(
        compiled.images.clone(),
        Vec::new(),
    )));
    host.borrow_mut().set_image_decoder(decoder);
    let context = ContextRegisters::default();
    let (status, _, _) = run_hosted(&compiled, 1, 1, &[2.0], &host, Some(&context));
    assert_eq!(status, EVAL_ERROR_HOST_PROTOCOL);
}

#[test]
fn combined_image_and_file_host_imports_shift_helpers() {
    let source = "(f) (r) file /h exch def h (ab) readstring pop pop /w exch def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image";
    let tokens = parse_ps_program(source).expect("parse combined host source");
    let program = compile_program(&tokens);
    let options = CompileOptions::postscript(MemoryMode::Owned)
        .with_host_image_decode()
        .with_host_file_table();
    let compiled = compile_ir_with_compile_options(&program, 1, 1, options)
        .expect("compile combined host source");
    assert_eq!(
        wasm_imports(&compiled.bytes),
        [
            "sin",
            "cos",
            "ln",
            "log",
            "exp",
            "atan2",
            "pow",
            HOST_IMAGE_DECODE_IMPORT,
            HOST_FILE_OP_IMPORT,
        ]
    );
    let decoder: Arc<dyn Fn(&torcular_content::ps_vm::PsDict) -> Option<ImageSpec>> =
        Arc::new(|dict| {
            let width = match dict.get("Width") {
                Some(Value::Number(number)) => number as u32,
                _ => return None,
            };
            Some(ImageSpec {
                width,
                height: 1,
                components: 1,
                filter: ImageFilter::Raw,
                data: vec![9, 8],
                alpha: None,
            })
        });
    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    host.borrow_mut()
        .file_table_mut()
        .define_file("f", b"ab", true, false)
        .unwrap();
    host.borrow_mut().set_image_decoder(decoder);
    let context = ContextRegisters::default();
    let (status, _, commands) = run_hosted(&compiled, 1, 1, &[2.0], &host, Some(&context));
    assert_eq!(status, 0);
    let image = commands
        .iter()
        .find(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
        .expect("combined ShowImage");
    let id = image.2[0] as u32;
    assert_eq!(
        host.borrow()
            .images()
            .iter()
            .find(|(candidate, _)| *candidate == id)
            .map(|(_, spec)| spec.width),
        Some(2)
    );
    assert_eq!(
        host.borrow().file_table().file_contents("f"),
        Some(&b"ab"[..])
    );
}

fn width_decoder() -> Arc<dyn Fn(&torcular_content::ps_vm::PsDict) -> Option<ImageSpec>> {
    Arc::new(|dict| {
        let width = match dict.get("Width") {
            Some(Value::Number(number)) if number >= 1.0 => number as u32,
            _ => return None,
        };
        let data = match dict.get("DataSource") {
            Some(Value::String(bytes)) => bytes.borrow().clone(),
            _ => return None,
        };
        Some(ImageSpec {
            width,
            height: 1,
            components: 1,
            filter: ImageFilter::Raw,
            data,
            alpha: None,
        })
    })
}

#[test]
fn host_image_decoder_save_restore_matches_vm_and_import_abi() {
    let source = "/w exch def /d << /Width w /Height 1 /BitsPerComponent 8 /DataSource (abc) >> def save /s exch def d /Width 2 put d image /s load restore d image";
    let tokens = parse_ps_program(source).expect("parse save/restore image source");
    let program = compile_program(&tokens);
    let options = CompileOptions::postscript(MemoryMode::Owned).with_host_image_decode();
    let compiled = compile_ir_with_compile_options(&program, 1, 1, options)
        .expect("compile save/restore image source");
    assert_eq!(
        wasm_imports(&compiled.bytes),
        [
            "sin",
            "cos",
            "ln",
            "log",
            "exp",
            "atan2",
            "pow",
            HOST_IMAGE_DECODE_IMPORT,
        ]
    );
    assert_eq!(compiled.images.len(), 1);
    assert_eq!(compiled.images[0].1.width, 2);

    let decoder = width_decoder();
    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    host.borrow_mut().set_image_decoder(Arc::clone(&decoder));
    let context = ContextRegisters::default();
    let (status, _, jit_commands) = run_hosted(&compiled, 1, 1, &[3.0], &host, Some(&context));
    assert_eq!(status, 0);

    let mut vm = Vm::<()>::default();
    vm.set_image_decoder(decoder);
    vm.push(Value::Number(3.0));
    vm.push_compiled(program);
    assert!(matches!(
        vm.run().expect("run VM save/restore image source"),
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    let vm_commands = vm.host_commands().to_vec();
    let jit_images: Vec<_> = jit_commands
        .iter()
        .filter(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
        .map(|(_, _, args)| {
            (
                args[0] as u32,
                args[1..7]
                    .iter()
                    .map(|value| value.to_bits())
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let vm_images: Vec<_> = vm_commands
        .iter()
        .filter(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
        .map(|command| {
            (
                command.args[0] as u32,
                command.args[1..7]
                    .iter()
                    .map(|value| value.to_bits())
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(jit_images, vm_images);
    assert_eq!(
        jit_images.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        vec![1, 2]
    );
    for (index, (id, _)) in jit_images.iter().enumerate() {
        let jit_spec = host
            .borrow()
            .images()
            .iter()
            .find(|(candidate, _)| candidate == id)
            .map(|(_, spec)| spec.clone())
            .expect("JIT saved image spec");
        let vm_id = vm_images[index].0;
        assert_eq!(Some(&jit_spec), vm.image_spec(vm_id));
        assert_eq!(jit_spec.width, if index == 0 { 2 } else { 3 });
    }
}

#[test]
fn combined_host_imports_preserve_save_restore_file_and_image_state() {
    let source = "/w exch def (f) (r+) file /h exch def /d << /Width w /Height 1 /BitsPerComponent 8 /DataSource (abc) >> def h (XY) writestring save /s exch def h (ZZ) writestring d /Width 2 put d image /s load restore d image h fileposition";
    let tokens = parse_ps_program(source).expect("parse combined save/restore source");
    let program = compile_program(&tokens);
    let options = CompileOptions::postscript(MemoryMode::Owned)
        .with_host_image_decode()
        .with_host_file_table();
    let compiled = compile_ir_with_compile_options(&program, 1, 1, options)
        .expect("compile combined save/restore source");
    assert_eq!(
        wasm_imports(&compiled.bytes),
        [
            "sin",
            "cos",
            "ln",
            "log",
            "exp",
            "atan2",
            "pow",
            HOST_IMAGE_DECODE_IMPORT,
            HOST_FILE_OP_IMPORT,
        ]
    );
    let decoder = width_decoder();
    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    host.borrow_mut()
        .file_table_mut()
        .define_file("f", b"", true, true)
        .unwrap();
    host.borrow_mut().set_image_decoder(Arc::clone(&decoder));
    let context = ContextRegisters::default();
    let (status, jit_out, jit_commands) =
        run_hosted(&compiled, 1, 1, &[3.0], &host, Some(&context));
    assert_eq!(status, 0);
    assert_eq!(jit_out, vec![2.0]);

    let mut vm = Vm::<()>::default();
    vm.define_file("f", b"", true, true).unwrap();
    vm.set_image_decoder(decoder);
    vm.push(Value::Number(3.0));
    vm.push_compiled(program);
    assert!(matches!(
        vm.run().expect("run VM combined save/restore source"),
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    assert_eq!(
        host.borrow().file_table().file_contents("f"),
        vm.file_contents("f")
    );
    assert_eq!(
        host.borrow().file_table().file_contents("f"),
        Some(&b"XY"[..])
    );
    let vm_images: Vec<_> = vm
        .host_commands()
        .iter()
        .filter(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
        .collect();
    let jit_images: Vec<_> = jit_commands
        .iter()
        .filter(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
        .collect();
    assert_eq!(jit_images.len(), vm_images.len());
    for (jit, vm_command) in jit_images.iter().zip(vm_images.iter()) {
        assert_eq!(jit.2[0] as u32, vm_command.args[0] as u32);
        assert_eq!(
            jit.2[1..7]
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>(),
            vm_command.args[1..7]
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn combined_host_imports_shift_procedure_helpers() {
    let source = "(f) (r) file /h exch def /p { h read pop /w exch def << /Width w /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image } def /p load exec";
    let tokens = parse_ps_program(source).expect("parse combined helper source");
    let program = compile_program(&tokens);
    let options = CompileOptions::postscript(MemoryMode::Owned)
        .with_host_image_decode()
        .with_host_file_table();
    let compiled = compile_ir_with_compile_options(&program, 1, 1, options)
        .expect("compile combined helper source");
    assert_eq!(
        wasm_imports(&compiled.bytes),
        [
            "sin",
            "cos",
            "ln",
            "log",
            "exp",
            "atan2",
            "pow",
            HOST_IMAGE_DECODE_IMPORT,
            HOST_FILE_OP_IMPORT,
        ]
    );
    let decoder = width_decoder();
    let host = Rc::new(RefCell::new(compiled_view(&compiled)));
    host.borrow_mut()
        .file_table_mut()
        .define_file("f", b"a", true, false)
        .unwrap();
    host.borrow_mut().set_image_decoder(Arc::clone(&decoder));
    let context = ContextRegisters::default();
    let (status, _, jit_commands) = run_hosted(&compiled, 1, 1, &[0.0], &host, Some(&context));
    assert_eq!(status, 0);

    let mut vm = Vm::<()>::default();
    vm.define_file("f", b"a", true, false).unwrap();
    vm.set_image_decoder(decoder);
    vm.push(Value::Number(0.0));
    vm.push_compiled(program);
    assert!(matches!(
        vm.run().expect("run VM combined helper source"),
        RunOutcome::Completed | RunOutcome::PageBoundary
    ));
    let vm_commands = vm.host_commands();
    let jit_images: Vec<_> = jit_commands
        .iter()
        .filter(|(opcode, _, _)| *opcode == HostCommandOpcode::ShowImage as u16)
        .collect();
    let vm_images: Vec<_> = vm_commands
        .iter()
        .filter(|command| command.opcode == HostCommandOpcode::ShowImage as u16)
        .collect();
    assert_eq!(jit_images.len(), 1);
    assert_eq!(vm_images.len(), 1);
    let jit_id = jit_images[0].2[0] as u32;
    let jit_spec = host
        .borrow()
        .images()
        .iter()
        .find(|(id, _)| *id == jit_id)
        .map(|(_, spec)| spec.clone())
        .expect("helper imported image spec");
    assert_eq!(Some(&jit_spec), vm.image_spec(vm_images[0].args[0] as u32));
    assert_eq!(jit_spec.width, 97);
    assert_eq!(
        jit_images[0].2[1..7]
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>(),
        vm_images[0].args[1..7]
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>()
    );
}

#[test]
fn stack_polymorphic_image_branches_match_vm() {
    let dict_a = "<< /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >>";
    let dict_b = "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >>";
    let sources = [
        format!(
            "/idx exch def idx 0 gt {{ 1 2 }} if {dict_a} image"
        ),
        format!(
            "/idx exch def idx 0 gt {{ 1 2 }} if << /Width idx 0 gt {{ 1 }} {{ 2 }} ifelse /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image"
        ),
        format!(
            "/idx exch def idx 0 gt {{ 1 2 }} if /d {dict_a} def d image"
        ),
        format!(
            "/idx exch def idx 0 gt {{ /d {dict_b} def 1 2 }} {{ /d {dict_a} def }} ifelse d image"
        ),
        format!(
            "/idx exch def idx 0 gt {{ idx 2 gt {{ 1 2 3 }} {{ 4 5 }} ifelse }} if {dict_a} image"
        ),
        format!(
            "/idx exch def 9 9 idx 0 gt {{ 1 2 }} if pop pop {dict_a} image"
        ),
        format!(
            "/idx exch def idx 0 gt {{ 1 2 }} if clear {dict_a} image"
        ),
        format!(
            "/idx exch def /d {dict_a} def idx 0 gt {{ 1 2 }} if d /Width idx 0 gt {{ 2 }} {{ 1 }} ifelse put d image"
        ),
        format!(
            "/idx exch def idx 0 gt {{ 1 2 }} if [ {dict_a} {dict_b} ] idx 0 gt {{ 0 }} {{ 1 }} ifelse get image"
        ),
    ];
    for source in sources {
        for input in [0.0f32, 1.0] {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(&source, mode, input, None);
            }
        }
    }
}

#[test]
fn bounded_runtime_boolean_bitwise_and_modulo_image_fields_match_vm() {
    let sources = [
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent idx 0 gt 1 add /DataSource (ab) >> image",
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent idx 1 and 1 add /DataSource (ab) >> image",
        "/idx exch def << /Width idx 0 gt 1 add /Height 1 /BitsPerComponent 8 /DataSource (ab) >> image",
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) /ImageMatrix [idx 0 gt 1 add 0 0 1 3 4] >> image",
        "/idx exch def << /Width idx cvi 2 mod abs 1 add /Height 1 /BitsPerComponent 8 /DataSource (abcd) >> image",
        "/idx exch def << /Width idx cvi -2 mod abs 1 add /Height 1 /BitsPerComponent 8 /DataSource (abcd) >> image",
        "/idx exch def << /Width idx cvi 100 mod abs 1 add /Height 1 /BitsPerComponent 8 /DataSource (abcd) >> image",
        "/idx exch def << /Width idx cvi 128 mod abs 1 add /Height 1 /BitsPerComponent 8 /DataSource (abcd) >> image",
        "/idx exch def << /Width idx truncate 2 mod abs 1 add /Height 1 /BitsPerComponent 8 /DataSource (abcd) >> image",
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent idx 0 and 1 add /DataSource <00> >> image",
        "/idx exch def << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (ab) /ImageMatrix [idx cvi 4 mod 0 0 1 3 4] >> image",
    ];
    for source in sources {
        for input in [0.0f32, 1.0, -1.0, 2.0, -3.0, 1024.0, -1024.0, 1.0e9, -1.0e9] {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(source, mode, input, None);
            }
        }
    }
}

#[test]
fn nested_choice_containers_and_runtime_boolean_fields_match_vm() {
    let sources = [
        "/idx exch def << /a << /inner << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> >> /b << /inner << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> >> >> idx 0 gt { /b } { /a } ifelse get /inner get image",
        "/idx exch def /d idx 0 gt { << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> } { << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> } ifelse def d image",
        "/idx exch def /flags << /mask idx 0 gt >> def << /Width 8 /Height 1 /ImageMask flags /mask get /BitsPerComponent 1 /DataSource <80> >> image",
        "/idx exch def << /Width 8 /Height 1 /ImageMask idx 0 gt /BitsPerComponent 1 /DataSource <80> >> image",
    ];
    for source in sources {
        for input in [0.0f32, 1.0] {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                let tokens = parse_ps_program(&source).expect("parse nested image source");
                let program = compile_program(&tokens);
                compile_ir_for_mode_with_fonts(&program, 1, 1, MemoryMode::Owned, mode, &[])
                    .unwrap_or_else(|error| {
                        panic!("compile nested source {mode:?}: {error}\n{source}")
                    });
                let mut vm = match mode {
                    VmMode::PostScript => Vm::<()>::default(),
                    VmMode::Type4 => Vm::new_type4(),
                };
                vm.push(Value::Number(input));
                vm.push_compiled(program);
                match vm.run() {
                    Ok(RunOutcome::Completed | RunOutcome::PageBoundary) => {
                        assert_dynamic_image_stream_matches(&source, mode, input, None);
                    }
                    Ok(other) => panic!("unexpected VM outcome {other:?} for {source}"),
                    Err(_) => {}
                }
            }
        }
    }
}

#[test]
fn stack_polymorphic_shape_bounds_report_explicit_diagnostics() {
    let mut wide = String::from("/idx exch def ");
    for _ in 0..6 {
        wide.push_str("idx 0 gt { 1 } { 1 2 } ifelse ");
    }
    wide.push_str("<< /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image");
    for mode in [VmMode::Type4, VmMode::PostScript] {
        match compile_with_mode(&wide, 1, 1, MemoryMode::Owned, mode) {
            Err(Error::Unsupported(message)) => assert!(
                message.contains("stack-polymorphic")
                    && message.contains("bounded stack-shape width"),
                "unexpected width diagnostic in {mode:?}: {message}"
            ),
            other => panic!("expected width rejection in {mode:?}: {other:?}"),
        }
    }
    let pushes = "1 ".repeat(MAX_STACK_TEST_DEPTH + 2);
    let deep = format!("/idx exch def idx 0 gt {{ {pushes}}} if << /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >> image");
    for mode in [VmMode::Type4, VmMode::PostScript] {
        match compile_with_mode(&deep, 1, 1, MemoryMode::Owned, mode) {
            Err(Error::Unsupported(message)) => assert!(
                message.contains("stack-polymorphic")
                    && message.contains("bounded stack-shape depth"),
                "unexpected depth diagnostic in {mode:?}: {message}"
            ),
            other => panic!("expected depth rejection in {mode:?}: {other:?}"),
        }
    }
}

const MAX_STACK_TEST_DEPTH: usize = 512;

#[test]
fn stack_polymorphic_underflow_and_nested_branch_images_match_vm() {
    let dict_a = "<< /Width 1 /Height 1 /BitsPerComponent 8 /DataSource (x) >>";
    let dict_b = "<< /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >>";
    let type4_sources = [
        format!(
            "/idx exch def idx 0 gt {{ {dict_a} 1 2 }} if pop pop image"
        ),
        format!(
            "/idx exch def idx 0 gt {{ {dict_a} 1 2 }} {{ {dict_b} }} ifelse << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image"
        ),
    ];
    for source in type4_sources {
        for input in [0.0f32, 1.0] {
            assert_dynamic_image_stream_matches(&source, VmMode::Type4, input, None);
        }
    }
    let both_modes = [
        format!(
            "/idx exch def idx 0 gt {{ 1 2 {dict_a} image }} {{ {dict_b} image }} ifelse << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image"
        ),
        format!(
            "/idx exch def 9 9 idx 0 gt {{ 1 2 }} if 2 {{ pop }} repeat << /Width 2 /Height 1 /BitsPerComponent 8 /DataSource (xy) >> image"
        ),
    ];
    for source in both_modes {
        for input in [0.0f32, 1.0] {
            for mode in [VmMode::Type4, VmMode::PostScript] {
                assert_dynamic_image_stream_matches(&source, mode, input, None);
            }
        }
    }
}
