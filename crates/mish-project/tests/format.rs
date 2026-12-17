// SPDX-License-Identifier: GPL-3.0-only
use mish_project::{LoadError, Project};

const HELLO: &str = include_str!("../../../examples/hello.mish");

#[test]
fn example_project_loads_and_roundtrips() {
    let p = Project::from_json(HELLO).unwrap();
    assert_eq!(p.comps.len(), 1);
    assert_eq!(
        p.to_json(),
        HELLO,
        "saving must reproduce the file byte for byte"
    );
}

#[test]
fn newer_schema_is_refused_clearly() {
    let err = Project::from_json(r#"{"schema": 99, "comps": [], "future_field": 1}"#).unwrap_err();
    assert!(matches!(err, LoadError::NewerSchema { found: 99 }), "{err}");
}

#[test]
fn bad_inputs_are_errors_not_panics() {
    for text in [
        "",
        "null",
        "{",
        r#"{"schema": 0}"#,
        r#"{"schema": -1, "comps": []}"#,
        r#"{"schema": 0, "comps": [{"id":"a","name":"A","width":0,"height":1,"frame_rate":[30,1],"duration_frames":1,"background":[0,0,0]}]}"#,
        r#"{"schema": 0, "comps": [{"id":"a","name":"A","width":8,"height":8,"frame_rate":[0,1],"duration_frames":1,"background":[0,0,0]}]}"#,
        r#"{"schema": 0, "comps": [{"id":"a","name":"A","width":8,"height":8,"frame_rate":[30,1],"duration_frames":0,"background":[0,0,0]}]}"#,
    ] {
        assert!(Project::from_json(text).is_err(), "accepted: {text}");
    }
}

#[test]
fn duplicate_ids_are_rejected() {
    let c = r#"{"id":"a","name":"A","width":8,"height":8,"frame_rate":[30,1],"duration_frames":1,"background":[0,0,0]}"#;
    let text = format!(r#"{{"schema": 0, "comps": [{c},{c}]}}"#);
    assert!(Project::from_json(&text).is_err());
}
