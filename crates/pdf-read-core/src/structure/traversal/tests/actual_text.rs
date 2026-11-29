use super::*;

#[test]
fn test_actualtext_index_simple_single_mcid() {
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some("fi".to_string());
    span.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });

    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);

    let idx = build_actualtext_index(&tree);
    assert!(idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(0), 0)));
    assert_eq!(
        idx.mcid_to_actual_text
            .get(&(crate::structure::McidScope::Page(0), 0))
            .map(|s| &**s),
        Some("fi")
    );
    assert!(idx.suppress_only.is_empty());
}

#[test]
fn test_actualtext_index_nested_inner_wins() {
    let mut inner = StructElem::new(StructType::Span);
    inner.actual_text = Some("inner".to_string());
    inner.add_child(StructChild::MarkedContentRef {
        mcid: 5,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });

    let mut outer = StructElem::new(StructType::Span);
    outer.actual_text = Some("outer".to_string());
    outer.add_child(StructChild::StructElem(Box::new(inner)));

    let mut tree = StructTreeRoot::new();
    tree.add_root_element(outer);

    let idx = build_actualtext_index(&tree);
    assert_eq!(
        idx.mcid_to_actual_text
            .get(&(crate::structure::McidScope::Page(0), 5))
            .map(|s| &**s),
        Some("inner")
    );
    assert!(idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(0), 5)));
}

#[test]
fn test_actualtext_index_nested_outer_sibling_with_inner_subtree() {
    let mut inner = StructElem::new(StructType::Span);
    inner.actual_text = Some("I".to_string());
    inner.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });

    let mut outer = StructElem::new(StructType::Span);
    outer.actual_text = Some("O".to_string());
    outer.add_child(StructChild::StructElem(Box::new(inner)));
    outer.add_child(StructChild::MarkedContentRef {
        mcid: 1,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });

    let mut tree = StructTreeRoot::new();
    tree.add_root_element(outer);
    let idx = build_actualtext_index(&tree);

    assert_eq!(
        idx.mcid_to_actual_text
            .get(&(crate::structure::McidScope::Page(0), 0))
            .map(|s| &**s),
        Some("I")
    );
    assert_eq!(
        idx.mcid_to_actual_text
            .get(&(crate::structure::McidScope::Page(0), 1))
            .map(|s| &**s),
        Some("O")
    );
    assert!(idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(0), 0)));
    assert!(idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(0), 1)));
}

#[test]
fn test_actualtext_index_multi_page_first_page_emits_others_suppress() {
    let mut h1 = StructElem::new(StructType::H1);
    h1.actual_text = Some("Heading X".to_string());
    h1.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 1,
        scope: crate::structure::McidScope::Page(1),
    });
    h1.add_child(StructChild::MarkedContentRef {
        mcid: 1,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(h1);
    let idx = build_actualtext_index(&tree);
    assert!(idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(1), 0)));
    assert!(idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(0), 1)));
    assert_eq!(
        idx.mcid_to_actual_text
            .get(&(crate::structure::McidScope::Page(1), 0))
            .map(|s| &**s),
        Some("Heading X")
    );
    assert!(idx
        .suppress_only
        .contains(&(crate::structure::McidScope::Page(0), 1)));
    assert!(!idx
        .mcid_to_actual_text
        .contains_key(&(crate::structure::McidScope::Page(0), 1)));
}

#[test]
fn test_actualtext_index_multi_mcid_subtree() {
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some("expanded".to_string());
    for m in [7, 8, 9] {
        span.add_child(StructChild::MarkedContentRef {
            mcid: m,
            page: 0,
            scope: crate::structure::McidScope::Page(0),
        });
    }
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);
    let idx = build_actualtext_index(&tree);
    for m in [7, 8, 9] {
        assert!(idx
            .covered_mcids
            .contains(&(crate::structure::McidScope::Page(0), m)));
        assert_eq!(
            idx.mcid_to_actual_text
                .get(&(crate::structure::McidScope::Page(0), m))
                .map(|s| &**s),
            Some("expanded")
        );
    }
}

#[test]
fn test_actualtext_index_no_actualtext_yields_empty() {
    let mut p = StructElem::new(StructType::P);
    p.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(p);
    let idx = build_actualtext_index(&tree);
    assert!(idx.is_empty());
    assert!(idx.mcid_to_actual_text.is_empty());
    assert!(idx.covered_mcids.is_empty());
}

#[test]
fn test_actualtext_index_empty_actualtext_is_ignored() {
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some(String::new());
    span.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);
    let idx = build_actualtext_index(&tree);
    assert!(idx.is_empty());
}

#[test]
fn test_actualtext_index_no_descendant_mcid_drops_scope() {
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some("ghost".to_string());
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);
    let idx = build_actualtext_index(&tree);
    assert!(idx.is_empty());
}

#[test]
fn test_actualtext_index_figure_with_actualtext() {
    let mut fig = StructElem::new(StructType::Figure);
    fig.actual_text = Some("logo text".to_string());
    fig.add_child(StructChild::MarkedContentRef {
        mcid: 4,
        page: 2,
        scope: crate::structure::McidScope::Page(2),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(fig);
    let idx = build_actualtext_index(&tree);
    assert_eq!(
        idx.mcid_to_actual_text
            .get(&(crate::structure::McidScope::Page(2), 4))
            .map(|s| &**s),
        Some("logo text")
    );
}

#[test]
fn test_actualtext_index_cross_page_mcid_collision() {
    let mut h1 = StructElem::new(StructType::H1);
    h1.actual_text = Some("Heading".to_string());
    h1.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });
    let mut p = StructElem::new(StructType::P);
    p.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 1,
        scope: crate::structure::McidScope::Page(1),
    });

    let mut doc = StructElem::new(StructType::Document);
    doc.add_child(StructChild::StructElem(Box::new(h1)));
    doc.add_child(StructChild::StructElem(Box::new(p)));
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(doc);

    let idx = build_actualtext_index(&tree);
    assert!(idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(0), 0)));
    assert!(!idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(1), 0)));
    assert!(!idx
        .suppress_only
        .contains(&(crate::structure::McidScope::Page(1), 0)));
    assert_eq!(
        idx.mcid_to_actual_text
            .get(&(crate::structure::McidScope::Page(0), 0))
            .map(|s| &**s),
        Some("Heading")
    );
}

#[test]
fn two_forms_with_same_mcid_on_same_page_do_not_collide() {
    let form_a = crate::object::ObjectRef::new(100, 0);
    let form_b = crate::object::ObjectRef::new(101, 0);

    let mut span_a = StructElem::new(StructType::Span);
    span_a.actual_text = Some("X".to_string());
    span_a.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Form(form_a),
    });

    let mut span_b = StructElem::new(StructType::Span);
    span_b.actual_text = Some("Y".to_string());
    span_b.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Form(form_b),
    });

    let mut doc = StructElem::new(StructType::Document);
    doc.add_child(StructChild::StructElem(Box::new(span_a)));
    doc.add_child(StructChild::StructElem(Box::new(span_b)));
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(doc);

    let idx = build_actualtext_index(&tree);

    let key_a = (crate::structure::McidScope::Form(form_a), 0);
    let key_b = (crate::structure::McidScope::Form(form_b), 0);
    assert!(idx.covered_mcids.contains(&key_a));
    assert!(idx.covered_mcids.contains(&key_b));

    assert_eq!(idx.mcid_to_actual_text.get(&key_a).map(|s| &**s), Some("X"));
    assert_eq!(idx.mcid_to_actual_text.get(&key_b).map(|s| &**s), Some("Y"));
}

#[test]
fn actualtext_with_stm_form_resolves_to_form_scope() {
    let form_ref = crate::object::ObjectRef::new(42, 0);
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some("alt".to_string());
    span.add_child(StructChild::MarkedContentRef {
        mcid: 3,
        page: 0,
        scope: crate::structure::McidScope::Form(form_ref),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);

    let idx = build_actualtext_index(&tree);
    let key = (crate::structure::McidScope::Form(form_ref), 3);
    assert!(idx.covered_mcids.contains(&key));
    assert_eq!(idx.mcid_to_actual_text.get(&key).map(|s| &**s), Some("alt"));
    assert!(!idx
        .covered_mcids
        .contains(&(crate::structure::McidScope::Page(0), 3)));
}

#[test]
fn actualtext_with_stm_pattern_resolves_to_pattern_scope() {
    let pattern_ref = crate::object::ObjectRef::new(7, 0);
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some("dec".to_string());
    span.add_child(StructChild::MarkedContentRef {
        mcid: 1,
        page: 0,
        scope: crate::structure::McidScope::Pattern(pattern_ref),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);

    let idx = build_actualtext_index(&tree);
    let key = (crate::structure::McidScope::Pattern(pattern_ref), 1);
    assert!(idx.covered_mcids.contains(&key));
    assert_eq!(idx.mcid_to_actual_text.get(&key).map(|s| &**s), Some("dec"));
}

#[test]
fn pattern_with_actualtext_keys_under_pattern_scope() {
    let pat_a = crate::object::ObjectRef::new(70, 0);
    let pat_b = crate::object::ObjectRef::new(71, 0);

    let mut span_a = StructElem::new(StructType::Span);
    span_a.actual_text = Some("alpha".to_string());
    span_a.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Pattern(pat_a),
    });

    let mut span_b = StructElem::new(StructType::Span);
    span_b.actual_text = Some("beta".to_string());
    span_b.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Pattern(pat_b),
    });

    let mut doc = StructElem::new(StructType::Document);
    doc.add_child(StructChild::StructElem(Box::new(span_a)));
    doc.add_child(StructChild::StructElem(Box::new(span_b)));
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(doc);

    let idx = build_actualtext_index(&tree);
    let ka = (crate::structure::McidScope::Pattern(pat_a), 0);
    let kb = (crate::structure::McidScope::Pattern(pat_b), 0);
    assert_eq!(
        idx.mcid_to_actual_text.get(&ka).map(|s| &**s),
        Some("alpha")
    );
    assert_eq!(idx.mcid_to_actual_text.get(&kb).map(|s| &**s), Some("beta"));
}

#[test]
fn actualtext_without_stm_falls_back_to_page_scope() {
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some("plain".to_string());
    span.add_child(StructChild::MarkedContentRef {
        mcid: 5,
        page: 2,
        scope: crate::structure::McidScope::Page(2),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);

    let idx = build_actualtext_index(&tree);
    let key = (crate::structure::McidScope::Page(2), 5);
    assert!(idx.covered_mcids.contains(&key));
    assert_eq!(
        idx.mcid_to_actual_text.get(&key).map(|s| &**s),
        Some("plain")
    );
}

#[test]
fn malformed_mcr_dict_does_not_panic_in_builder() {
    let mut span = StructElem::new(StructType::Span);
    span.actual_text = Some("ghost".to_string());
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(span);
    let idx = build_actualtext_index(&tree);
    assert!(idx.is_empty());
}

#[test]
fn mixed_scopes_under_one_actualtext_use_per_namespace_rules() {
    let form_ref = crate::object::ObjectRef::new(50, 0);
    let mut outer = StructElem::new(StructType::Span);
    outer.actual_text = Some("alt".to_string());
    outer.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Page(0),
    });
    outer.add_child(StructChild::MarkedContentRef {
        mcid: 1,
        page: 1,
        scope: crate::structure::McidScope::Page(1),
    });
    outer.add_child(StructChild::MarkedContentRef {
        mcid: 0,
        page: 0,
        scope: crate::structure::McidScope::Form(form_ref),
    });
    let mut tree = StructTreeRoot::new();
    tree.add_root_element(outer);

    let idx = build_actualtext_index(&tree);

    let page0 = (crate::structure::McidScope::Page(0), 0);
    let page1 = (crate::structure::McidScope::Page(1), 1);
    let formk = (crate::structure::McidScope::Form(form_ref), 0);

    assert_eq!(
        idx.mcid_to_actual_text.get(&page0).map(|s| &**s),
        Some("alt")
    );
    assert!(idx.suppress_only.contains(&page1));
    assert!(!idx.mcid_to_actual_text.contains_key(&page1));
    assert_eq!(
        idx.mcid_to_actual_text.get(&formk).map(|s| &**s),
        Some("alt")
    );
}
