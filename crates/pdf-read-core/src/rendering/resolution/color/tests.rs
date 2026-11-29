use super::*;
use crate::rendering::resolution::test_support::fixture_doc;
use std::collections::HashMap;

fn ctx<'a>(
    doc: &'a crate::document::PdfDocument,
    spaces: &'a HashMap<String, Object>,
) -> ResolutionContext<'a> {
    ResolutionContext::new(doc, spaces)
}

fn assert_rgba(c: ResolvedColor, r: f32, g: f32, b: f32, a: f32) {
    let (rr, gg, bb, aa) = match c {
        ResolvedColor::Rgba { r, g, b, a } => (r, g, b, a),
        ResolvedColor::Cmyk { c, m, y, k, a } => {
            let (rr, gg, bb) = super::cmyk_to_rgb(c, m, y, k);
            (rr, gg, bb, a)
        }
        other => panic!("expected Rgba or Cmyk; got {other:?}"),
    };
    assert!((rr - r).abs() < 1e-3, "r: got {rr}, want {r}");
    assert!((gg - g).abs() < 1e-3, "g: got {gg}, want {g}");
    assert!((bb - b).abs() < 1e-3, "b: got {bb}, want {b}");
    assert!((aa - a).abs() < 1e-3, "a: got {aa}, want {a}");
}

#[test]
fn resolves_device_gray_logical_color() {
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Device(DeviceColor::Gray(0.42));
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 0.9).unwrap();
    assert_rgba(c, 0.42, 0.42, 0.42, 0.9);
}

#[test]
fn resolves_device_rgb_logical_color() {
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Device(DeviceColor::Rgb(1.0, 0.5, 0.25));
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    assert_rgba(c, 1.0, 0.5, 0.25, 1.0);
}

#[test]
fn resolves_device_cmyk_via_process_inks() {
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Device(DeviceColor::Cmyk(1.0, 0.0, 0.0, 0.0));
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    let (cc, m, y, k, a) = match c {
        ResolvedColor::Cmyk { c, m, y, k, a } => (c, m, y, k, a),
        other => panic!("expected Cmyk; got {other:?}"),
    };
    let (r, g, b) = super::cmyk_to_rgb_via_intent(cc, m, y, k, &ctx(&doc, &spaces));
    assert!((r - 0.0).abs() < 1e-3, "r: got {r}, want 0.0");
    assert!((g - 0.6784).abs() < 1e-3, "g: got {g}, want 0.6784");
    assert!((b - 0.9373).abs() < 1e-3, "b: got {b}, want 0.9373");
    assert!((a - 1.0).abs() < 1e-3, "a: got {a}, want 1.0");
}

#[test]
fn resolves_spaced_device_alias_as_rgb() {
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let space = Object::Name("DeviceRGB".to_string());
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![0.2, 0.4, 0.6],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    assert_rgba(c, 0.2, 0.4, 0.6, 1.0);
}

#[test]
fn separation_with_type2_cmyk_alternate_uses_function() {
    let mut func_dict: HashMap<String, Object> = HashMap::new();
    func_dict.insert("FunctionType".into(), Object::Integer(2));
    func_dict.insert("N".into(), Object::Integer(1));
    func_dict.insert(
        "C0".into(),
        Object::Array(vec![
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(0.0),
        ]),
    );
    func_dict.insert(
        "C1".into(),
        Object::Array(vec![
            Object::Real(0.0),
            Object::Real(1.0),
            Object::Real(0.0),
            Object::Real(0.0),
        ]),
    );
    let func_obj = Object::Dictionary(func_dict);

    let arr = vec![
        Object::Name("Separation".into()),
        Object::Name("SpotInk".into()),
        Object::Name("DeviceCMYK".into()),
        func_obj,
    ];
    let space = Object::Array(arr);
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![1.0],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    assert_rgba(c, 0.9255, 0.0, 0.5490, 1.0);
}

#[test]
fn separation_with_type4_calculator_evaluates_program() {
    let program = b"{ 0.0 exch 0.0 0.0 }";

    let mut func_dict: HashMap<String, Object> = HashMap::new();
    func_dict.insert("FunctionType".into(), Object::Integer(4));
    func_dict.insert(
        "Domain".into(),
        Object::Array(vec![Object::Integer(0), Object::Integer(1)]),
    );
    func_dict.insert(
        "Range".into(),
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(1),
        ]),
    );

    let func_obj = Object::Stream {
        dict: func_dict,
        data: program.to_vec().into(),
    };

    let arr = vec![
        Object::Name("Separation".into()),
        Object::Name("MagentaSpot".into()),
        Object::Name("DeviceCMYK".into()),
        func_obj,
    ];
    let space = Object::Array(arr);
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![1.0],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    assert_rgba(c, 0.9255, 0.0, 0.5490, 1.0);
}

#[test]
fn separation_full_tint_with_type4_no_longer_renders_solid_black() {
    let program = b"{ 0.0 exch 0.0 0.0 }";
    let mut func_dict: HashMap<String, Object> = HashMap::new();
    func_dict.insert("FunctionType".into(), Object::Integer(4));
    let func_obj = Object::Stream {
        dict: func_dict,
        data: program.to_vec().into(),
    };
    let arr = vec![
        Object::Name("Separation".into()),
        Object::Name("MagentaSpot".into()),
        Object::Name("DeviceCMYK".into()),
        func_obj,
    ];
    let space = Object::Array(arr);
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![1.0],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    let (r, g, b) = match c {
        ResolvedColor::Rgba { r, g, b, .. } => (r, g, b),
        ResolvedColor::Cmyk { c, m, y, k, .. } => {
            let rr = (1.0 - (c + k).min(1.0)).clamp(0.0, 1.0);
            let gg = (1.0 - (m + k).min(1.0)).clamp(0.0, 1.0);
            let bb = (1.0 - (y + k).min(1.0)).clamp(0.0, 1.0);
            (rr, gg, bb)
        }
        other => panic!("expected Rgba or Cmyk; got {other:?}"),
    };
    assert!(
        !(r < 0.01 && g < 0.01 && b < 0.01),
        "full-tint Type-4 spot must not render solid black; got ({r}, {g}, {b})"
    );
}

#[test]
fn type0_sampled_function_single_dimension_matches_prior_linear_interpolation() {
    let mut func_dict: HashMap<String, Object> = HashMap::new();
    func_dict.insert("FunctionType".into(), Object::Integer(0));
    func_dict.insert(
        "Domain".into(),
        Object::Array(vec![Object::Integer(0), Object::Integer(1)]),
    );
    func_dict.insert(
        "Range".into(),
        Object::Array(vec![Object::Integer(0), Object::Integer(1)]),
    );
    func_dict.insert("Size".into(), Object::Array(vec![Object::Integer(3)]));
    func_dict.insert("BitsPerSample".into(), Object::Integer(8));
    let func_obj = Object::Stream {
        dict: func_dict,
        data: vec![0u8, 128, 255].into(),
    };
    let out = super::evaluate_type0_sampled(&func_obj, &[0.25]).expect("in supported envelope");
    assert_eq!(out.len(), 1);
    let expected = 0.5 * (128.0 / 255.0);
    assert!(
        (out[0] - expected).abs() < 1e-4,
        "got {}, want {}",
        out[0],
        expected
    );
}

#[test]
fn type0_sampled_function_two_dimensional_input_uses_all_components() {
    let mut func_dict: HashMap<String, Object> = HashMap::new();
    func_dict.insert("FunctionType".into(), Object::Integer(0));
    func_dict.insert(
        "Domain".into(),
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(1),
        ]),
    );
    func_dict.insert(
        "Range".into(),
        Object::Array(vec![Object::Integer(0), Object::Integer(1)]),
    );
    func_dict.insert(
        "Size".into(),
        Object::Array(vec![Object::Integer(2), Object::Integer(2)]),
    );
    func_dict.insert("BitsPerSample".into(), Object::Integer(8));
    let func_obj = Object::Stream {
        dict: func_dict,
        data: vec![0u8, 0, 0, 255].into(),
    };
    let out =
        super::evaluate_type0_sampled(&func_obj, &[0.25, 0.75]).expect("in supported envelope");
    assert_eq!(out.len(), 1);
    assert!(
        (out[0] - 0.1875).abs() < 1e-4,
        "got {}, want 0.1875",
        out[0]
    );

    assert!((out[0] - 0.75).abs() > 1e-3);
}

#[test]
fn devicen_two_channel_type0_tint_transform_resolves_via_all_components() {
    let mut func_dict: HashMap<String, Object> = HashMap::new();
    func_dict.insert("FunctionType".into(), Object::Integer(0));
    func_dict.insert(
        "Domain".into(),
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(1),
        ]),
    );
    func_dict.insert(
        "Range".into(),
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(1),
        ]),
    );
    func_dict.insert(
        "Size".into(),
        Object::Array(vec![Object::Integer(2), Object::Integer(2)]),
    );
    func_dict.insert("BitsPerSample".into(), Object::Integer(8));
    #[rustfmt::skip]
        let samples: Vec<u8> = vec![
            0, 0, 0,
            0, 0, 0,
            0, 0, 0,
            255, 0, 0,
        ];
    let func_obj = Object::Stream {
        dict: func_dict,
        data: samples.into(),
    };
    let arr = vec![
        Object::Name("DeviceN".into()),
        Object::Array(vec![
            Object::Name("Alpha".into()),
            Object::Name("Beta".into()),
        ]),
        Object::Name("DeviceRGB".into()),
        func_obj,
    ];
    let space = Object::Array(arr);
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![1.0, 1.0],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    assert_rgba(c, 1.0, 0.0, 0.0, 1.0);
}

#[test]
fn separation_none_resolves_to_fully_transparent_for_composite() {
    let arr = vec![
        Object::Name("Separation".into()),
        Object::Name("None".into()),
        Object::Name("DeviceGray".into()),
        Object::Dictionary({
            let mut d = HashMap::new();
            d.insert("FunctionType".into(), Object::Integer(2));
            d
        }),
    ];
    let space = Object::Array(arr);
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![0.5],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 0.9).unwrap();
    match c {
        ResolvedColor::Rgba { a, .. } => {
            assert!((a - 0.0).abs() < 1e-6, "/None composite alpha must be 0");
        }
        other => panic!("expected Rgba; got {other:?}"),
    }
}

#[test]
fn separation_with_unknown_function_type_falls_back_to_gray() {
    let mut func_dict: HashMap<String, Object> = HashMap::new();
    func_dict.insert("FunctionType".into(), Object::Integer(99));
    let func_obj = Object::Dictionary(func_dict);
    let arr = vec![
        Object::Name("Separation".into()),
        Object::Name("Whatever".into()),
        Object::Name("DeviceCMYK".into()),
        func_obj,
    ];
    let space = Object::Array(arr);
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![0.5],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    assert_rgba(c, 0.5, 0.5, 0.5, 1.0);
}

#[test]
fn iccbased_with_n4_routes_through_cmyk_fallback() {
    let mut stream_dict: HashMap<String, Object> = HashMap::new();
    stream_dict.insert("N".into(), Object::Integer(4));
    let icc_stream = Object::Stream {
        dict: stream_dict,
        data: Vec::new().into(),
    };
    let arr = vec![Object::Name("ICCBased".into()), icc_stream];
    let space = Object::Array(arr);
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Spaced {
        space: &space,
        components: smallvec::smallvec![1.0, 0.0, 0.0, 0.0],
    };
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 1.0).unwrap();
    assert_rgba(c, 0.0, 0.6784, 0.9373, 1.0);
}

#[test]
fn alpha_passthrough_into_rgba() {
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let resolver = ColorResolver::new();
    let lc = LogicalColor::Device(DeviceColor::Gray(0.5));
    let c = resolver.resolve(&lc, &ctx(&doc, &spaces), 0.3).unwrap();
    match c {
        ResolvedColor::Rgba { a, .. } => assert!((a - 0.3).abs() < 1e-6),
        _ => panic!("expected Rgba"),
    }
}

#[test]
fn cmyk_to_rgb_via_intent_with_no_output_intent_uses_process_inks() {
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let ctx = ResolutionContext::new(&doc, &spaces);
    let (r, g, b) = super::cmyk_to_rgb_via_intent(0.25, 0.0, 0.0, 0.0, &ctx);
    assert!((r - 0.75).abs() < 1e-4, "r: got {r}, want 0.75");
    assert!((g - 0.9196).abs() < 1e-4, "g: got {g}, want 0.9196");
    assert!((b - 0.9843).abs() < 1e-4, "b: got {b}, want 0.9843");
}

#[cfg(feature = "icc-qcms")]
#[test]
fn cmyk_to_rgb_via_intent_falls_back_when_profile_has_no_cmm() {
    let doc = fixture_doc();
    let spaces = HashMap::new();
    let mut header_only = vec![0u8; 128];
    header_only[8..12].copy_from_slice(&0x04000000u32.to_be_bytes());
    header_only[12..16].copy_from_slice(b"prtr");
    header_only[16..20].copy_from_slice(b"CMYK");
    header_only[20..24].copy_from_slice(b"Lab ");
    header_only[36..40].copy_from_slice(b"acsp");
    let profile =
        std::sync::Arc::new(crate::color::IccProfile::parse(header_only, 4).expect("stub parses"));
    let ctx = ResolutionContext::new(&doc, &spaces).with_output_intent(Some(&profile));
    let (r, g, b) = super::cmyk_to_rgb_via_intent(0.25, 0.0, 0.0, 0.0, &ctx);
    assert!((r - 0.75).abs() < 0.01, "got r={r}");
    assert!((g - 0.9196).abs() < 0.01, "got g={g}");
    assert!((b - 0.9843).abs() < 0.01, "got b={b}");
}
