use super::common::{fixtures::*, session::*};
use super::*;
use agentshim_test_support::office::fixture as office_fixture;

#[test]
fn office_read_routes_containers_and_reports_invalid_input_over_stdio() {
    let fixture = tempfile::tempdir().expect("fixture");
    let cases = [(2, "sample.docx", "DOCX"), (3, "sample.doc", "DOC")];
    for (_, name, _) in cases {
        fs::copy(office_fixture(name), fixture.path().join(name)).expect("copy fixture");
    }
    fs::write(fixture.path().join("broken.docx"), "not a package").expect("fixture");
    let mut session = TestSession::start_at(fixture.path());
    session.send(&modern_request(1, "server/discover", empty_params()));
    assert_eq!(session.receive()["id"], 1);

    for (id, name, label) in cases {
        let response = session.call_tool(id, "read", json!({ "path": name }));
        assert_eq!(response["id"], id);
        assert_eq!(response["result"]["isError"], false, "{name}: {response}");
        let content = &response["result"]["content"][0];
        assert_eq!(content["type"], "text");
        let text = content["text"].as_str().expect("text response");
        assert!(text.starts_with(&format!("Office: {label} as Markdown")));
        assert!(text.contains("Office read fixture"), "{name}: {text}");
    }

    let response = session.call_tool(4, "read", json!({ "path": "broken.docx" }));
    assert_eq!(response["id"], 4);
    assert_eq!(response["result"]["isError"], true);
    assert_eq!(
        response["result"]["structuredContent"]["error"]["code"],
        "office_invalid"
    );
    session.close();
}
