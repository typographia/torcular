#!/usr/bin/env python3
"""Export PP-DocLayoutV4 safetensors to Torcular's portable quantized layout model."""
import argparse
import json
import struct
from pathlib import Path

import numpy as np

DTYPE_F32 = 0
DTYPE_INT8 = 1
DTYPE_Q4 = 2


class SafeTensors:
    def __init__(self, path):
        data = Path(path).read_bytes()
        header_len = struct.unpack_from("<Q", data, 0)[0]
        self.header = json.loads(data[8 : 8 + header_len])
        self.base = 8 + header_len
        self.data = data

    def get(self, name):
        entry = self.header[name]
        dtype = entry["dtype"]
        if dtype not in ("F32", "F64", "I64"):
            raise ValueError(f"unsupported dtype {dtype} for {name}")
        shape = entry["shape"]
        begin, end = entry["data_offsets"]
        count = int(np.prod(shape)) if shape else 1
        if dtype == "F32":
            arr = np.frombuffer(self.data, dtype="<f4", count=count, offset=self.base + begin)
        elif dtype == "F64":
            arr = np.frombuffer(self.data, dtype="<f8", count=count, offset=self.base + begin)
        else:
            arr = np.frombuffer(self.data, dtype="<i8", count=count, offset=self.base + begin)
        return np.array(arr, dtype=np.float32 if dtype != "I64" else np.int64).reshape(shape)


class Exporter:
    def __init__(self, safe):
        self.safe = safe
        self.tensors = {}
        self.used = set()

    def _get(self, name):
        self.used.add(name)
        return self.safe.get(name)

    def fold_bn(self, weight_name, norm_prefix, eps=1e-5):
        w = self._get(weight_name)
        gamma = self._get(norm_prefix + ".weight")
        beta = self._get(norm_prefix + ".bias")
        mean = self._get(norm_prefix + ".running_mean")
        var = self._get(norm_prefix + ".running_var")
        scale = gamma / np.sqrt(var + np.float32(eps))
        view = [-1] + [1] * (w.ndim - 1)
        folded = w * scale.reshape(view)
        bias = beta - mean * scale
        return folded, bias.astype(np.float32)

    def conv_bn(self, name, weight_name, norm_prefix):
        w, b = self.fold_bn(weight_name, norm_prefix)
        out_channels = w.shape[0]
        self.tensors[name + ".weight"] = w.reshape(out_channels, -1).astype(np.float32)
        self.tensors[name + ".bias"] = b

    def conv_raw(self, name, weight_name, bias_name):
        w = self._get(weight_name)
        b = self._get(bias_name).astype(np.float32)
        self.tensors[name + ".weight"] = w.reshape(w.shape[0], -1).astype(np.float32)
        self.tensors[name + ".bias"] = b

    def linear(self, name, weight_name, bias_name):
        self.tensors[name + ".weight"] = self._get(weight_name).astype(np.float32)
        self.tensors[name + ".bias"] = self._get(bias_name).astype(np.float32)

    def norm(self, name, weight_name, bias_name):
        self.tensors[name + ".weight"] = self._get(weight_name).astype(np.float32)
        self.tensors[name + ".bias"] = self._get(bias_name).astype(np.float32)

    def f32(self, name, source_name):
        self.tensors[name] = self._get(source_name).astype(np.float32)


def build(safe):
    ex = Exporter(safe)
    p = "model.backbone.model.embedder"
    for stem in ("stem1", "stem2a", "stem2b", "stem3", "stem4"):
        ex.conv_bn(
            f"backbone.{stem}",
            f"{p}.{stem}.convolution.weight",
            f"{p}.{stem}.normalization",
        )
    block_counts = (1, 1, 3, 1)
    for s in range(4):
        b = f"model.backbone.model.encoder.stages.{s}"
        if s >= 1:
            ex.conv_bn(
                f"backbone.stage{s}.downsample",
                f"{b}.downsample.convolution.weight",
                f"{b}.downsample.normalization",
            )
        for blk in range(block_counts[s]):
            bl = f"{b}.blocks.{blk}"
            for layer in range(6):
                ly = f"{bl}.layers.{layer}"
                if s >= 2:
                    ex.conv_bn(
                        f"backbone.stage{s}.block{blk}.layer{layer}.conv1",
                        f"{ly}.conv1.convolution.weight",
                        f"{ly}.conv1.normalization",
                    )
                    ex.conv_bn(
                        f"backbone.stage{s}.block{blk}.layer{layer}.conv2",
                        f"{ly}.conv2.convolution.weight",
                        f"{ly}.conv2.normalization",
                    )
                else:
                    ex.conv_bn(
                        f"backbone.stage{s}.block{blk}.layer{layer}.conv",
                        f"{ly}.convolution.weight",
                        f"{ly}.normalization",
                    )
            ex.conv_bn(
                f"backbone.stage{s}.block{blk}.agg0",
                f"{bl}.aggregation.0.convolution.weight",
                f"{bl}.aggregation.0.normalization",
            )
            ex.conv_bn(
                f"backbone.stage{s}.block{blk}.agg1",
                f"{bl}.aggregation.1.convolution.weight",
                f"{bl}.aggregation.1.normalization",
            )
    for i in range(3):
        p = f"model.encoder_input_proj.{i}"
        ex.conv_bn(f"encoder_input_proj.{i}", f"{p}.0.weight", f"{p}.1")
    for i in range(2):
        p = f"model.encoder.lateral_convs.{i}"
        ex.conv_bn(f"lateral_convs.{i}", f"{p}.conv.weight", f"{p}.norm")
    for i in range(2):
        p = f"model.encoder.downsample_convs.{i}"
        ex.conv_bn(f"downsample_convs.{i}", f"{p}.conv.weight", f"{p}.norm")
    for family in ("fpn_blocks", "pan_blocks"):
        for i in range(2):
            p = f"model.encoder.{family}.{i}"
            ex.conv_bn(f"{family}.{i}.conv1", f"{p}.conv1.conv.weight", f"{p}.conv1.norm")
            ex.conv_bn(f"{family}.{i}.conv2", f"{p}.conv2.conv.weight", f"{p}.conv2.norm")
            for j in range(3):
                q = f"{p}.bottlenecks.{j}"
                ex.conv_bn(
                    f"{family}.{i}.bottleneck{j}.conv1",
                    f"{q}.conv1.conv.weight",
                    f"{q}.conv1.norm",
                )
                ex.conv_bn(
                    f"{family}.{i}.bottleneck{j}.conv2",
                    f"{q}.conv2.conv.weight",
                    f"{q}.conv2.norm",
                )
    p = "model.encoder.encoder.0.layers.0"
    ex.linear("aifi.self_attn.q_proj", f"{p}.self_attn.q_proj.weight", f"{p}.self_attn.q_proj.bias")
    ex.linear("aifi.self_attn.k_proj", f"{p}.self_attn.k_proj.weight", f"{p}.self_attn.k_proj.bias")
    ex.linear("aifi.self_attn.v_proj", f"{p}.self_attn.v_proj.weight", f"{p}.self_attn.v_proj.bias")
    ex.linear("aifi.self_attn.out_proj", f"{p}.self_attn.out_proj.weight", f"{p}.self_attn.out_proj.bias")
    ex.norm("aifi.self_attn_layer_norm", f"{p}.self_attn_layer_norm.weight", f"{p}.self_attn_layer_norm.bias")
    ex.linear("aifi.fc1", f"{p}.fc1.weight", f"{p}.fc1.bias")
    ex.linear("aifi.fc2", f"{p}.fc2.weight", f"{p}.fc2.bias")
    ex.norm("aifi.final_layer_norm", f"{p}.final_layer_norm.weight", f"{p}.final_layer_norm.bias")
    for i in range(3):
        p = f"model.decoder_input_proj.{i}"
        ex.conv_bn(f"decoder_input_proj.{i}", f"{p}.0.weight", f"{p}.1")
    ex.linear("enc_output.linear", "model.enc_output.0.weight", "model.enc_output.0.bias")
    ex.norm("enc_output.norm", "model.enc_output.1.weight", "model.enc_output.1.bias")
    ex.linear("enc_score_head", "model.enc_score_head.weight", "model.enc_score_head.bias")
    for i in range(3):
        p = f"model.enc_bbox_head.layers.{i}"
        ex.linear(f"enc_bbox_head.{i}", f"{p}.weight", f"{p}.bias")
    for i in range(6):
        p = f"model.decoder.layers.{i}"
        for name in ("q_proj", "k_proj", "v_proj", "out_proj"):
            ex.linear(f"decoder.{i}.self_attn.{name}", f"{p}.self_attn.{name}.weight", f"{p}.self_attn.{name}.bias")
        ex.norm(f"decoder.{i}.self_attn_layer_norm", f"{p}.self_attn_layer_norm.weight", f"{p}.self_attn_layer_norm.bias")
        for name in ("sampling_offsets", "attention_weights", "value_proj", "output_proj"):
            ex.linear(f"decoder.{i}.encoder_attn.{name}", f"{p}.encoder_attn.{name}.weight", f"{p}.encoder_attn.{name}.bias")
        ex.norm(f"decoder.{i}.encoder_attn_layer_norm", f"{p}.encoder_attn_layer_norm.weight", f"{p}.encoder_attn_layer_norm.bias")
        ex.linear(f"decoder.{i}.fc1", f"{p}.fc1.weight", f"{p}.fc1.bias")
        ex.linear(f"decoder.{i}.fc2", f"{p}.fc2.weight", f"{p}.fc2.bias")
        ex.norm(f"decoder.{i}.final_layer_norm", f"{p}.final_layer_norm.weight", f"{p}.final_layer_norm.bias")
    for i in range(2):
        p = f"model.decoder.query_pos_head.layers.{i}"
        ex.linear(f"query_pos_head.{i}", f"{p}.weight", f"{p}.bias")
    for d in range(6):
        for i in range(3):
            p = f"model.decoder.bbox_embed.{d}.layers.{i}"
            ex.linear(f"bbox_embed.{d}.{i}", f"{p}.weight", f"{p}.bias")
    ex.linear("class_embed", "model.decoder.class_embed.5.weight", "model.decoder.class_embed.5.bias")
    ex.linear("successor.proj", "model.decoder_roor_order_head.5.weight", "model.decoder_roor_order_head.5.bias")
    ex.linear("successor.q_proj", "model.decoder_roor_global_pointer.q_proj.weight", "model.decoder_roor_global_pointer.q_proj.bias")
    ex.linear("successor.k_proj", "model.decoder_roor_global_pointer.k_proj.weight", "model.decoder_roor_global_pointer.k_proj.bias")
    ex.linear("relative.proj", "model.decoder_order_head.5.weight", "model.decoder_order_head.5.bias")
    ex.linear("relative.q_proj", "model.decoder_global_pointer.q_proj.weight", "model.decoder_global_pointer.q_proj.bias")
    ex.linear("relative.k_proj", "model.decoder_global_pointer.k_proj.weight", "model.decoder_global_pointer.k_proj.bias")
    ex.f32("s2r_fusion.a", "model.s2r_fusion.a")
    ex.f32("deform_head.bin_centers", "model.deform_head.bin_centers")
    for idx in (0, 2, 4, 6):
        p = f"model.deform_head.body.{idx}"
        ex.conv_raw(f"deform_head.conv{idx}", f"{p}.weight", f"{p}.bias")
    return ex


def quantize(arr, dtype):
    arr = np.asarray(arr, dtype=np.float32)
    if arr.ndim != 2:
        raise ValueError(f"quantized tensor must be 2D, got {arr.shape}")
    if dtype == DTYPE_INT8:
        scales = np.max(np.abs(arr), axis=1) / np.float32(127)
        scales = np.where(scales > 0, scales, np.float32(1.0)).astype(np.float32)
        q = np.clip(np.rint(arr / scales[:, None]), -127, 127).astype(np.int8)
        payload = q.tobytes()
        return payload, scales.tobytes(), q.shape
    rows, cols = arr.shape
    groups = (cols + 31) // 32
    padded_cols = groups * 32
    padded = np.zeros((rows, padded_cols), dtype=np.float32)
    padded[:, :cols] = arr
    grouped = padded.reshape(rows, groups, 32)
    scales = np.max(np.abs(grouped), axis=2) / np.float32(7)
    scales = np.where(scales > 0, scales, np.float32(1.0)).astype(np.float32)
    q = np.clip(np.rint(grouped / scales[:, :, None]), -7, 7).astype(np.int8)
    q = q.reshape(rows, padded_cols)
    low = (q[:, 0::2] & 0x0F).astype(np.uint8)
    high = (q[:, 1::2] & 0x0F).astype(np.uint8)
    payload = (low | (high << 4)).tobytes()
    return payload, scales.tobytes(), (rows, cols)


def write_model(tensors, dst, dtype):
    entries = []
    data_parts = []
    offset = 0
    for name, arr in tensors.items():
        arr = np.asarray(arr, dtype=np.float32)
        if name.endswith(".weight") and arr.ndim == 2:
            payload, scale_bytes, shape = quantize(arr, dtype)
            kind = 1
            dims = [shape[0], shape[1]]
            data_len = len(payload)
            scale_len = len(scale_bytes)
            parts = (payload, scale_bytes)
            scale_offset = offset + data_len
            total = data_len + scale_len
        else:
            payload = arr.astype("<f4").tobytes()
            kind = 0
            dims = list(arr.shape)
            data_len = len(payload)
            scale_bytes = b""
            scale_len = 0
            parts = (payload,)
            scale_offset = 0
            total = data_len
        entries.append((name, kind, dims, offset, data_len, scale_offset, scale_len))
        data_parts.extend(parts)
        offset += total
    header = bytearray()
    header += b"TLM1"
    header += struct.pack("<III", 1, dtype, len(entries))
    for name, kind, dims, off, dlen, soff, slen in entries:
        nb = name.encode("utf-8")
        header += struct.pack("<H", len(nb)) + nb
        header += struct.pack("<BB", kind, len(dims))
        for d in dims:
            header += struct.pack("<I", d)
        header += struct.pack("<QQQQ", off, dlen, soff, slen)
    Path(dst).parent.mkdir(parents=True, exist_ok=True)
    with open(dst, "wb") as f:
        f.write(header)
        for part in data_parts:
            f.write(part)
    return len(header), offset, len(entries)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("safetensors")
    ap.add_argument("out")
    ap.add_argument("--dtype", choices=["int8", "q4"], default="int8")
    args = ap.parse_args()
    safe = SafeTensors(args.safetensors)
    ex = build(safe)
    dtype = DTYPE_INT8 if args.dtype == "int8" else DTYPE_Q4
    header_len, data_len, count = write_model(ex.tensors, args.out, dtype)
    quant_weights = sum(1 for n, v in ex.tensors.items() if n.endswith(".weight") and np.asarray(v).ndim == 2)
    print(f"wrote {args.out}: {header_len + data_len} bytes ({count} tensors, {quant_weights} quantized {args.dtype})")
    missing = [k for k in ex.used if k not in safe.header]
    if missing:
        raise SystemExit(f"missing weights: {missing[:5]}")


if __name__ == "__main__":
    main()
