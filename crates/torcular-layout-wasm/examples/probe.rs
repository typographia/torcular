use std::time::Instant;
use torcular_layout_wasm::model::LayoutModel;
use torcular_layout_wasm::post::postprocess;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model_path = &args[1];
    let input_path = &args[2];
    let width: usize = args[3].parse().unwrap();
    let height: usize = args[4].parse().unwrap();
    let bytes = std::fs::read(model_path).unwrap();
    let t = Instant::now();
    let model = LayoutModel::load(bytes).unwrap();
    eprintln!("load {:?}", t.elapsed());
    let raw = std::fs::read(input_path).unwrap();
    let input: Vec<f32> = raw
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let t = Instant::now();
    let forward = model.forward_model_pub(&input);
    eprintln!("forward {:?}", t.elapsed());
    let t = Instant::now();
    let dets = postprocess(
        &forward.logits,
        &forward.pred_boxes,
        &forward.relative_order_logits,
        &forward.successor_order_logits,
        width,
        height,
        0.5,
    );
    eprintln!("post {:?} detections={}", t.elapsed(), dets.len());
    for (i, d) in dets.iter().enumerate() {
        let b = d.bbox();
        println!(
            "{} {} {:.4} [{:.1},{:.1},{:.1},{:.1}] rank {} corners {:.2?}",
            i, d.label, d.score, b[0], b[1], b[2], b[3], d.rank, d.corners
        );
    }
    println!("warp {:?}", forward.warp);
}
