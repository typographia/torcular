use torcular_protocol::*;

fn sample_raster() -> PageRaster {
    PageRaster {
        page: 3,
        width: 1240,
        height: 1754,
        dpi: 150.0,
        geometry: PageGeometry {
            page_width_pt: 595.0,
            page_height_pt: 842.0,
            to_user: [1.0, 0.0, 0.0, -1.0, 0.0, 842.0],
        },
        content_hash: "page-3-150".to_string(),
        image: BlobRef {
            index: 0,
            offset: 0,
            length: 1240 * 1754 * 4,
            codec: Codec::RawRgba8,
        },
        crop: Some(Crop {
            x: 10,
            y: 20,
            width: 300,
            height: 120,
        }),
    }
}

fn sample_request() -> Envelope {
    Envelope {
        protocol: PROTOCOL_VERSION,
        job_id: "job-1".to_string(),
        message: Message::Analyze(AnalyzeRequest {
            raster: sample_raster(),
            stages: vec![Stage::Det, Stage::Rec],
            languages: vec!["en".to_string(), "zh".to_string()],
        }),
    }
}

fn sample_result() -> Envelope {
    Envelope {
        protocol: PROTOCOL_VERSION,
        job_id: "job-1".to_string(),
        message: Message::Result(AnalyzeResult {
            producer: "ppocr".to_string(),
            page: 3,
            width: 1240,
            height: 1754,
            regions: vec![Region {
                label: "text".to_string(),
                bbox: [40.0, 80.0, 900.0, 200.0],
                order: Some(1),
                confidence: Some(0.94),
                lines: vec![Line {
                    bbox: [41.0, 81.0, 899.0, 120.0],
                    text: "Hello OCR world".to_string(),
                    confidence: Some(0.91),
                    poly: Some(vec![41.0, 81.0, 899.0, 81.0, 899.0, 120.0, 41.0, 120.0]),
                }],
                latex: None,
            }],
            tables: vec![Table {
                bbox: [10.0, 300.0, 400.0, 500.0],
                cells: vec![Cell {
                    bbox: [10.0, 300.0, 200.0, 400.0],
                    row: Some(0),
                    column: Some(0),
                    row_span: 1,
                    col_span: 2,
                    header: true,
                }],
            }],
        }),
    }
}

#[test]
fn msgpack_roundtrip_preserves_the_envelope() {
    for envelope in [sample_request(), sample_result()] {
        let bytes = rmp_serde::to_vec_named(&envelope).unwrap();
        let decoded: Envelope = rmp_serde::from_slice(&bytes).unwrap();
        assert_eq!(decoded, envelope);
    }
}

#[test]
fn frame_roundtrip_carries_the_blob() {
    let envelope = sample_request();
    let blob = vec![0xAB_u8; 64];
    let frame = encode_frame(&envelope, &blob).unwrap();
    assert_eq!(&frame[..4], &FRAME_MAGIC);
    let (decoded, decoded_blob) = decode_frame(&frame).unwrap();
    assert_eq!(decoded, envelope);
    assert_eq!(decoded_blob, blob);
}

#[test]
fn frame_rejects_bad_input() {
    let envelope = sample_request();
    let frame = encode_frame(&envelope, &[]).unwrap();

    let mut bad_magic = frame.clone();
    bad_magic[0] = b'X';
    assert_eq!(decode_frame(&bad_magic), Err(FrameError::BadMagic));

    assert_eq!(decode_frame(&frame[..8]), Err(FrameError::Truncated));

    let mut trailing = frame.clone();
    trailing.push(0);
    assert_eq!(decode_frame(&trailing), Err(FrameError::TrailingBytes));
}

#[test]
fn json_keeps_the_tagged_shape() {
    let value = serde_json::to_value(sample_request()).unwrap();
    assert_eq!(value["message"]["op"], "analyze");
    assert_eq!(value["message"]["payload"]["raster"]["page"], 3);

    let cancel = Envelope {
        protocol: PROTOCOL_VERSION,
        job_id: "job-2".to_string(),
        message: Message::Cancel,
    };
    let value = serde_json::to_value(cancel).unwrap();
    assert_eq!(value["message"], serde_json::json!({ "op": "cancel" }));
}

#[test]
fn unknown_fields_and_missing_defaults_are_forward_compatible() {
    let json = r#"{
        "producer": "ppocr",
        "page": 1,
        "width": 1240,
        "height": 1754,
        "regions": [
            {"label": "text", "bbox": [0, 0, 10, 10], "future_flag": true}
        ],
        "future_tables": 3
    }"#;
    let result: AnalyzeResult = serde_json::from_str(json).unwrap();
    assert_eq!(result.regions.len(), 1);
    assert!(result.tables.is_empty());
}

#[cfg(feature = "ts")]
#[test]
fn exports_the_typescript_contract() {
    use ts_rs::TS;
    Envelope::export_all(&ts_rs::Config::default()).unwrap();
}
