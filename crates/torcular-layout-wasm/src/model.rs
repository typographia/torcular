use crate::quant::*;
use crate::simd::Vec8;

pub const MODEL_SIZE: usize = 800;
pub const NUM_QUERIES: usize = 300;
pub const NUM_CLASSES: usize = 25;
pub const D_MODEL: usize = 256;

pub const LABELS: [&str; NUM_CLASSES] = [
    "abstract",
    "algorithm",
    "aside_text",
    "chart",
    "content",
    "display_formula",
    "doc_title",
    "figure_title",
    "footer",
    "footer_image",
    "footnote",
    "formula_number",
    "header",
    "header_image",
    "image",
    "inline_formula",
    "number",
    "paragraph_title",
    "reference",
    "reference_content",
    "seal",
    "table",
    "text",
    "vertical_text",
    "vision_footnote",
];

struct SelfAttn {
    q: Linear,
    k: Linear,
    v: Linear,
    out: Linear,
}

struct Mlp {
    fc1: Linear,
    fc2: Linear,
}

impl Mlp {
    fn forward_webgl2(&self, input: &[f32], tokens: usize, act: i32) -> Option<Vec<f32>> {
        mlp_pair_gpu(&self.fc1, &self.fc2, input, tokens, act)
    }
}

fn mlp_pair_gpu(
    fc1: &Linear,
    fc2: &Linear,
    input: &[f32],
    tokens: usize,
    act: i32,
) -> Option<Vec<f32>> {
    #[cfg(target_arch = "wasm32")]
    {
        mlp_gpu(fc1, fc2, input, tokens, act)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (fc1, fc2, input, tokens, act);
        None
    }
}

struct EncoderBlock {
    attn: SelfAttn,
    norm1: LayerNorm,
    mlp: Mlp,
    norm2: LayerNorm,
}

struct BackboneLayer {
    conv1: Conv2d,
    conv2: Option<Conv2d>,
}

struct BackboneBlock {
    layers: Vec<BackboneLayer>,
    agg0: Conv2d,
    agg1: Conv2d,
    residual: bool,
}

struct BackboneStage {
    downsample: Option<Conv2d>,
    blocks: Vec<BackboneBlock>,
}

struct RepVggBlock {
    conv1: Conv2d,
    conv2: Conv2d,
}

struct CspBlock {
    conv1: Conv2d,
    conv2: Conv2d,
    bottlenecks: Vec<RepVggBlock>,
}

struct CrossAttn {
    sampling_offsets: Linear,
    attention_weights: Linear,
    value_proj: Linear,
    output_proj: Linear,
}

struct DecoderLayer {
    self_attn: SelfAttn,
    norm1: LayerNorm,
    encoder_attn: CrossAttn,
    norm2: LayerNorm,
    mlp: Mlp,
    norm3: LayerNorm,
}

struct OrderHead {
    proj: Linear,
    q_proj: Linear,
    k_proj: Linear,
    antisymmetric: bool,
}

struct DeformHead {
    bin_centers: Vec<f32>,
    conv0: Conv2d,
    conv2: Conv2d,
    conv4: Conv2d,
    conv6: Conv2d,
}

pub struct LayoutModel {
    stem1: Conv2d,
    stem2a: Conv2d,
    stem2b: Conv2d,
    stem3: Conv2d,
    stem4: Conv2d,
    backbone_stages: Vec<BackboneStage>,
    encoder_input_proj: Vec<Conv2d>,
    aifi: EncoderBlock,
    lateral_convs: Vec<Conv2d>,
    fpn_blocks: Vec<CspBlock>,
    downsample_convs: Vec<Conv2d>,
    pan_blocks: Vec<CspBlock>,
    decoder_input_proj: Vec<Conv2d>,
    deform_head: DeformHead,
    enc_output: Linear,
    enc_output_norm: LayerNorm,
    enc_score_head: Linear,
    enc_bbox_head: Vec<Linear>,
    decoder_layers: Vec<DecoderLayer>,
    query_pos_head: Vec<Linear>,
    bbox_embed: Vec<Vec<Linear>>,
    class_embed: Linear,
    successor: OrderHead,
    relative: OrderHead,
    s2r_weight: f32,
}

pub struct ModelForward {
    pub logits: Vec<f32>,
    pub pred_boxes: Vec<f32>,
    pub relative_order_logits: Vec<f32>,
    pub successor_order_logits: Vec<f32>,
    pub warp: [f32; 5],
}

impl LayoutModel {
    pub fn load(bytes: Vec<u8>) -> Result<Self, String> {
        let f = ModelFile::from_bytes(bytes)?;
        let stem1 = f.conv("backbone.stem1", (3, 3), 2, 1, 1, 1)?;
        let stem2a = f.conv("backbone.stem2a", (2, 2), 1, 0, 1, 1)?;
        let stem2b = f.conv("backbone.stem2b", (2, 2), 1, 0, 1, 1)?;
        let stem3 = f.conv("backbone.stem3", (3, 3), 2, 1, 1, 1)?;
        let stem4 = f.conv("backbone.stem4", (1, 1), 1, 0, 1, 1)?;
        let block_counts = [1usize, 1, 3, 1];
        let mut backbone_stages = Vec::with_capacity(4);
        for s in 0..4 {
            let downsample = if s >= 1 {
                let name = format!("backbone.stage{s}.downsample");
                let rows = f.quant(&format!("{name}.weight"))?.rows;
                Some(f.conv(&name, (3, 3), 2, 1, 1, rows)?)
            } else {
                None
            };
            let mut blocks = Vec::new();
            for b in 0..block_counts[s] {
                let mut layers = Vec::new();
                for l in 0..6 {
                    if s >= 2 {
                        let n1 = format!("backbone.stage{s}.block{b}.layer{l}.conv1");
                        let n2 = format!("backbone.stage{s}.block{b}.layer{l}.conv2");
                        let conv1 = f.conv(&n1, (1, 1), 1, 0, 1, 1)?;
                        let groups = f.quant(&format!("{n2}.weight"))?.rows;
                        let conv2 = f.conv(&n2, (5, 5), 1, 2, 1, groups)?;
                        layers.push(BackboneLayer {
                            conv1,
                            conv2: Some(conv2),
                        });
                    } else {
                        let n = format!("backbone.stage{s}.block{b}.layer{l}.conv");
                        layers.push(BackboneLayer {
                            conv1: f.conv(&n, (3, 3), 1, 1, 1, 1)?,
                            conv2: None,
                        });
                    }
                }
                let agg0 = f.conv(
                    &format!("backbone.stage{s}.block{b}.agg0"),
                    (1, 1),
                    1,
                    0,
                    1,
                    1,
                )?;
                let agg1 = f.conv(
                    &format!("backbone.stage{s}.block{b}.agg1"),
                    (1, 1),
                    1,
                    0,
                    1,
                    1,
                )?;
                blocks.push(BackboneBlock {
                    layers,
                    agg0,
                    agg1,
                    residual: b != 0,
                });
            }
            backbone_stages.push(BackboneStage { downsample, blocks });
        }
        let mut encoder_input_proj = Vec::new();
        for i in 0..3 {
            encoder_input_proj.push(f.conv(
                &format!("encoder_input_proj.{i}"),
                (1, 1),
                1,
                0,
                1,
                1,
            )?);
        }
        let aifi = EncoderBlock {
            attn: SelfAttn {
                q: f.linear("aifi.self_attn.q_proj")?,
                k: f.linear("aifi.self_attn.k_proj")?,
                v: f.linear("aifi.self_attn.v_proj")?,
                out: f.linear("aifi.self_attn.out_proj")?,
            },
            norm1: LayerNorm::from_file(&f, "aifi.self_attn_layer_norm", 1e-5)?,
            mlp: Mlp {
                fc1: f.linear("aifi.fc1")?,
                fc2: f.linear("aifi.fc2")?,
            },
            norm2: LayerNorm::from_file(&f, "aifi.final_layer_norm", 1e-5)?,
        };
        let mut lateral_convs = Vec::new();
        let mut downsample_convs = Vec::new();
        for i in 0..2 {
            lateral_convs.push(f.conv(&format!("lateral_convs.{i}"), (1, 1), 1, 0, 1, 1)?);
            downsample_convs.push(f.conv(&format!("downsample_convs.{i}"), (3, 3), 2, 1, 1, 1)?);
        }
        let mut fpn_blocks = Vec::new();
        let mut pan_blocks = Vec::new();
        for family in ["fpn_blocks", "pan_blocks"] {
            for i in 0..2 {
                let p = format!("{family}.{i}");
                let mut bottlenecks = Vec::new();
                for j in 0..3 {
                    bottlenecks.push(RepVggBlock {
                        conv1: f.conv(&format!("{p}.bottleneck{j}.conv1"), (3, 3), 1, 1, 1, 1)?,
                        conv2: f.conv(&format!("{p}.bottleneck{j}.conv2"), (1, 1), 1, 0, 1, 1)?,
                    });
                }
                let block = CspBlock {
                    conv1: f.conv(&format!("{p}.conv1"), (1, 1), 1, 0, 1, 1)?,
                    conv2: f.conv(&format!("{p}.conv2"), (1, 1), 1, 0, 1, 1)?,
                    bottlenecks,
                };
                if family == "fpn_blocks" {
                    fpn_blocks.push(block);
                } else {
                    pan_blocks.push(block);
                }
            }
        }
        let mut decoder_input_proj = Vec::new();
        for i in 0..3 {
            decoder_input_proj.push(f.conv(
                &format!("decoder_input_proj.{i}"),
                (1, 1),
                1,
                0,
                1,
                1,
            )?);
        }
        let mut deform_conv0 = f.conv("deform_head.conv0", (3, 3), 1, 1, 1, 1)?;
        let mut deform_conv2 = f.conv("deform_head.conv2", (3, 3), 1, 2, 2, 1)?;
        let mut deform_conv4 = f.conv("deform_head.conv4", (3, 3), 1, 4, 4, 1)?;
        let mut deform_conv6 = f.conv("deform_head.conv6", (1, 1), 1, 0, 1, 1)?;
        deform_conv0.allow_int8 = false;
        deform_conv2.allow_int8 = false;
        deform_conv4.allow_int8 = false;
        deform_conv6.allow_int8 = false;
        let deform_head = DeformHead {
            bin_centers: f.f32_vec("deform_head.bin_centers")?,
            conv0: deform_conv0,
            conv2: deform_conv2,
            conv4: deform_conv4,
            conv6: deform_conv6,
        };
        let enc_output = f.linear("enc_output.linear")?;
        let enc_output_norm = LayerNorm::from_file(&f, "enc_output.norm", 1e-5)?;
        let enc_score_head = f.linear("enc_score_head")?;
        let mut enc_bbox_head = Vec::new();
        for i in 0..3 {
            enc_bbox_head.push(f.linear(&format!("enc_bbox_head.{i}"))?);
        }
        let mut decoder_layers = Vec::new();
        for i in 0..6 {
            decoder_layers.push(DecoderLayer {
                self_attn: SelfAttn {
                    q: f.linear(&format!("decoder.{i}.self_attn.q_proj"))?,
                    k: f.linear(&format!("decoder.{i}.self_attn.k_proj"))?,
                    v: f.linear(&format!("decoder.{i}.self_attn.v_proj"))?,
                    out: f.linear(&format!("decoder.{i}.self_attn.out_proj"))?,
                },
                norm1: LayerNorm::from_file(
                    &f,
                    &format!("decoder.{i}.self_attn_layer_norm"),
                    1e-5,
                )?,
                encoder_attn: CrossAttn {
                    sampling_offsets: f
                        .linear(&format!("decoder.{i}.encoder_attn.sampling_offsets"))?,
                    attention_weights: f
                        .linear(&format!("decoder.{i}.encoder_attn.attention_weights"))?,
                    value_proj: f.linear(&format!("decoder.{i}.encoder_attn.value_proj"))?,
                    output_proj: f.linear(&format!("decoder.{i}.encoder_attn.output_proj"))?,
                },
                norm2: LayerNorm::from_file(
                    &f,
                    &format!("decoder.{i}.encoder_attn_layer_norm"),
                    1e-5,
                )?,
                mlp: Mlp {
                    fc1: f.linear(&format!("decoder.{i}.fc1"))?,
                    fc2: f.linear(&format!("decoder.{i}.fc2"))?,
                },
                norm3: LayerNorm::from_file(&f, &format!("decoder.{i}.final_layer_norm"), 1e-5)?,
            });
        }
        let mut query_pos_head = Vec::new();
        query_pos_head.push(f.linear("query_pos_head.0")?);
        query_pos_head.push(f.linear("query_pos_head.1")?);
        let mut bbox_embed = Vec::new();
        for d in 0..6 {
            let mut layers = Vec::new();
            for i in 0..3 {
                layers.push(f.linear(&format!("bbox_embed.{d}.{i}"))?);
            }
            bbox_embed.push(layers);
        }
        let class_embed = f.linear("class_embed")?;
        let successor = OrderHead {
            proj: f.linear("successor.proj")?,
            q_proj: f.linear("successor.q_proj")?,
            k_proj: f.linear("successor.k_proj")?,
            antisymmetric: false,
        };
        let relative = OrderHead {
            proj: f.linear("relative.proj")?,
            q_proj: f.linear("relative.q_proj")?,
            k_proj: f.linear("relative.k_proj")?,
            antisymmetric: true,
        };
        let s2r_weight = f.scalar("s2r_fusion.a")?;
        Ok(Self {
            stem1,
            stem2a,
            stem2b,
            stem3,
            stem4,
            backbone_stages,
            encoder_input_proj,
            aifi,
            lateral_convs,
            fpn_blocks,
            downsample_convs,
            pan_blocks,
            decoder_input_proj,
            deform_head,
            enc_output,
            enc_output_norm,
            enc_score_head,
            enc_bbox_head,
            decoder_layers,
            query_pos_head,
            bbox_embed,
            class_embed,
            successor,
            relative,
            s2r_weight,
        })
    }

    pub fn forward(&self, input: &[f32]) -> Vec<f32> {
        self.forward_model_sized(input, MODEL_SIZE).logits
    }

    pub fn forward_model_pub(&self, input: &[f32]) -> ModelForward {
        self.forward_model_sized(input, MODEL_SIZE)
    }

    pub fn forward_model_sized(&self, input: &[f32], input_size: usize) -> ModelForward {
        debug_assert_eq!(input.len(), 3 * input_size * input_size);
        let feature_maps = if let Some(fm) = self.backbone_chained(input, input_size) {
            fm
        } else {
            let hold_stems = matches!(
                self.backbone_stages.first(),
                Some(stage)
                    if stage.downsample.is_none()
                        && stage.blocks.len() == 1
                        && !stage.blocks[0].residual
                        && stage.blocks[0].layers.len() == 6
                        && stage.blocks[0].layers.iter().all(|layer| layer.conv2.is_none())
            );
            let (s4, mut channels, mut height, mut width, mut pending_input) =
                if let Some((out, handle)) = stems_gpu(
                    &self.stem1,
                    &self.stem2a,
                    &self.stem2b,
                    &self.stem3,
                    &self.stem4,
                    input,
                    input_size,
                    hold_stems,
                ) {
                    let h3 = input_size / 4;
                    (out, self.stem4.out_channels(), h3, h3, handle)
                } else {
                    let (s4, c, h, w) = stems_cpu(
                        &self.stem1,
                        &self.stem2a,
                        &self.stem2b,
                        &self.stem3,
                        &self.stem4,
                        input,
                        input_size,
                    );
                    (s4, c, h, w, 0)
                };
            let mut x = s4;
            let mut feature_maps: Vec<(Vec<f32>, usize, usize, usize, bool)> = Vec::new();
            let mut skip_downsample_stage: Option<usize> = None;
            let mut stage_feature_override: Option<(Vec<f32>, usize, usize, usize, bool)> = None;
            for (s, stage) in self.backbone_stages.iter().enumerate() {
                if let Some(downsample) = &stage.downsample {
                    if skip_downsample_stage == Some(s) {
                        skip_downsample_stage = None;
                    } else {
                        x = downsample.forward(&x, channels, height, width);
                        channels = downsample.out_channels();
                        let (nh, nw) = downsample.out_size(height, width);
                        height = nh;
                        width = nw;
                    }
                }
                let mut dw_chained = false;
                if stage.blocks.len() > 1
                    && stage
                        .blocks
                        .iter()
                        .all(|b| b.layers.len() == 6 && b.layers.iter().all(|l| l.conv2.is_some()))
                {
                    let mut refs = Vec::with_capacity(stage.blocks.len());
                    for block in &stage.blocks {
                        let l = &block.layers;
                        refs.push(DwBlockRef {
                            layers: [
                                (&l[0].conv1, l[0].conv2.as_ref().unwrap()),
                                (&l[1].conv1, l[1].conv2.as_ref().unwrap()),
                                (&l[2].conv1, l[2].conv2.as_ref().unwrap()),
                                (&l[3].conv1, l[3].conv2.as_ref().unwrap()),
                                (&l[4].conv1, l[4].conv2.as_ref().unwrap()),
                                (&l[5].conv1, l[5].conv2.as_ref().unwrap()),
                            ],
                            agg0: &block.agg0,
                            agg1: &block.agg1,
                            residual: block.residual,
                        });
                    }
                    let next_downsample = self
                        .backbone_stages
                        .get(s + 1)
                        .and_then(|st| st.downsample.as_ref());
                    if let Some(ds) = next_downsample {
                        let proj = if s >= 1 {
                            Some(&self.encoder_input_proj[s - 1])
                        } else {
                            None
                        };
                        if let Some((down, full, _)) = backbone_dw_chain_gpu(
                            &refs,
                            &x,
                            channels,
                            height,
                            width,
                            Some(ds),
                            s >= 1,
                            proj,
                            0,
                            false,
                        ) {
                            let fc = refs.last().unwrap().agg1.out_channels();
                            let fh = height;
                            let fw = width;
                            let (nh, nw) = ds.out_size(height, width);
                            x = down;
                            channels = fc;
                            height = nh;
                            width = nw;
                            skip_downsample_stage = Some(s + 1);
                            if s >= 1 {
                                let full_c = proj.map(|p| p.out_channels()).unwrap_or(fc);
                                stage_feature_override = Some((
                                    full.unwrap_or_default(),
                                    full_c,
                                    fh,
                                    fw,
                                    proj.is_some(),
                                ));
                            }
                            dw_chained = true;
                        }
                    } else if let Some((out, _, _)) = backbone_dw_chain_gpu(
                        &refs, &x, channels, height, width, None, false, None, 0, false,
                    ) {
                        x = out;
                        channels = refs.last().unwrap().agg1.out_channels();
                        dw_chained = true;
                    }
                }
                if !dw_chained {
                    for (bi, block) in stage.blocks.iter().enumerate() {
                        if !block.residual
                            && block.layers.len() == 6
                            && block.layers.iter().all(|layer| layer.conv2.is_none())
                        {
                            let layers = [
                                &block.layers[0].conv1,
                                &block.layers[1].conv1,
                                &block.layers[2].conv1,
                                &block.layers[3].conv1,
                                &block.layers[4].conv1,
                                &block.layers[5].conv1,
                            ];
                            let next_downsample = if stage.blocks.len() == 1 {
                                self.backbone_stages
                                    .get(s + 1)
                                    .and_then(|st| st.downsample.as_ref())
                            } else {
                                None
                            };
                            if let Some(ds) = next_downsample {
                                if s >= 1 {
                                    let proj = &self.encoder_input_proj[s - 1];
                                    if let Some((down, full, _)) = backbone_block_gpu_dual(
                                        &layers,
                                        &block.agg0,
                                        &block.agg1,
                                        &x,
                                        channels,
                                        height,
                                        width,
                                        ds,
                                        Some(proj),
                                        0,
                                        false,
                                    ) {
                                        let fc = block.agg1.out_channels();
                                        let fh = height;
                                        let fw = width;
                                        let (nh, nw) = ds.out_size(height, width);
                                        x = down;
                                        channels = fc;
                                        height = nh;
                                        width = nw;
                                        skip_downsample_stage = Some(s + 1);
                                        stage_feature_override =
                                            Some((full, proj.out_channels(), fh, fw, true));
                                        continue;
                                    }
                                } else if let Some((out, _)) = backbone_block_gpu(
                                    &layers,
                                    &block.agg0,
                                    &block.agg1,
                                    &x,
                                    channels,
                                    height,
                                    width,
                                    Some(ds),
                                    pending_input,
                                    false,
                                ) {
                                    if pending_input > 0 {
                                        unpin_encoder_matrix(pending_input);
                                        pending_input = 0;
                                    }
                                    x = out;
                                    channels = block.agg1.out_channels();
                                    let (nh, nw) = ds.out_size(height, width);
                                    height = nh;
                                    width = nw;
                                    skip_downsample_stage = Some(s + 1);
                                    continue;
                                }
                            }
                            if pending_input > 0 {
                                unpin_encoder_matrix(pending_input);
                                pending_input = 0;
                                let (s4, c, h, w) = stems_cpu(
                                    &self.stem1,
                                    &self.stem2a,
                                    &self.stem2b,
                                    &self.stem3,
                                    &self.stem4,
                                    input,
                                    input_size,
                                );
                                x = s4;
                                channels = c;
                                height = h;
                                width = w;
                            }
                            if let Some((out, _)) = backbone_block_gpu(
                                &layers,
                                &block.agg0,
                                &block.agg1,
                                &x,
                                channels,
                                height,
                                width,
                                None,
                                0,
                                false,
                            ) {
                                x = out;
                                channels = block.agg1.out_channels();
                                continue;
                            }
                        }
                        {
                            if let [l0, l1, l2, l3, l4, l5] = &block.layers[..] {
                                if let (
                                    Some(d0),
                                    Some(d1),
                                    Some(d2),
                                    Some(d3),
                                    Some(d4),
                                    Some(d5),
                                ) = (
                                    &l0.conv2, &l1.conv2, &l2.conv2, &l3.conv2, &l4.conv2,
                                    &l5.conv2,
                                ) {
                                    let layers = [
                                        (&l0.conv1, d0),
                                        (&l1.conv1, d1),
                                        (&l2.conv1, d2),
                                        (&l3.conv1, d3),
                                        (&l4.conv1, d4),
                                        (&l5.conv1, d5),
                                    ];
                                    let proj = if s >= 1
                                        && bi + 1 == stage.blocks.len()
                                        && s + 1 == self.backbone_stages.len()
                                    {
                                        Some(&self.encoder_input_proj[s - 1])
                                    } else {
                                        None
                                    };
                                    if let Some(out) = backbone_dw_block_gpu(
                                        &layers,
                                        &block.agg0,
                                        &block.agg1,
                                        &x,
                                        channels,
                                        height,
                                        width,
                                        block.residual,
                                        proj,
                                        0,
                                    ) {
                                        if let Some(p) = proj {
                                            stage_feature_override =
                                                Some((out, p.out_channels(), height, width, true));
                                        } else {
                                            x = out;
                                            channels = block.agg1.out_channels();
                                        }
                                        continue;
                                    }
                                }
                            }
                        }
                        let mut segments = vec![x];
                        for layer in &block.layers {
                            let out = {
                                let src = segments.last().unwrap().as_slice();
                                if let Some(conv2) = &layer.conv2 {
                                    let (out1, c1, _, _) =
                                        conv_no_act(&layer.conv1, src, channels, height, width);
                                    let (out2, c2, _, _) =
                                        conv_relu(conv2, &out1, c1, height, width);
                                    channels = c2;
                                    out2
                                } else {
                                    let (out, cout, _, _) =
                                        conv_relu(&layer.conv1, src, channels, height, width);
                                    channels = cout;
                                    out
                                }
                            };
                            segments.push(out);
                        }
                        let seg_channels: Vec<usize> = segments
                            .iter()
                            .map(|s| s.len() / (height * width))
                            .collect();
                        let seg_refs: Vec<&[f32]> = segments.iter().map(|s| s.as_slice()).collect();
                        let concatenated = concat_channels(&seg_refs, &seg_channels, height, width);
                        let total_channels: usize = seg_channels.iter().sum();
                        let (mut a1, c1) = match conv1x1_pair_relu(
                            &block.agg0,
                            &block.agg1,
                            &concatenated,
                            total_channels,
                            height,
                            width,
                        ) {
                            Some(out) => (out, block.agg1.out_channels()),
                            None => {
                                let (a0, c0, _, _) = conv_relu(
                                    &block.agg0,
                                    &concatenated,
                                    total_channels,
                                    height,
                                    width,
                                );
                                let (a1, c1, _, _) = conv_relu(&block.agg1, &a0, c0, height, width);
                                (a1, c1)
                            }
                        };
                        if block.residual {
                            add_assign(&mut a1, &segments[0]);
                        }
                        x = a1;
                        channels = c1;
                    }
                }
                if s >= 1 {
                    if let Some((full, fc, fh, fw, projected)) = stage_feature_override.take() {
                        feature_maps.push((full, fc, fh, fw, projected));
                    } else {
                        feature_maps.push((x.clone(), channels, height, width, false));
                    }
                }
            }
            feature_maps
        };
        debug_assert_eq!(feature_maps.len(), 3);

        let mut maps: Vec<(Vec<f32>, usize, usize, usize)> = Vec::new();
        for (i, (feature, fc, fh, fw, projected)) in feature_maps.iter().enumerate() {
            if *projected {
                maps.push((feature.clone(), *fc, *fh, *fw));
            } else {
                let in_c = self.encoder_input_proj[i].in_channels();
                let out = self.encoder_input_proj[i].forward(feature, in_c, *fh, *fw);
                let c = self.encoder_input_proj[i].out_channels();
                maps.push((out, c, *fh, *fw));
            }
        }
        let (aifi_map, ac, ah, aw) = maps[2].clone();
        let tokens = flat_nchw_to_tokens(&aifi_map, ac, ah, aw);
        let tokens = self.aifi.forward(tokens, ah * aw, ac, ah, aw);
        maps[2].0 = flat_tokens_to_nchw(&tokens, ac, ah, aw);

        let mut pre_projected: [Option<(Vec<f32>, usize, usize, usize)>; 3] = [None, None, None];
        let mut first_down: Option<(Vec<f32>, usize, usize, usize)> = None;
        let mut fpn: Vec<(Vec<f32>, usize, usize, usize)> = vec![maps[2].clone()];
        let mut raw_prev_handle = 0i32;
        let mut lateral_handles: [i32; 2] = [0, 0];
        for idx in 0..2 {
            let backbone_idx = 1 - idx;
            let (top_data0, tc, th, tw) = fpn.last().unwrap().clone();
            let mut top_data = top_data0;
            let mut lateral_handle = 0i32;
            let mut lateral_opt: Option<Vec<f32>> = None;
            if idx == 1 && raw_prev_handle > 0 {
                if let Some(handle) =
                    conv_silu_hold_only(&self.lateral_convs[idx], &[], tc, th, tw, raw_prev_handle)
                {
                    lateral_opt = Some(Vec::new());
                    lateral_handle = handle;
                    unpin_encoder_matrix(raw_prev_handle);
                    raw_prev_handle = 0;
                } else {
                    let raw_c = self.lateral_convs[idx].in_channels();
                    let recovered = read_pinned_gpu(raw_prev_handle, raw_c * th * tw);
                    unpin_encoder_matrix(raw_prev_handle);
                    raw_prev_handle = 0;
                    top_data = match recovered {
                        Some(raw) => raw,
                        None => {
                            let (lat0, c0, h0, w0) = fpn[0].clone();
                            let up0 = upsample_nearest2x(&lat0, c0, h0, w0);
                            let (back0, bc0, _, _) = &maps[1];
                            self.fpn_blocks[0].forward_parts(&up0, c0, back0, *bc0, h0 * 2, w0 * 2)
                        }
                    };
                }
            }
            if lateral_opt.is_none() {
                if let Some(handle) =
                    conv_silu_hold_only(&self.lateral_convs[idx], &top_data, tc, th, tw, 0)
                {
                    lateral_opt = Some(Vec::new());
                    lateral_handle = handle;
                }
            }
            let (lateral, lc, lh, lw) = match lateral_opt {
                Some(lat) => (lat, self.lateral_convs[idx].out_channels(), th, tw),
                None => conv_silu(&self.lateral_convs[idx], &top_data, tc, th, tw),
            };
            fpn.last_mut().unwrap().0 = lateral.clone();
            let up_h = lh * 2;
            let up_w = lw * 2;
            let mut up_handle = 0i32;
            let mut up_opt: Option<Vec<f32>> = None;
            if lateral_handle > 0 {
                lateral_handles[idx] = lateral_handle;
                up_handle = upsample2x_gpu(lateral_handle, lc, lh, lw).unwrap_or(0);
            }
            if up_handle == 0 {
                let lat_cpu = lateral_cpu_fallback(&lateral, lateral_handles[idx], lc, lh, lw);
                up_opt = Some(upsample_nearest2x(&lat_cpu, lc, lh, lw));
            }
            let (back_data, bc, bh, bw) = &maps[backbone_idx];
            if (*bh, *bw) != (up_h, up_w) {
                panic!("unexpected layout feature shape {bh}x{bw} vs {up_h}x{up_w}");
            }
            let mut block_out: Option<Vec<f32>> = None;
            let mut held_raw = false;
            if idx == 0 {
                let mut held = 0i32;
                if up_handle > 0 {
                    if let Some(h) = self.fpn_blocks[0]
                        .forward_parts_hold_a(up_handle, lc, back_data, *bc, up_h, up_w)
                    {
                        held = h;
                    }
                    unpin_encoder_matrix(up_handle);
                }
                if held > 0 {
                    raw_prev_handle = held;
                    held_raw = true;
                    block_out = Some(Vec::new());
                } else {
                    let up_cpu = match up_opt.take() {
                        Some(v) => v,
                        None => {
                            let lat_cpu =
                                lateral_cpu_fallback(&lateral, lateral_handles[idx], lc, lh, lw);
                            upsample_nearest2x(&lat_cpu, lc, lh, lw)
                        }
                    };
                    block_out = Some(
                        self.fpn_blocks[0].forward_parts(&up_cpu, lc, back_data, *bc, up_h, up_w),
                    );
                }
            } else {
                let proj = &self.decoder_input_proj[0];
                let raw_c = proj.in_channels();
                let mut fused_hold: Option<(Vec<f32>, i32)> = None;
                if up_handle > 0 {
                    fused_hold = self.fpn_blocks[1]
                        .forward_parts_proj_hold_a(up_handle, lc, back_data, *bc, up_h, up_w, proj);
                    unpin_encoder_matrix(up_handle);
                }
                if let Some((proj_out, handle)) = fused_hold {
                    if let Some(down) =
                        conv_silu_handle(&self.downsample_convs[0], handle, raw_c, up_h, up_w)
                    {
                        unpin_encoder_matrix(handle);
                        pre_projected[0] = Some((proj_out, proj.out_channels(), up_h, up_w));
                        first_down = Some(down);
                        held_raw = true;
                        block_out = Some(Vec::new());
                    } else {
                        unpin_encoder_matrix(handle);
                        let up_cpu = {
                            let lat_cpu =
                                lateral_cpu_fallback(&lateral, lateral_handles[idx], lc, lh, lw);
                            upsample_nearest2x(&lat_cpu, lc, lh, lw)
                        };
                        let raw = self.fpn_blocks[1]
                            .forward_parts(&up_cpu, lc, back_data, *bc, up_h, up_w);
                        first_down = Some(conv_silu(
                            &self.downsample_convs[0],
                            &raw,
                            raw_c,
                            up_h,
                            up_w,
                        ));
                        pre_projected[0] = Some((proj_out, proj.out_channels(), up_h, up_w));
                        block_out = Some(raw);
                    }
                } else {
                    let up_cpu = match up_opt.take() {
                        Some(v) => v,
                        None => {
                            let lat_cpu =
                                lateral_cpu_fallback(&lateral, lateral_handles[idx], lc, lh, lw);
                            upsample_nearest2x(&lat_cpu, lc, lh, lw)
                        }
                    };
                    if let Some((proj_out, handle)) = self.fpn_blocks[1]
                        .forward_parts_proj_hold(&up_cpu, lc, back_data, *bc, up_h, up_w, proj)
                    {
                        if let Some(down) =
                            conv_silu_handle(&self.downsample_convs[0], handle, raw_c, up_h, up_w)
                        {
                            unpin_encoder_matrix(handle);
                            pre_projected[0] = Some((proj_out, proj.out_channels(), up_h, up_w));
                            first_down = Some(down);
                            held_raw = true;
                            block_out = Some(Vec::new());
                        } else {
                            unpin_encoder_matrix(handle);
                            let raw = self.fpn_blocks[1]
                                .forward_parts(&up_cpu, lc, back_data, *bc, up_h, up_w);
                            first_down = Some(conv_silu(
                                &self.downsample_convs[0],
                                &raw,
                                raw_c,
                                up_h,
                                up_w,
                            ));
                            pre_projected[0] = Some((proj_out, proj.out_channels(), up_h, up_w));
                            block_out = Some(raw);
                        }
                    } else if let Some((proj_out, raw_out)) = self.fpn_blocks[1]
                        .forward_parts_proj(&up_cpu, lc, back_data, *bc, up_h, up_w, proj, true)
                    {
                        if let Some(raw) = raw_out {
                            pre_projected[0] = Some((proj_out, proj.out_channels(), up_h, up_w));
                            block_out = Some(raw);
                        }
                    }
                }
            }
            let block_out = match block_out {
                Some(raw) => raw,
                None => {
                    let up_cpu = match up_opt.take() {
                        Some(v) => v,
                        None => {
                            let lat_cpu =
                                lateral_cpu_fallback(&lateral, lateral_handles[idx], lc, lh, lw);
                            upsample_nearest2x(&lat_cpu, lc, lh, lw)
                        }
                    };
                    self.fpn_blocks[idx].forward_parts(&up_cpu, lc, back_data, *bc, up_h, up_w)
                }
            };
            let out_c = if held_raw {
                self.fpn_blocks[idx].conv2.out_channels()
            } else {
                block_out.len() / (up_h * up_w)
            };
            fpn.push((block_out, out_c, up_h, up_w));
        }
        if raw_prev_handle > 0 {
            unpin_encoder_matrix(raw_prev_handle);
        }
        fpn.reverse();

        let mut pan: Vec<(Vec<f32>, usize, usize, usize)> = vec![fpn[0].clone()];
        let mut second_down: Option<(Vec<f32>, usize, usize, usize)> = None;
        for idx in 0..2 {
            let (top_data, tc, th, tw) = pan.last().unwrap().clone();
            let (down, dc, dh, dw) = if idx == 0 {
                match first_down.take() {
                    Some(precomputed) => precomputed,
                    None => conv_silu(&self.downsample_convs[0], &top_data, tc, th, tw),
                }
            } else {
                match second_down.take() {
                    Some(precomputed) => precomputed,
                    None => conv_silu(&self.downsample_convs[idx], &top_data, tc, th, tw),
                }
            };
            let (fpn_data0, fc, fh, fw) = &fpn[idx + 1];
            if (dh, dw) != (*fh, *fw) {
                panic!("unexpected pan feature shape {dh}x{dw} vs {fh}x{fw}");
            }
            let proj_idx = idx + 1;
            let proj = &self.decoder_input_proj[proj_idx];
            let keep_raw = idx == 0;
            let mut block_out: Option<Vec<f32>> = None;
            let b_handle = if idx == 0 {
                lateral_handles[1]
            } else {
                lateral_handles[0]
            };
            if idx == 0 {
                lateral_handles[1] = 0;
            } else {
                lateral_handles[0] = 0;
            }
            let mut fpn_cpu: Option<Vec<f32>> = None;
            if b_handle > 0 {
                if keep_raw {
                    if let Some((proj_out, raw_out, handle)) = self.pan_blocks[idx]
                        .forward_parts_proj_hold_raw_b(&down, dc, b_handle, *fc, dh, dw, proj)
                    {
                        let raw_c = proj.in_channels();
                        if let Some(down2) =
                            conv_silu_handle(&self.downsample_convs[1], handle, raw_c, dh, dw)
                        {
                            second_down = Some(down2);
                        }
                        unpin_encoder_matrix(handle);
                        pre_projected[proj_idx] = Some((proj_out, proj.out_channels(), dh, dw));
                        block_out = Some(raw_out);
                    } else {
                        fpn_cpu = read_pinned_gpu(b_handle, fc * fh * fw);
                    }
                } else if let Some((proj_out, raw_opt)) = self.pan_blocks[idx]
                    .forward_parts_proj_b(&down, dc, b_handle, *fc, dh, dw, proj, keep_raw)
                {
                    pre_projected[proj_idx] = Some((proj_out, proj.out_channels(), dh, dw));
                    block_out = Some(raw_opt.unwrap_or_default());
                } else {
                    fpn_cpu = read_pinned_gpu(b_handle, fc * fh * fw);
                }
                unpin_encoder_matrix(b_handle);
            }
            let fpn_data: &[f32] = if let Some(cpu) = fpn_cpu.as_ref() {
                cpu
            } else {
                fpn_data0
            };
            if block_out.is_none() && keep_raw {
                if let Some((proj_out, raw_out, handle)) = self.pan_blocks[idx]
                    .forward_parts_proj_hold_raw(&down, dc, fpn_data, *fc, dh, dw, proj)
                {
                    let raw_c = proj.in_channels();
                    if let Some(down2) =
                        conv_silu_handle(&self.downsample_convs[1], handle, raw_c, dh, dw)
                    {
                        second_down = Some(down2);
                    }
                    unpin_encoder_matrix(handle);
                    pre_projected[proj_idx] = Some((proj_out, proj.out_channels(), dh, dw));
                    block_out = Some(raw_out);
                }
            }
            if block_out.is_none() {
                let fused = self.pan_blocks[idx]
                    .forward_parts_proj(&down, dc, fpn_data, *fc, dh, dw, proj, keep_raw);
                block_out = Some(if let Some((proj_out, raw_opt)) = fused {
                    if !keep_raw || raw_opt.is_some() {
                        pre_projected[proj_idx] = Some((proj_out, proj.out_channels(), dh, dw));
                        raw_opt.unwrap_or_default()
                    } else {
                        self.pan_blocks[idx].forward_parts(&down, dc, fpn_data, *fc, dh, dw)
                    }
                } else {
                    self.pan_blocks[idx].forward_parts(&down, dc, fpn_data, *fc, dh, dw)
                });
            }
            let block_out = block_out.unwrap_or_default();
            let out_c = if block_out.is_empty() {
                proj.out_channels()
            } else {
                block_out.len() / (dh * dw)
            };
            pan.push((block_out, out_c, dh, dw));
        }
        for handle in lateral_handles {
            if handle > 0 {
                unpin_encoder_matrix(handle);
            }
        }
        let deform_input = pan[1].clone();
        let mut source_maps = Vec::new();
        for i in 0..3 {
            if let Some(slot) = pre_projected[i].take() {
                source_maps.push(slot);
            } else {
                let (data, c, fh, fw) = &pan[i];
                let out = self.decoder_input_proj[i].forward(data, *c, *fh, *fw);
                source_maps.push((out, self.decoder_input_proj[i].out_channels(), *fh, *fw));
            }
        }
        let shapes: Vec<(usize, usize)> = source_maps
            .iter()
            .map(|(_, _, fh, fw)| (*fh, *fw))
            .collect();
        let mut starts = Vec::with_capacity(3);
        let mut seq_len = 0usize;
        for (fh, fw) in &shapes {
            starts.push(seq_len);
            seq_len += fh * fw;
        }
        let mut encoder_states = uninit_f32(seq_len * D_MODEL);
        let mut token_start = 0usize;
        for (data, c, fh, fw) in &source_maps {
            let h = *fh;
            let w = *fw;
            debug_assert_eq!(*c, D_MODEL);
            let plane = h * w;
            let src = data.as_ptr();
            unsafe {
                let dst = encoder_states.as_mut_ptr().add(token_start * D_MODEL);
                let mut t0 = 0usize;
                while t0 < plane {
                    let tlen = (plane - t0).min(16);
                    let mut ch0 = 0usize;
                    while ch0 < D_MODEL {
                        let mut tt = 0usize;
                        while tt < tlen {
                            let t = t0 + tt;
                            let s0 = src.add(ch0 * plane + t);
                            let d0 = dst.add(t * D_MODEL + ch0);
                            *d0 = *s0;
                            *d0.add(1) = *s0.add(plane);
                            *d0.add(2) = *s0.add(2 * plane);
                            *d0.add(3) = *s0.add(3 * plane);
                            *d0.add(4) = *s0.add(4 * plane);
                            *d0.add(5) = *s0.add(5 * plane);
                            *d0.add(6) = *s0.add(6 * plane);
                            *d0.add(7) = *s0.add(7 * plane);
                            tt += 1;
                        }
                        ch0 += 8;
                    }
                    t0 += tlen;
                }
            }
            token_start += plane;
        }
        debug_assert_eq!(token_start, seq_len);
        let valid = generate_valid(&shapes);
        let token_groups = (seq_len + 3) / 4;
        let mut valid_mask = vec![0.0f32; token_groups * 4];
        for (token, &ok) in valid.iter().enumerate() {
            if ok {
                valid_mask[token] = 1.0;
            }
        }
        let mut states_handle = 0i32;
        let (topk, target) = if let Some((scores, norm_handle, handle)) = encoder_head_gpu(
            &encoder_states,
            &valid_mask,
            seq_len,
            D_MODEL,
            &self.enc_output,
            &self.enc_output_norm,
            &self.enc_score_head,
        ) {
            let topk = topk_indices(&scores, NUM_QUERIES);
            let gathered = gather_rows_gpu(norm_handle, &topk, D_MODEL);
            unpin_encoder_matrix(norm_handle);
            if let Some(target) = gathered {
                states_handle = handle;
                (topk, target)
            } else {
                unpin_encoder_matrix(handle);
                let mut memory = encoder_states.clone();
                for (token, ok) in valid.iter().enumerate() {
                    if !ok {
                        let base = token * D_MODEL;
                        for v in &mut memory[base..base + D_MODEL] {
                            *v = 0.0;
                        }
                    }
                }
                let mut om = self.enc_output.forward(&memory, seq_len);
                self.enc_output_norm.forward_inplace(&mut om, seq_len);
                let mut target = Vec::with_capacity(NUM_QUERIES * D_MODEL);
                for &index in &topk {
                    target.extend_from_slice(&om[index * D_MODEL..(index + 1) * D_MODEL]);
                }
                (topk, target)
            }
        } else {
            let mut memory = encoder_states.clone();
            for (token, ok) in valid.iter().enumerate() {
                if !ok {
                    let base = token * D_MODEL;
                    for v in &mut memory[base..base + D_MODEL] {
                        *v = 0.0;
                    }
                }
            }
            let mut om = self.enc_output.forward(&memory, seq_len);
            self.enc_output_norm.forward_inplace(&mut om, seq_len);
            let enc_scores = self.enc_score_head.forward(&om, seq_len);
            let mut token_scores = vec![f32::NEG_INFINITY; seq_len];
            for t in 0..seq_len {
                let mut best = f32::NEG_INFINITY;
                for c in 0..NUM_CLASSES {
                    let v = enc_scores[t * NUM_CLASSES + c];
                    if v > best {
                        best = v;
                    }
                }
                token_scores[t] = best;
            }
            let topk = topk_indices(&token_scores, NUM_QUERIES);
            let mut target = Vec::with_capacity(NUM_QUERIES * D_MODEL);
            for &index in &topk {
                target.extend_from_slice(&om[index * D_MODEL..(index + 1) * D_MODEL]);
            }
            (topk, target)
        };
        let bbox_input = target.clone();
        let h1 = mlp_pair_gpu(
            &self.enc_bbox_head[0],
            &self.enc_bbox_head[1],
            &bbox_input,
            NUM_QUERIES,
            1,
        )
        .map(relu_vec)
        .unwrap_or_else(|| {
            let h0 = self.enc_bbox_head[0].forward(&bbox_input, NUM_QUERIES);
            let h0 = relu_vec(h0);
            let h1 = self.enc_bbox_head[1].forward(&h0, NUM_QUERIES);
            relu_vec(h1)
        });
        let delta = self.enc_bbox_head[2].forward(&h1, NUM_QUERIES);
        let mut reference_points = vec![0.0f32; NUM_QUERIES * 10];
        for (k, &index) in topk.iter().enumerate() {
            let anchor = anchor_at(&shapes, index);
            for d in 0..10 {
                reference_points[k * 10 + d] = delta[k * 10 + d] + anchor[d];
            }
        }
        let (logits, pred_boxes, relative_order_logits, successor_order_logits) = self.decoder(
            target,
            &encoder_states,
            &reference_points,
            &shapes,
            &starts,
            states_handle,
        );
        let warp = self.deform_head.forward(
            &deform_input.0,
            deform_input.1,
            deform_input.2,
            deform_input.3,
        );
        ModelForward {
            logits,
            pred_boxes,
            relative_order_logits,
            successor_order_logits,
            warp,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn backbone_chained(
        &self,
        input: &[f32],
        input_size: usize,
    ) -> Option<Vec<(Vec<f32>, usize, usize, usize, bool)>> {
        if self.backbone_stages.len() != 4 {
            return None;
        }
        let s0 = &self.backbone_stages[0];
        let s1 = &self.backbone_stages[1];
        let s2 = &self.backbone_stages[2];
        let s3 = &self.backbone_stages[3];
        if s0.downsample.is_some()
            || s0.blocks.len() != 1
            || s1.blocks.len() != 1
            || s2.blocks.len() != 3
            || s3.blocks.len() != 1
        {
            return None;
        }
        let s0b = &s0.blocks[0];
        let s1b = &s1.blocks[0];
        if s0b.residual
            || s0b.layers.len() != 6
            || !s0b.layers.iter().all(|l| l.conv2.is_none())
            || s1b.residual
            || s1b.layers.len() != 6
            || !s1b.layers.iter().all(|l| l.conv2.is_none())
        {
            return None;
        }
        for stage in [s2, s3] {
            for block in &stage.blocks {
                if block.layers.len() != 6 || !block.layers.iter().all(|l| l.conv2.is_some()) {
                    return None;
                }
            }
        }
        let d01 = s1.downsample.as_ref()?;
        let d12 = s2.downsample.as_ref()?;
        let d23 = s3.downsample.as_ref()?;
        let mut pending = 0i32;
        let result = (|| -> Option<Vec<(Vec<f32>, usize, usize, usize, bool)>> {
            let (_, h) = stems_gpu(
                &self.stem1,
                &self.stem2a,
                &self.stem2b,
                &self.stem3,
                &self.stem4,
                input,
                input_size,
                true,
            )?;
            if h <= 0 {
                return None;
            }
            pending = h;
            let mut channels = self.stem4.out_channels();
            let mut height = input_size / 4;
            let mut width = height;
            let s0_layers: Vec<&Conv2d> = s0b.layers.iter().map(|l| &l.conv1).collect();
            let (_down, h0) = backbone_block_gpu(
                &s0_layers,
                &s0b.agg0,
                &s0b.agg1,
                &[],
                channels,
                height,
                width,
                Some(d01),
                pending,
                true,
            )?;
            unpin_encoder_matrix(pending);
            pending = 0;
            if h0 <= 0 {
                return None;
            }
            pending = h0;
            channels = s0b.agg1.out_channels();
            let (nh, nw) = d01.out_size(height, width);
            height = nh;
            width = nw;
            let s1_layers: Vec<&Conv2d> = s1b.layers.iter().map(|l| &l.conv1).collect();
            let proj0 = &self.encoder_input_proj[0];
            let fh1 = height;
            let fw1 = width;
            let (_down1, full1, h1) = backbone_block_gpu_dual(
                &s1_layers,
                &s1b.agg0,
                &s1b.agg1,
                &[],
                channels,
                height,
                width,
                d12,
                Some(proj0),
                pending,
                true,
            )?;
            unpin_encoder_matrix(pending);
            pending = 0;
            if h1 <= 0 || full1.len() != proj0.out_channels().saturating_mul(fh1 * fw1) {
                return None;
            }
            pending = h1;
            channels = s1b.agg1.out_channels();
            let (nh, nw) = d12.out_size(height, width);
            height = nh;
            width = nw;
            let mut feature_maps: Vec<(Vec<f32>, usize, usize, usize, bool)> =
                Vec::with_capacity(3);
            feature_maps.push((full1, proj0.out_channels(), fh1, fw1, true));
            let mut refs2 = Vec::with_capacity(3);
            for block in &s2.blocks {
                let l = &block.layers;
                refs2.push(DwBlockRef {
                    layers: [
                        (&l[0].conv1, l[0].conv2.as_ref()?),
                        (&l[1].conv1, l[1].conv2.as_ref()?),
                        (&l[2].conv1, l[2].conv2.as_ref()?),
                        (&l[3].conv1, l[3].conv2.as_ref()?),
                        (&l[4].conv1, l[4].conv2.as_ref()?),
                        (&l[5].conv1, l[5].conv2.as_ref()?),
                    ],
                    agg0: &block.agg0,
                    agg1: &block.agg1,
                    residual: block.residual,
                });
            }
            let proj1 = &self.encoder_input_proj[1];
            let fh2 = height;
            let fw2 = width;
            let (_down2, full2, h2) = backbone_dw_chain_gpu(
                &refs2,
                &[],
                channels,
                height,
                width,
                Some(d23),
                true,
                Some(proj1),
                pending,
                true,
            )?;
            unpin_encoder_matrix(pending);
            pending = 0;
            let full2 = full2?;
            if h2 <= 0 || full2.len() != proj1.out_channels().saturating_mul(fh2 * fw2) {
                return None;
            }
            pending = h2;
            channels = refs2.last().unwrap().agg1.out_channels();
            let (nh, nw) = d23.out_size(height, width);
            height = nh;
            width = nw;
            feature_maps.push((full2, proj1.out_channels(), fh2, fw2, true));
            let b3 = &s3.blocks[0];
            let l3 = &b3.layers;
            let layers3 = [
                (&l3[0].conv1, l3[0].conv2.as_ref()?),
                (&l3[1].conv1, l3[1].conv2.as_ref()?),
                (&l3[2].conv1, l3[2].conv2.as_ref()?),
                (&l3[3].conv1, l3[3].conv2.as_ref()?),
                (&l3[4].conv1, l3[4].conv2.as_ref()?),
                (&l3[5].conv1, l3[5].conv2.as_ref()?),
            ];
            let proj2 = &self.encoder_input_proj[2];
            let fh3 = height;
            let fw3 = width;
            let out3 = backbone_dw_block_gpu(
                &layers3,
                &b3.agg0,
                &b3.agg1,
                &[],
                channels,
                height,
                width,
                b3.residual,
                Some(proj2),
                pending,
            )?;
            unpin_encoder_matrix(pending);
            pending = 0;
            if out3.len() != proj2.out_channels().saturating_mul(fh3 * fw3) {
                return None;
            }
            feature_maps.push((out3, proj2.out_channels(), fh3, fw3, true));
            Some(feature_maps)
        })();
        if result.is_none() && pending > 0 {
            unpin_encoder_matrix(pending);
        }
        result
    }
}

impl EncoderBlock {
    fn forward(
        &self,
        hidden: Vec<f32>,
        seq: usize,
        dim: usize,
        height: usize,
        width: usize,
    ) -> Vec<f32> {
        let pos = sinusoidal_position_embedding(height, width, dim);
        let qk_input = add_vecs(&hidden, &pos);
        let out = match self_attention_gpu(
            &self.attn.q,
            &self.attn.k,
            &self.attn.v,
            &self.attn.out,
            &qk_input,
            &hidden,
            seq,
            dim,
        ) {
            Some(out) => out,
            None => {
                let q = self.attn.q.forward(&qk_input, seq);
                let k = self.attn.k.forward(&qk_input, seq);
                let v = self.attn.v.forward(&hidden, seq);
                let ctx = multihead_attention(&q, &k, &v, seq, seq, dim, 8);
                self.attn.out.forward(&ctx, seq)
            }
        };
        let mut hidden = add_vecs(&hidden, &out);
        self.norm1.forward_inplace(&mut hidden, seq);
        #[cfg(target_arch = "wasm32")]
        let fc2 = self.mlp.forward_webgl2(&hidden, seq, 2).unwrap_or_else(|| {
            let fc1 = self.mlp.fc1.forward(&hidden, seq);
            let act = gelu_vec(fc1);
            self.mlp.fc2.forward(&act, seq)
        });
        #[cfg(not(target_arch = "wasm32"))]
        let fc2 = {
            let fc1 = self.mlp.fc1.forward(&hidden, seq);
            let act = gelu_vec(fc1);
            self.mlp.fc2.forward(&act, seq)
        };
        let mut act = add_vecs(&hidden, &fc2);
        self.norm2.forward_inplace(&mut act, seq);
        act
    }
}

impl CspBlock {
    fn forward_parts(
        &self,
        a: &[f32],
        ca: usize,
        b: &[f32],
        cb: usize,
        h: usize,
        w: usize,
    ) -> Vec<f32> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            if let Some(out) =
                csp_block_gpu(&self.conv1, &self.conv2, &pairs, &[(a, ca), (b, cb)], h, w)
            {
                return out;
            }
        }
        let fused = concat_channels(&[a, b], &[ca, cb], h, w);
        self.forward(&fused, ca + cb, h, w)
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_parts_proj(
        &self,
        a: &[f32],
        ca: usize,
        b: &[f32],
        cb: usize,
        h: usize,
        w: usize,
        proj: &Conv2d,
        keep_raw: bool,
    ) -> Option<(Vec<f32>, Option<Vec<f32>>)> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            return csp_block_proj_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(a, ca), (b, cb)],
                h,
                w,
                proj,
                keep_raw,
            );
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_parts_hold_a(
        &self,
        a_handle: i32,
        ca: usize,
        b: &[f32],
        cb: usize,
        h: usize,
        w: usize,
    ) -> Option<i32> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            return csp_block_hold_a_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(&[], ca), (b, cb)],
                h,
                w,
                a_handle,
            );
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_parts_proj_hold_raw_b(
        &self,
        a: &[f32],
        ca: usize,
        b_handle: i32,
        cb: usize,
        h: usize,
        w: usize,
        proj: &Conv2d,
    ) -> Option<(Vec<f32>, Vec<f32>, i32)> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            return csp_block_proj_hold_raw_b_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(a, ca), (&[], cb)],
                h,
                w,
                proj,
                b_handle,
            );
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_parts_proj_b(
        &self,
        a: &[f32],
        ca: usize,
        b_handle: i32,
        cb: usize,
        h: usize,
        w: usize,
        proj: &Conv2d,
        keep_raw: bool,
    ) -> Option<(Vec<f32>, Option<Vec<f32>>)> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            return csp_block_proj_b_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(a, ca), (&[], cb)],
                h,
                w,
                proj,
                keep_raw,
                b_handle,
            );
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_parts_proj_hold_a(
        &self,
        a_handle: i32,
        ca: usize,
        b: &[f32],
        cb: usize,
        h: usize,
        w: usize,
        proj: &Conv2d,
    ) -> Option<(Vec<f32>, i32)> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            return csp_block_proj_hold_a_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(&[], ca), (b, cb)],
                h,
                w,
                proj,
                a_handle,
            );
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_parts_proj_hold_raw(
        &self,
        a: &[f32],
        ca: usize,
        b: &[f32],
        cb: usize,
        h: usize,
        w: usize,
        proj: &Conv2d,
    ) -> Option<(Vec<f32>, Vec<f32>, i32)> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            return csp_block_proj_hold_raw_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(a, ca), (b, cb)],
                h,
                w,
                proj,
            );
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_parts_proj_hold(
        &self,
        a: &[f32],
        ca: usize,
        b: &[f32],
        cb: usize,
        h: usize,
        w: usize,
        proj: &Conv2d,
    ) -> Option<(Vec<f32>, i32)> {
        if self.bottlenecks.len() == 3 && (h * w) % 4 == 0 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            return csp_block_proj_hold_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(a, ca), (b, cb)],
                h,
                w,
                proj,
            );
        }
        None
    }

    fn forward(&self, input: &[f32], in_channels: usize, h: usize, w: usize) -> Vec<f32> {
        if self.bottlenecks.len() == 3 {
            let pairs = [
                (&self.bottlenecks[0].conv1, &self.bottlenecks[0].conv2),
                (&self.bottlenecks[1].conv1, &self.bottlenecks[1].conv2),
                (&self.bottlenecks[2].conv1, &self.bottlenecks[2].conv2),
            ];
            if let Some(out) = csp_block_gpu(
                &self.conv1,
                &self.conv2,
                &pairs,
                &[(input, in_channels)],
                h,
                w,
            ) {
                return out;
            }
        }
        let (mut x1, c1, _, _) = conv_silu(&self.conv1, input, in_channels, h, w);
        for block in &self.bottlenecks {
            if let Some(sum) = bottleneck_sum_silu(&block.conv1, &block.conv2, &x1, c1, h, w) {
                x1 = sum;
                continue;
            }
            let (a, _, _, _) = conv_no_act(&block.conv1, &x1, c1, h, w);
            let (b, _, _, _) = conv_no_act(&block.conv2, &x1, c1, h, w);
            let mut sum = a;
            add_assign(&mut sum, &b);
            silu_inplace(&mut sum);
            x1 = sum;
        }
        let (mut x2, _, _, _) = conv_silu(&self.conv2, input, in_channels, h, w);
        add_assign(&mut x2, &x1);
        x2
    }
}

impl DeformHead {
    fn forward(&self, features: &[f32], channels: usize, h: usize, w: usize) -> [f32; 5] {
        let mut input = uninit_f32((channels + 2) * h * w);
        input[..channels * h * w].copy_from_slice(features);
        for y in 0..h {
            let gy = if h > 1 {
                -1.0 + 2.0 * y as f32 / (h - 1) as f32
            } else {
                0.0
            };
            for x in 0..w {
                let gx = if w > 1 {
                    -1.0 + 2.0 * x as f32 / (w - 1) as f32
                } else {
                    0.0
                };
                input[channels * h * w + y * w + x] = gx;
                input[(channels + 1) * h * w + y * w + x] = gy;
            }
        }
        let (a, _, _, _) = conv_relu(&self.conv0, &input, channels + 2, h, w);
        let (b, _, _, _) = conv_relu(&self.conv2, &a, self.conv2.in_channels(), h, w);
        let (c, _, _, _) = conv_relu(&self.conv4, &b, self.conv4.in_channels(), h, w);
        let out = self.conv6.forward(&c, self.conv6.in_channels(), h, w);
        let out_c = self.conv6.out_channels();
        let spatial = h * w;
        let mut max = f32::NEG_INFINITY;
        for i in 0..spatial {
            let v = out[i];
            if v > max {
                max = v;
            }
        }
        let mut sum = 0.0f32;
        let mut attn = vec![0.0f32; spatial];
        for i in 0..spatial {
            let e = libm::expf(out[i] - max);
            attn[i] = e;
            sum += e;
        }
        for v in attn.iter_mut() {
            *v /= sum;
        }
        let mut pooled = vec![0.0f32; out_c - 1];
        for ch in 1..out_c {
            let mut acc = 0.0f32;
            for i in 0..spatial {
                acc += attn[i] * out[ch * spatial + i];
            }
            pooled[ch - 1] = acc;
        }
        let mut quadrants = pooled[0..4].to_vec();
        softmax_row(&mut quadrants);
        let quadrant = quadrants
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .map(|x| x.0)
            .unwrap_or(0) as f32;
        let roll = 90.0 * quadrant + 45.0 * pooled[4];
        let roll = (roll + 180.0).rem_euclid(360.0) - 180.0;
        let conf = quadrants.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let shear = 45.0 * pooled[5];
        let mut kx_logits = pooled[6..47].to_vec();
        let mut ky_logits = pooled[47..88].to_vec();
        softmax_row(&mut kx_logits);
        softmax_row(&mut ky_logits);
        let mut kx = 0.0f32;
        let mut ky = 0.0f32;
        for i in 0..41 {
            kx += kx_logits[i] * self.bin_centers[i];
            ky += ky_logits[i] * self.bin_centers[i];
        }
        [roll, conf, shear, kx, ky]
    }
}

impl LayoutModel {
    fn decoder(
        &self,
        target: Vec<f32>,
        encoder_states: &[f32],
        init_reference_points: &[f32],
        shapes: &[(usize, usize)],
        starts: &[usize],
        pinned_handle: i32,
    ) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
        let mut hidden = target;
        let mut reference: Vec<f32> = init_reference_points.iter().map(|&v| sigmoid(v)).collect();
        let seq_len = encoder_states.len() / D_MODEL;
        let value_handle = if pinned_handle > 0 {
            pinned_handle
        } else if encoder_states.len() == seq_len * D_MODEL && seq_len > 0 {
            pin_encoder_matrix(encoder_states, seq_len, D_MODEL)
        } else {
            0
        };
        for (idx, layer) in self.decoder_layers.iter().enumerate() {
            #[cfg(target_arch = "wasm32")]
            let fused_qp = mlp_gpu(
                &self.query_pos_head[0],
                &self.query_pos_head[1],
                &reference,
                NUM_QUERIES,
                1,
            );
            #[cfg(not(target_arch = "wasm32"))]
            let fused_qp: Option<Vec<f32>> = None;
            let query_pos = fused_qp.unwrap_or_else(|| {
                let qp1 = self.query_pos_head[0].forward(&reference, NUM_QUERIES);
                let qp1 = relu_vec(qp1);
                self.query_pos_head[1].forward(&qp1, NUM_QUERIES)
            });

            let qk_input = add_vecs(&hidden, &query_pos);
            let self_out = match self_attention_gpu(
                &layer.self_attn.q,
                &layer.self_attn.k,
                &layer.self_attn.v,
                &layer.self_attn.out,
                &qk_input,
                &hidden,
                NUM_QUERIES,
                D_MODEL,
            ) {
                Some(out) => out,
                None => {
                    let q = layer.self_attn.q.forward(&qk_input, NUM_QUERIES);
                    let k = layer.self_attn.k.forward(&qk_input, NUM_QUERIES);
                    let v = layer.self_attn.v.forward(&hidden, NUM_QUERIES);
                    let ctx = multihead_attention(&q, &k, &v, NUM_QUERIES, NUM_QUERIES, D_MODEL, 8);
                    layer.self_attn.out.forward(&ctx, NUM_QUERIES)
                }
            };
            hidden = add_vecs(&hidden, &self_out);
            layer.norm1.forward_inplace(&mut hidden, NUM_QUERIES);

            let rects = quad_to_rect(&reference);
            let cross_out = layer.encoder_attn.forward(
                &hidden,
                &query_pos,
                &rects,
                encoder_states,
                shapes,
                starts,
                value_handle,
            );
            hidden = add_vecs(&hidden, &cross_out);
            layer.norm2.forward_inplace(&mut hidden, NUM_QUERIES);

            let fc2 = layer
                .mlp
                .forward_webgl2(&hidden, NUM_QUERIES, 1)
                .unwrap_or_else(|| {
                    let fc1 = layer.mlp.fc1.forward(&hidden, NUM_QUERIES);
                    let act = relu_vec(fc1);
                    layer.mlp.fc2.forward(&act, NUM_QUERIES)
                });
            hidden = add_vecs(&hidden, &fc2);
            layer.norm3.forward_inplace(&mut hidden, NUM_QUERIES);

            let bbox_h1 = mlp_pair_gpu(
                &self.bbox_embed[idx][0],
                &self.bbox_embed[idx][1],
                &hidden,
                NUM_QUERIES,
                1,
            )
            .map(relu_vec)
            .unwrap_or_else(|| {
                let h0 = self.bbox_embed[idx][0].forward(&hidden, NUM_QUERIES);
                let h0 = relu_vec(h0);
                let h1 = self.bbox_embed[idx][1].forward(&h0, NUM_QUERIES);
                relu_vec(h1)
            });
            let delta = self.bbox_embed[idx][2].forward(&bbox_h1, NUM_QUERIES);
            let inv = inverse_sigmoid(&reference);
            for i in 0..NUM_QUERIES * 10 {
                reference[i] = sigmoid(delta[i] + inv[i]);
            }
        }
        unpin_encoder_matrix(value_handle);
        let logits = self.class_embed.forward(&hidden, NUM_QUERIES);
        let (successor_logits, relative_raw) = linear_pair_gpu(
            &self.successor.proj,
            &self.relative.proj,
            &hidden,
            NUM_QUERIES,
        )
        .map(|(ps, pr)| {
            (
                self.successor.forward_projected(&ps),
                self.relative.forward_projected(&pr),
            )
        })
        .unwrap_or_else(|| {
            (
                self.successor.forward(&hidden),
                self.relative.forward(&hidden),
            )
        });
        let relative_logits = s2r_fusion(&relative_raw, &successor_logits, self.s2r_weight);
        (logits, reference, relative_logits, successor_logits)
    }
}

impl CrossAttn {
    fn forward(
        &self,
        hidden: &[f32],
        query_pos: &[f32],
        rects: &[f32],
        encoder_states: &[f32],
        shapes: &[(usize, usize)],
        starts: &[usize],
        value_handle: i32,
    ) -> Vec<f32> {
        let hidden_attn = add_vecs(hidden, query_pos);
        let (offsets, weights_raw) = linear_pair_gpu(
            &self.sampling_offsets,
            &self.attention_weights,
            &hidden_attn,
            NUM_QUERIES,
        )
        .unwrap_or_else(|| {
            (
                self.sampling_offsets.forward(&hidden_attn, NUM_QUERIES),
                self.attention_weights.forward(&hidden_attn, NUM_QUERIES),
            )
        });
        let mut weights = weights_raw;
        for q in 0..NUM_QUERIES {
            for h in 0..8 {
                let start = q * 96 + h * 12;
                softmax_row(&mut weights[start..start + 12]);
            }
        }
        if let Some(out) = sample_value_proj_gpu(
            value_handle,
            &offsets,
            &weights,
            rects,
            &self.value_proj,
            &self.output_proj,
            shapes,
            starts,
            NUM_QUERIES,
            D_MODEL,
        ) {
            return out;
        }
        let seq_len: usize = shapes.iter().map(|(h, w)| h * w).sum();
        let values = self.value_proj.forward_quantized(encoder_states, seq_len);
        let mut context = vec![0.0f32; NUM_QUERIES * D_MODEL];
        let mut acc = [0.0f32; 32];
        for q in 0..NUM_QUERIES {
            let cx = rects[q * 4];
            let cy = rects[q * 4 + 1];
            let rw = rects[q * 4 + 2];
            let rh = rects[q * 4 + 3];
            for h in 0..8 {
                acc.fill(0.0);
                for level in 0..3 {
                    let (mh, mw) = shapes[level];
                    let start = starts[level];
                    for p in 0..4 {
                        let idx = q * 8 + h;
                        let w_idx = idx * 12 + level * 4 + p;
                        let w = weights[w_idx];
                        let o_idx = idx * 24 + (level * 4 + p) * 2;
                        let x_norm = cx + offsets[o_idx] * rw / 8.0;
                        let y_norm = cy + offsets[o_idx + 1] * rh / 8.0;
                        sample_add(&values, start, mh, mw, x_norm, y_norm, h, w, &mut acc);
                    }
                }
                for d in 0..32 {
                    context[q * D_MODEL + h * 32 + d] = acc[d];
                }
            }
        }
        self.output_proj.forward(&context, NUM_QUERIES)
    }
}

impl OrderHead {
    fn forward(&self, hidden: &[f32]) -> Vec<f32> {
        let projected = self.proj.forward(hidden, NUM_QUERIES);
        self.forward_projected(&projected)
    }

    fn forward_projected(&self, projected: &[f32]) -> Vec<f32> {
        let (q, k) = linear_pair_gpu(&self.q_proj, &self.k_proj, projected, NUM_QUERIES)
            .unwrap_or_else(|| {
                (
                    self.q_proj.forward(projected, NUM_QUERIES),
                    self.k_proj.forward(projected, NUM_QUERIES),
                )
            });
        let dim = self.q_proj.out_features();
        let scale = 1.0 / libm::sqrtf(dim as f32);
        let n = NUM_QUERIES;
        let mut kt = vec![0.0f32; dim * n];
        for j in 0..n {
            let krow = &k[j * dim..(j + 1) * dim];
            for d in 0..dim {
                kt[d * n + j] = krow[d];
            }
        }
        let mut logits = vec![0.0f32; n * n];
        let scale_v = Vec8::splat(scale);
        let zero_v = Vec8::splat(0.0);
        let mut j = 0usize;
        while j + 8 <= n {
            for i in 0..n {
                let qrow = &q[i * dim..(i + 1) * dim];
                let qp = qrow.as_ptr();
                let mut acc = zero_v;
                for d in 0..dim {
                    acc = unsafe { acc.scaled_add_ptr(qp.add(d), Vec8::load(&kt, d * n + j)) };
                }
                zero_v.mul_add(acc, scale_v).store(&mut logits, i * n + j);
            }
            j += 8;
        }
        while j < n {
            for i in 0..n {
                let mut dot = 0.0f32;
                for d in 0..dim {
                    dot += q[i * dim + d] * kt[d * n + j];
                }
                logits[i * n + j] = dot * scale;
            }
            j += 1;
        }
        if self.antisymmetric {
            let mut out = vec![0.0f32; NUM_QUERIES * NUM_QUERIES];
            for i in 0..NUM_QUERIES {
                for j in 0..NUM_QUERIES {
                    out[i * NUM_QUERIES + j] =
                        logits[i * NUM_QUERIES + j] - logits[j * NUM_QUERIES + i];
                }
            }
            out
        } else {
            for i in 0..NUM_QUERIES {
                logits[i * NUM_QUERIES + i] -= 1.0e4;
            }
            logits
        }
    }
}

fn s2r_fusion(relative: &[f32], successor: &[f32], weight: f32) -> Vec<f32> {
    let n = NUM_QUERIES;
    let mut adjacency = vec![0.0f32; n * n];
    for i in 0..n {
        let mut row_sum = 0.0f32;
        for j in 0..n {
            let value = if i == j {
                0.0
            } else {
                sigmoid(successor[i * n + j])
            };
            adjacency[i * n + j] = value;
            row_sum += value;
        }
        let denom = if row_sum > 1.0 { row_sum } else { 1.0 };
        for j in 0..n {
            adjacency[i * n + j] /= denom;
        }
    }
    let closure = if let Some(computed) = s2r_closure_gpu(&adjacency, n) {
        computed
    } else {
        let mut closure = adjacency.clone();
        let mut power = adjacency.clone();
        for _ in 0..2 {
            let next = matmul(&adjacency, n, n, &power, n);
            power = next.iter().map(|v| v * 0.5).collect();
            for i in 0..n * n {
                closure[i] += power[i];
            }
        }
        closure
    };
    let mut out = vec![0.0f32; n * n];
    for i in 0..n {
        for j in 0..n {
            out[i * n + j] =
                weight * (closure[i * n + j] - closure[j * n + i]) + relative[i * n + j];
        }
    }
    out
}

fn quad_to_rect(quad: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0f32; NUM_QUERIES * 4];
    for q in 0..NUM_QUERIES {
        let base = q * 10;
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for corner in 0..4 {
            let ox = quad[base + 2 + corner * 2] - 0.5;
            let oy = quad[base + 3 + corner * 2] - 0.5;
            if ox < min_x {
                min_x = ox;
            }
            if ox > max_x {
                max_x = ox;
            }
            if oy < min_y {
                min_y = oy;
            }
            if oy > max_y {
                max_y = oy;
            }
        }
        out[q * 4] = quad[base];
        out[q * 4 + 1] = quad[base + 1];
        out[q * 4 + 2] = max_x - min_x;
        out[q * 4 + 3] = max_y - min_y;
    }
    out
}

fn inverse_sigmoid(x: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0f32; x.len()];
    for (slot, &value) in out.iter_mut().zip(x.iter()) {
        let v = value.clamp(0.0, 1.0);
        let x1 = v.clamp(1e-5, 1.0);
        let x2 = (1.0 - v).clamp(1e-5, 1.0);
        *slot = libm::logf(x1 / x2);
    }
    out
}

fn sample_add(
    values: &[f32],
    start_token: usize,
    mh: usize,
    mw: usize,
    x_norm: f32,
    y_norm: f32,
    head: usize,
    weight: f32,
    acc: &mut [f32; 32],
) {
    let fx = x_norm * mw as f32 - 0.5;
    let fy = y_norm * mh as f32 - 0.5;
    let x0 = libm::floorf(fx) as i32;
    let y0 = libm::floorf(fy) as i32;
    let dx = fx - x0 as f32;
    let dy = fy - y0 as f32;
    let corners = [
        (x0, y0, (1.0 - dx) * (1.0 - dy)),
        (x0 + 1, y0, dx * (1.0 - dy)),
        (x0, y0 + 1, (1.0 - dx) * dy),
        (x0 + 1, y0 + 1, dx * dy),
    ];
    let mut a0 = Vec8::load(acc, 0);
    let mut a1 = Vec8::load(acc, 8);
    let mut a2 = Vec8::load(acc, 16);
    let mut a3 = Vec8::load(acc, 24);
    for (px, py, coeff) in corners {
        if px < 0 || py < 0 || px as usize >= mw || py as usize >= mh {
            continue;
        }
        let token = start_token + py as usize * mw + px as usize;
        let base = token * D_MODEL + head * 32;
        let scale = weight * coeff;
        if scale == 0.0 {
            continue;
        }
        a0 = a0.scaled_add(scale, Vec8::load(values, base));
        a1 = a1.scaled_add(scale, Vec8::load(values, base + 8));
        a2 = a2.scaled_add(scale, Vec8::load(values, base + 16));
        a3 = a3.scaled_add(scale, Vec8::load(values, base + 24));
    }
    a0.store(acc, 0);
    a1.store(acc, 8);
    a2.store(acc, 16);
    a3.store(acc, 24);
}

fn anchor_ok(raw: &[f32; 10]) -> bool {
    raw.iter().all(|&v| v > 1e-2 && v < 1.0 - 1e-2)
}

fn anchor_corners(level: usize) -> [f32; 8] {
    let half = 0.05 * (2.0f32).powi(level as i32) / 2.0;
    [
        0.5 - half,
        0.5 - half,
        0.5 + half,
        0.5 - half,
        0.5 + half,
        0.5 + half,
        0.5 - half,
        0.5 + half,
    ]
}

fn generate_valid(shapes: &[(usize, usize)]) -> Vec<bool> {
    let total: usize = shapes.iter().map(|(h, w)| h * w).sum();
    let mut valid = Vec::with_capacity(total);
    for (level, &(h, w)) in shapes.iter().enumerate() {
        let corners = anchor_corners(level);
        for gy in 0..h {
            for gx in 0..w {
                let mut raw = [0.0f32; 10];
                raw[0] = (gx as f32 + 0.5) / w as f32;
                raw[1] = (gy as f32 + 0.5) / h as f32;
                raw[2..10].copy_from_slice(&corners);
                valid.push(anchor_ok(&raw));
            }
        }
    }
    valid
}

fn anchor_at(shapes: &[(usize, usize)], index: usize) -> [f32; 10] {
    let mut start = 0usize;
    for (level, &(h, w)) in shapes.iter().enumerate() {
        let count = h * w;
        if index < start + count {
            let local = index - start;
            let gy = local / w;
            let gx = local - gy * w;
            let mut raw = [0.0f32; 10];
            raw[0] = (gx as f32 + 0.5) / w as f32;
            raw[1] = (gy as f32 + 0.5) / h as f32;
            raw[2..10].copy_from_slice(&anchor_corners(level));
            let mut out = [0.0f32; 10];
            if anchor_ok(&raw) {
                for (slot, &v) in out.iter_mut().zip(raw.iter()) {
                    *slot = libm::logf(v / (1.0 - v));
                }
            } else {
                out = [f32::MAX; 10];
            }
            return out;
        }
        start += count;
    }
    [f32::MAX; 10]
}

fn sinusoidal_position_embedding(height: usize, width: usize, dim: usize) -> Vec<f32> {
    let pos_dim = dim / 4;
    let mut omega = vec![0.0f64; pos_dim];
    for (i, slot) in omega.iter_mut().enumerate() {
        let exponent = i as f64 / pos_dim as f64;
        *slot = 1.0 / libm::pow(10000.0, exponent);
    }
    let mut out = vec![0.0f32; height * width * dim];
    for y in 0..height {
        for x in 0..width {
            let base = (y * width + x) * dim;
            for i in 0..pos_dim {
                let eh = y as f64 * omega[i];
                let ew = x as f64 * omega[i];
                out[base + i] = libm::sin(eh) as f32;
                out[base + pos_dim + i] = libm::cos(eh) as f32;
                out[base + 2 * pos_dim + i] = libm::sin(ew) as f32;
                out[base + 3 * pos_dim + i] = libm::cos(ew) as f32;
            }
        }
    }
    out
}

fn conv_relu(
    conv: &Conv2d,
    input: &[f32],
    c: usize,
    h: usize,
    w: usize,
) -> (Vec<f32>, usize, usize, usize) {
    let (oh, ow) = conv.out_size(h, w);
    let out = conv.forward_act(input, c, h, w, 1);
    (out, conv.out_channels(), oh, ow)
}

fn stems_cpu(
    stem1: &Conv2d,
    stem2a: &Conv2d,
    stem2b: &Conv2d,
    stem3: &Conv2d,
    stem4: &Conv2d,
    input: &[f32],
    input_size: usize,
) -> (Vec<f32>, usize, usize, usize) {
    let (stem1_out, c, h, w) = conv_relu(stem1, input, 3, input_size, input_size);
    let s2a = stem2a.forward_zero_pad_ne(&stem1_out, c, h, w, 1);
    let s2b = stem2b.forward_zero_pad_ne(&s2a, 16, h, w, 1);
    let embedding = maxpool_concat_channels(&stem1_out, 32, &s2b, 32, h, w);
    let (s3, c3, h3, w3) = conv_relu(stem3, &embedding, 64, h, w);
    conv_relu(stem4, &s3, c3, h3, w3)
}

fn conv_no_act(
    conv: &Conv2d,
    input: &[f32],
    c: usize,
    h: usize,
    w: usize,
) -> (Vec<f32>, usize, usize, usize) {
    let (oh, ow) = conv.out_size(h, w);
    let out = conv.forward(input, c, h, w);
    (out, conv.out_channels(), oh, ow)
}

fn conv_silu(
    conv: &Conv2d,
    input: &[f32],
    c: usize,
    h: usize,
    w: usize,
) -> (Vec<f32>, usize, usize, usize) {
    let (oh, ow) = conv.out_size(h, w);
    let out = conv.forward_act(input, c, h, w, 2);
    (out, conv.out_channels(), oh, ow)
}

fn conv_silu_handle(
    conv: &Conv2d,
    handle: i32,
    c: usize,
    h: usize,
    w: usize,
) -> Option<(Vec<f32>, usize, usize, usize)> {
    let (oh, ow) = conv.out_size(h, w);
    let out = conv.forward_handle_webgl2(h, w, 2, handle)?;
    let _ = c;
    Some((out, conv.out_channels(), oh, ow))
}

fn conv_silu_hold_only(
    conv: &Conv2d,
    input: &[f32],
    c: usize,
    h: usize,
    w: usize,
    input_handle: i32,
) -> Option<i32> {
    let (oh, ow) = conv.out_size(h, w);
    let _ = c;
    if oh != h || ow != w {
        return None;
    }
    conv.forward_conv1x1_hold_only(input, h, w, 2, input_handle)
}

fn lateral_cpu_fallback(lateral: &[f32], handle: i32, lc: usize, lh: usize, lw: usize) -> Vec<f32> {
    if !lateral.is_empty() {
        lateral.to_vec()
    } else if handle > 0 {
        read_pinned_gpu(handle, lc * lh * lw).unwrap_or_else(|| vec![0.0; lc * lh * lw])
    } else {
        Vec::new()
    }
}

fn add_assign(a: &mut [f32], b: &[f32]) {
    let n = a.len().min(b.len());
    let mut i = 0usize;
    while i + 8 <= n {
        Vec8::load(a, i).add(Vec8::load(b, i)).store(a, i);
        i += 8;
    }
    while i < n {
        a[i] += b[i];
        i += 1;
    }
}

fn uninit_f32(len: usize) -> Vec<f32> {
    let mut out = Vec::<f32>::with_capacity(len);
    unsafe {
        out.set_len(len);
    }
    out
}

fn add_vecs(a: &[f32], b: &[f32]) -> Vec<f32> {
    let n = a.len().min(b.len());
    let mut out = uninit_f32(n);
    let mut i = 0usize;
    while i + 8 <= n {
        Vec8::load(a, i).add(Vec8::load(b, i)).store(&mut out, i);
        i += 8;
    }
    while i < n {
        out[i] = a[i] + b[i];
        i += 1;
    }
    out
}

fn relu_vec(mut x: Vec<f32>) -> Vec<f32> {
    relu_inplace(&mut x);
    x
}

fn gelu_vec(mut x: Vec<f32>) -> Vec<f32> {
    gelu_inplace(&mut x);
    x
}

fn maxpool_concat_channels(
    a: &[f32],
    a_channels: usize,
    b: &[f32],
    b_channels: usize,
    h: usize,
    w: usize,
) -> Vec<f32> {
    let plane = h * w;
    let total = a_channels + b_channels;
    let mut out = uninit_f32(total * plane);
    for ch in 0..a_channels {
        let ch_base = ch * plane;
        for y in 0..h {
            let y2 = if y + 1 < h { y + 1 } else { y };
            let row0 = &a[ch_base + y * w..ch_base + (y + 1) * w];
            let row1 = &a[ch_base + y2 * w..ch_base + (y2 + 1) * w];
            let out_base = ch_base + y * w;
            let mut x = 0usize;
            while x + 9 <= w {
                let top = Vec8::load(row0, x).max(Vec8::load(row0, x + 1));
                let bot = Vec8::load(row1, x).max(Vec8::load(row1, x + 1));
                top.max(bot).store(&mut out, out_base + x);
                x += 8;
            }
            while x < w {
                let x2 = if x + 1 < w { x + 1 } else { x };
                let mut best = row0[x];
                let v1 = row0[x2];
                let v2 = row1[x];
                let v3 = row1[x2];
                if v1 > best {
                    best = v1;
                }
                if v2 > best {
                    best = v2;
                }
                if v3 > best {
                    best = v3;
                }
                out[out_base + x] = best;
                x += 1;
            }
        }
    }
    out[a_channels * plane..].copy_from_slice(&b[..b_channels * plane]);
    out
}

fn concat_channels(parts: &[&[f32]], channels: &[usize], h: usize, w: usize) -> Vec<f32> {
    let total: usize = channels.iter().sum();
    let mut out = Vec::with_capacity(total * h * w);
    for (part, &c) in parts.iter().zip(channels.iter()) {
        out.extend_from_slice(&part[..c * h * w]);
    }
    out
}

fn upsample_nearest2x(input: &[f32], c: usize, h: usize, w: usize) -> Vec<f32> {
    let oh = h * 2;
    let ow = w * 2;
    let mut out = uninit_f32(c * oh * ow);
    for ch in 0..c {
        for y in 0..h {
            for x in 0..w {
                let v = input[(ch * h + y) * w + x];
                for dy in 0..2 {
                    for dx in 0..2 {
                        out[(ch * oh + y * 2 + dy) * ow + x * 2 + dx] = v;
                    }
                }
            }
        }
    }
    out
}

fn flat_nchw_to_tokens(input: &[f32], c: usize, h: usize, w: usize) -> Vec<f32> {
    let seq = h * w;
    let mut out = uninit_f32(seq * c);
    for y in 0..h {
        for x in 0..w {
            let t = y * w + x;
            for ch in 0..c {
                out[t * c + ch] = input[(ch * h + y) * w + x];
            }
        }
    }
    out
}

fn flat_tokens_to_nchw(input: &[f32], c: usize, h: usize, w: usize) -> Vec<f32> {
    let mut out = uninit_f32(c * h * w);
    for t in 0..h * w {
        for ch in 0..c {
            out[ch * h * w + t] = input[t * c + ch];
        }
    }
    out
}

fn multihead_attention(
    q: &[f32],
    k: &[f32],
    v: &[f32],
    q_seq: usize,
    k_seq: usize,
    dim: usize,
    heads: usize,
) -> Vec<f32> {
    let hd = dim / heads;
    let scale = 1.0 / libm::sqrtf(hd as f32);
    let mut out = vec![0.0f32; q_seq * dim];
    let mut kt = vec![0.0f32; heads * hd * k_seq];
    let mut vt = vec![0.0f32; heads * hd * k_seq];
    for h in 0..heads {
        for j in 0..k_seq {
            let src = j * dim + h * hd;
            for d in 0..hd {
                kt[(h * hd + d) * k_seq + j] = k[src + d];
                vt[(h * hd + d) * k_seq + j] = v[src + d];
            }
        }
    }
    let mut sbuf = vec![0.0f32; 4 * k_seq];
    let scale_v = Vec8::splat(scale);
    let zero = Vec8::splat(0.0);
    let q_groups = k_seq / 8;
    for h in 0..heads {
        let k_head = &kt[h * hd * k_seq..];
        let v_head = &vt[h * hd * k_seq..];
        let mut qi = 0usize;
        while qi < q_seq {
            let b = (q_seq - qi).min(4);
            let mut qbase = [q.as_ptr(); 4];
            for lane in 0..b {
                qbase[lane] = unsafe { q.as_ptr().add((qi + lane) * dim + h * hd) };
            }
            for g in 0..q_groups {
                let j = g * 8;
                let mut acc = [zero; 4];
                for d in 0..hd {
                    let kv = Vec8::load(k_head, d * k_seq + j);
                    for lane in 0..b {
                        acc[lane] = unsafe { acc[lane].scaled_add_ptr(qbase[lane].add(d), kv) };
                    }
                }
                for lane in 0..b {
                    let scaled = zero.mul_add(acc[lane], scale_v);
                    scaled.store(&mut sbuf, lane * k_seq + j);
                }
            }
            let tail = q_groups * 8;
            for lane in 0..b {
                let qrow = &q[(qi + lane) * dim + h * hd..(qi + lane) * dim + h * hd + hd];
                for j in tail..k_seq {
                    let mut acc = 0.0f32;
                    for d in 0..hd {
                        acc += qrow[d] * k_head[d * k_seq + j];
                    }
                    sbuf[lane * k_seq + j] = acc * scale;
                }
            }
            for lane in 0..b {
                let scores = &mut sbuf[lane * k_seq..(lane + 1) * k_seq];
                let mut max = f32::NEG_INFINITY;
                for value in scores.iter() {
                    if *value > max {
                        max = *value;
                    }
                }
                let neg_max = Vec8::splat(-max);
                let mut sumv = Vec8::splat(0.0);
                let mut sj = 0usize;
                while sj + 8 <= k_seq {
                    let e = Vec8::load(scores, sj).add(neg_max).exp_neg();
                    e.store(scores, sj);
                    sumv = sumv.add(e);
                    sj += 8;
                }
                let mut sum = sumv.sum_lanes();
                while sj < k_seq {
                    let e = fast_exp_neg(scores[sj] - max);
                    scores[sj] = e;
                    sum += e;
                    sj += 1;
                }
                let inv = 1.0 / sum;
                let invv = Vec8::splat(inv);
                let mut vj = 0usize;
                while vj + 8 <= k_seq {
                    let scaled = zero.mul_add(Vec8::load(scores, vj), invv);
                    scaled.store(scores, vj);
                    vj += 8;
                }
                while vj < k_seq {
                    scores[vj] *= inv;
                    vj += 1;
                }
            }
            for d in 0..hd {
                let mut acc = [zero; 4];
                let mut j = 0usize;
                while j + 8 <= k_seq {
                    let vv = Vec8::load(v_head, d * k_seq + j);
                    for lane in 0..b {
                        acc[lane] = acc[lane].mul_add(Vec8::load(&sbuf, lane * k_seq + j), vv);
                    }
                    j += 8;
                }
                for lane in 0..b {
                    let mut value = acc[lane].sum_lanes();
                    let mut jj = j;
                    while jj < k_seq {
                        value += sbuf[lane * k_seq + jj] * v_head[d * k_seq + jj];
                        jj += 1;
                    }
                    out[(qi + lane) * dim + h * hd + d] = value;
                }
            }
            qi += b;
        }
    }
    out
}

fn topk_indices(values: &[f32], k: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    let cmp = |&a: &usize, &b: &usize| {
        values[b]
            .partial_cmp(&values[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.cmp(&b))
    };
    if k < order.len() {
        order.select_nth_unstable_by(k, cmp);
        order.truncate(k);
    }
    order.sort_by(cmp);
    order
}
