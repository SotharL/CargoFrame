use super::*;
use crate::model::Jira as JiraSettings;
use crate::payload::{Attachment, SCREENSHOT_TOKEN};
use crate::testkit::World;
use cargoframe_net::mock::{MockResponse, MockServer};
use cargoframe_safe::FailureKind;
use serde_json::json;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

fn cloud(server: &MockServer) -> JiraConnector {
    JiraConnector::new(JiraSettings {
        site_url: server.base(),
        auth: JiraAuth::ApiToken,
        email: "me@acme.com".into(),
        ..JiraSettings::default()
    })
}

fn server_connector(server: &MockServer) -> JiraConnector {
    JiraConnector::new(JiraSettings {
        site_url: server.base(),
        auth: JiraAuth::Pat,
        email: String::new(),
        ..JiraSettings::default()
    })
}

fn world() -> World {
    World::new().secret("jira", "token", "TOKEN")
}

fn payload() -> Payload {
    Payload {
        title: "Editor - main.rs".into(),
        image: Some(Attachment {
            name: "screenshot.png".into(),
            mime: "image/png".into(),
            data: vec![0x89, b'P', b'N', b'G', 1, 2, 3],
        }),
        still: None,
        files_zip: Some(Attachment {
            name: "files.zip".into(),
            mime: "application/zip".into(),
            data: vec![b'P', b'K', 3, 4],
        }),
        local: None,
        inline_files: Vec::new(),
        prompt: None,
        fields: vec![
            Field::choice("project", "PROJ", true),
            Field::choice("issuetype", "10001", true),
            Field::text("summary", "It crashes"),
        ],
        vars: Default::default(),
        react: false,
    }
}

/// A Jira that creates PROJ-1 and accepts attachments and comments.
fn happy() -> MockServer {
    MockServer::start(|req| match (req.method.as_str(), req.path()) {
        ("POST", "/rest/api/2/issue") => {
            MockResponse::json(201, json!({"id":"10","key":"PROJ-1","self":"x"}))
        }
        ("POST", p) if p.ends_with("/attachments") => MockResponse::json(200, json!([{"id":"1"}])),
        ("POST", p) if p.ends_with("/comment") => MockResponse::json(201, json!({"id":"5"})),
        ("GET", "/rest/api/2/myself") => MockResponse::json(
            200,
            json!({"displayName":"Jane Doe","emailAddress":"me@acme.com"}),
        ),
        // an issue that was there holds a screenshot of an earlier share
        ("GET", "/rest/api/2/issue/PROJ-99")
            if req.query_param("fields").as_deref() == Some("attachment") =>
        {
            MockResponse::json(
                200,
                json!({"fields":{"attachment":[{"filename":"screenshot.png"}]}}),
            )
        }
        _ => MockResponse::new(404),
    })
}

#[test]
fn field_shapes_follow_jiras_api() {
    let f = |key: &str, value: &str, kind: FieldKind, from_list: bool| Field {
        key: key.into(),
        value: value.into(),
        kind,
        from_list,
        update: None,
    };
    let s = |x: &Field, cloud| shape(x, cloud).unwrap();
    assert_eq!(
        s(&f("project", "PROJ", FieldKind::Choice, true), true),
        json!({"key":"PROJ"})
    );
    assert_eq!(
        s(&f("project", "10000", FieldKind::Choice, true), true),
        json!({"id":"10000"})
    );
    assert_eq!(
        s(&f("issuetype", "10001", FieldKind::Choice, true), true),
        json!({"id":"10001"})
    );
    assert_eq!(
        s(&f("issuetype", "Bug", FieldKind::Text, false), true),
        json!({"name":"Bug"})
    );
    assert_eq!(
        s(&f("priority", "2", FieldKind::Choice, true), true),
        json!({"id":"2"})
    );
    assert_eq!(
        s(
            &f("labels", "ui bug, crash,  ", FieldKind::MultiChoice, false),
            true
        ),
        json!(["ui-bug", "crash"])
    );
    assert_eq!(
        s(
            &f("components", "10,Backend", FieldKind::MultiChoice, true),
            true
        ),
        json!([{"id":"10"},{"name":"Backend"}])
    );
    assert_eq!(
        s(&f("assignee", "abc", FieldKind::Choice, true), true),
        json!({"accountId":"abc"})
    );
    assert_eq!(
        s(&f("assignee", "jdoe", FieldKind::Choice, true), false),
        json!({"name":"jdoe"})
    );
    assert_eq!(
        s(&f("parent", "PROJ-9", FieldKind::Text, false), true),
        json!({"key":"PROJ-9"})
    );
    assert_eq!(
        s(&f("summary", " a\n b \n", FieldKind::Text, false), true),
        json!("a b")
    );
    assert_eq!(
        s(
            &f("description", "line1\nline2\n\n", FieldKind::Text, false),
            true
        ),
        json!("line1\nline2")
    );
    // custom fields follow the info type
    assert_eq!(
        s(&f("customfield_1", "x", FieldKind::Text, false), true),
        json!("x")
    );
    assert_eq!(
        s(&f("customfield_2", "3,5", FieldKind::Number, false), true),
        json!(3.5)
    );
    assert_eq!(
        s(&f("customfield_3", "yes", FieldKind::Flag, false), true),
        json!(true)
    );
    assert_eq!(
        s(&f("customfield_3", "no", FieldKind::Flag, false), true),
        json!(false)
    );
    assert_eq!(
        s(&f("customfield_4", "Red", FieldKind::Choice, false), true),
        json!({"value":"Red"})
    );
    assert_eq!(
        s(&f("customfield_4", "42", FieldKind::Choice, true), true),
        json!({"id":"42"})
    );
    assert_eq!(
        s(
            &f("customfield_5", "A, B", FieldKind::MultiChoice, false),
            true
        ),
        json!([{"value":"A"},{"value":"B"}])
    );
    assert!(shape(&f("customfield_2", "abc", FieldKind::Number, false), true).is_err());
}

#[test]
fn a_long_multi_line_summary_is_made_acceptable() {
    let long = format!("first line\n{}", "x".repeat(400));
    let c = clean_summary(&long);
    assert!(!c.contains('\n'));
    assert_eq!(c.chars().count(), 255);
    assert!(c.ends_with('…'));
}

#[test]
fn creating_needs_a_project_and_an_issue_type_and_defaults_the_rest() {
    let mut p = payload();
    p.fields.retain(|f| f.key != "summary");
    p.prompt = Some("Steps:\n1. Click".into());
    let fields = build_fields(&p, true).unwrap();
    assert_eq!(fields["summary"], "Editor - main.rs");
    // a numbered line is written as Jira's own numbered list
    assert_eq!(fields["description"], "Steps:\n# Click");

    let mut p = payload();
    p.fields.retain(|f| f.key != "issuetype");
    let err = build_fields(&p, true).unwrap_err();
    assert!(
        err.message.contains("project and an issue type"),
        "{}",
        err.message
    );
    assert!(!err.kind.is_retryable());

    // empty values are left out
    let mut p = payload();
    p.fields.push(Field::text("environment", "  "));
    assert!(!build_fields(&p, true).unwrap().contains_key("environment"));
}

#[test]
fn issue_keys_are_checked() {
    for ok in ["PROJ-1", "AB_C-42", "x1-100"] {
        assert!(issue_key_ok(ok), "{ok}");
    }
    for bad in ["PROJ", "-1", "PROJ-", "PROJ-1a", "../x-1", "A B-1", ""] {
        assert!(!issue_key_ok(bad), "{bad}");
    }
}

#[test]
fn cloud_signs_in_with_basic_and_server_with_bearer() {
    let server = happy();
    let w = world();
    let msg = w.with("jira", |ctx| cloud(&server).test(ctx)).unwrap();
    assert!(msg.contains("Jane Doe"), "{msg}");
    let req = &server.requests()[0];
    assert_eq!(
        req.header("authorization"),
        Some(format!("Basic {}", STANDARD.encode("me@acme.com:TOKEN")).as_str())
    );
    assert_eq!(req.header("accept"), Some("application/json"));

    let server = happy();
    w.with("jira", |ctx| server_connector(&server).test(ctx))
        .unwrap();
    assert_eq!(
        server.requests()[0].header("authorization"),
        Some("Bearer TOKEN")
    );
}

#[test]
fn without_a_token_nothing_is_sent() {
    let server = happy();
    let w = World::new();
    assert_eq!(
        w.with("jira", |ctx| cloud(&server).status(ctx)),
        Status::Disconnected
    );
    let err = w.with("jira", |ctx| cloud(&server).test(ctx)).unwrap_err();
    assert_eq!(err.kind, FailureKind::ConnectorUnavailable);
    assert!(server.requests().is_empty());
    let w = world();
    assert_eq!(
        w.with("jira", |ctx| cloud(&server).status(ctx)),
        Status::Connected
    );
    w.with("jira", |ctx| cloud(&server).disconnect(ctx));
    assert_eq!(
        w.with("jira", |ctx| cloud(&server).status(ctx)),
        Status::Disconnected
    );
}

#[test]
fn a_share_creates_the_issue_then_attaches_the_screenshot_and_the_zip() {
    let server = happy();
    let w = world();
    let out = w
        .with("jira", |ctx| cloud(&server).send(ctx, &payload()))
        .unwrap();
    assert_eq!(out.summary, "Created PROJ-1");
    assert_eq!(
        out.url.as_deref(),
        Some(format!("{}/browse/PROJ-1", server.base()).as_str())
    );

    let create = &server.requests_to("/rest/api/2/issue")[0];
    assert_eq!(
        create.json(),
        json!({"fields":{"project":{"key":"PROJ"},"issuetype":{"id":"10001"},"summary":"It crashes"}})
    );
    let attach = server.requests_to("/rest/api/2/issue/PROJ-1/attachments");
    assert_eq!(attach.len(), 2);
    for a in &attach {
        assert_eq!(a.header("x-atlassian-token"), Some("no-check"));
        assert!(a
            .header("content-type")
            .unwrap()
            .starts_with("multipart/form-data"));
        assert!(a.text().contains("name=\"file\""));
    }
    assert!(attach[0].text().contains("filename=\"screenshot.png\""));
    assert!(attach[0]
        .body
        .windows(7)
        .any(|w| w == [0x89, b'P', b'N', b'G', 1, 2, 3]));
    assert!(attach[1].text().contains("filename=\"files.zip\""));
}

#[test]
fn a_picture_taken_from_a_recording_is_attached_beside_it() {
    let server = happy();
    let w = world();
    let mut p = payload();
    p.still = p.image.take();
    p.image = Some(Attachment {
        name: "recording.mp4".into(),
        mime: "video/mp4".into(),
        data: vec![0, 0, 0, 24],
    });
    w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    let attach = server.requests_to("/rest/api/2/issue/PROJ-1/attachments");
    let names: Vec<bool> = ["recording.mp4", "screenshot.png", "files.zip"]
        .iter()
        .enumerate()
        .map(|(i, n)| attach[i].text().contains(&format!("filename=\"{n}\"")))
        .collect();
    assert_eq!(attach.len(), 3);
    assert_eq!(names, [true, true, true]);
}

#[test]
fn a_retry_after_a_failed_upload_does_not_create_a_second_issue() {
    let attempts = Arc::new(AtomicU32::new(0));
    let a2 = attempts;
    let server = MockServer::start(move |req| match (req.method.as_str(), req.path()) {
        ("POST", "/rest/api/2/issue") => MockResponse::json(201, json!({"key":"PROJ-7"})),
        ("POST", p) if p.ends_with("/attachments") => {
            // the second upload (the zip) fails once
            if req.text().contains("files.zip") && a2.fetch_add(1, Ordering::SeqCst) == 0 {
                MockResponse::new(503)
            } else {
                MockResponse::json(200, json!([]))
            }
        }
        _ => MockResponse::new(404),
    });
    let w = world();
    let err = w
        .with("jira", |ctx| cloud(&server).send(ctx, &payload()))
        .unwrap_err();
    assert_eq!(err.kind, FailureKind::Server(503));
    assert!(
        err.message
            .starts_with("The issue PROJ-7 was created, but could not attach files.zip"),
        "{}",
        err.message
    );

    // same share again with the same progress: continues, creates nothing
    let out = w
        .with("jira", |ctx| cloud(&server).send(ctx, &payload()))
        .unwrap();
    assert_eq!(out.summary, "Created PROJ-7");
    assert_eq!(server.requests_to("/rest/api/2/issue").len(), 1);
    // the screenshot was uploaded once, the zip twice (failed, then done)
    let uploads = server.requests_to("/rest/api/2/issue/PROJ-7/attachments");
    let shots = uploads
        .iter()
        .filter(|r| r.text().contains("screenshot.png"))
        .count();
    let zips = uploads
        .iter()
        .filter(|r| r.text().contains("files.zip"))
        .count();
    assert_eq!((shots, zips), (1, 2));
}

#[test]
fn naming_an_existing_issue_adds_a_comment_and_attachments_only() {
    let server = happy();
    let w = world();
    let mut p = payload();
    p.fields = vec![
        Field::text("issue", "PROJ-99"),
        Field::text("description", &format!("See {SCREENSHOT_TOKEN}")),
    ];
    let out = w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    assert_eq!(out.summary, "Added to PROJ-99");
    assert!(server.requests_to("/rest/api/2/issue").is_empty());
    // the issue holds a screenshot.png already: this one is screenshot-2.png, in the text and
    // attached, so the text shows the new picture (#135)
    let comment = &server.requests_to("/rest/api/2/issue/PROJ-99/comment")[0];
    assert_eq!(
        comment.json(),
        json!({"body":"See !screenshot-2.png|width=100%!"})
    );
    let uploads = server.requests_to("/rest/api/2/issue/PROJ-99/attachments");
    assert_eq!(uploads.len(), 2);
    assert!(uploads[0].text().contains("filename=\"screenshot-2.png\""));

    // a bad key is refused before anything is sent
    let server = happy();
    p.fields = vec![Field::text("issue", "../../x")];
    let err = w
        .with("jira", |ctx| cloud(&server).send(ctx, &p))
        .unwrap_err();
    assert!(err.message.contains("not an issue key"));
    assert!(server.requests().is_empty());
}

fn updating() -> MockServer {
    MockServer::start(|req| match (req.method.as_str(), req.path()) {
        ("GET", "/rest/api/2/issue/PROJ-99") => MockResponse::json(
            200,
            json!({"fields":{"description":"First seen on Monday","customfield_1":2.0}}),
        ),
        ("PUT", "/rest/api/2/issue/PROJ-99") => MockResponse::new(204),
        ("POST", "/rest/api/2/issue/PROJ-99/votes") => MockResponse::text(404, "own issue"),
        ("POST", p) if p.ends_with("/attachments") => MockResponse::json(200, json!([{"id":"1"}])),
        ("POST", p) if p.ends_with("/comment") => MockResponse::json(201, json!({"id":"5"})),
        _ => MockResponse::new(404),
    })
}

fn how(key: &str, value: &str, update: Update) -> Field {
    let mut f = Field::text(key, value);
    f.update = Some(update);
    f
}

#[test]
fn an_update_fills_only_the_empty_fields_it_is_told_to() {
    // #126: the assignee is there and stays, the priority and the team are empty and filled
    let server = MockServer::start(|req| match (req.method.as_str(), req.path()) {
        ("GET", "/rest/api/2/field") => MockResponse::json(
            200,
            json!([
                {"id":"customfield_10001","name":"Team","custom":true,"clauseNames":["cf[10001]","Team"],"schema":{"custom":"com.atlassian.jira.plugin.system.customfieldtypes:atlassian-team"}}
            ]),
        ),
        ("GET", "/rest/api/2/issue/PROJ-99") => MockResponse::json(
            200,
            json!({"fields":{"assignee":{"accountId":"jane"},"priority":null,"customfield_10001":null}}),
        ),
        ("PUT", "/rest/api/2/issue/PROJ-99") => MockResponse::new(204),
        ("POST", p) if p.ends_with("/attachments") => MockResponse::json(200, json!([{"id":"1"}])),
        _ => MockResponse::new(404),
    });
    let w = world();
    let mut p = payload();
    let mut team = Field::choice("team", "t-7", true);
    team.update = Some(Update::IfEmpty);
    p.fields = vec![
        Field::text("issue", "PROJ-99"),
        how("assignee", "me-id", Update::IfEmpty),
        how("priority", "High", Update::IfEmpty),
        team,
    ];
    w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    let read = server
        .requests_to("/rest/api/2/issue/PROJ-99")
        .into_iter()
        .find(|r| r.method == "GET" && r.query_param("fields").as_deref() != Some("attachment"))
        .unwrap();
    assert_eq!(
        read.query_param("fields").as_deref(),
        Some("assignee,priority,customfield_10001")
    );
    let put = server
        .requests_to("/rest/api/2/issue/PROJ-99")
        .into_iter()
        .find(|r| r.method == "PUT")
        .unwrap();
    assert_eq!(
        put.json(),
        json!({"fields": {"priority": {"name": "High"}, "customfield_10001": "t-7"}})
    );
}

#[test]
fn an_update_does_to_each_field_what_its_mapping_says() {
    let server = updating();
    let w = world();
    let mut p = payload();
    p.react = true;
    let labels = how("labels", "crash, ui", Update::Add);
    p.fields = vec![
        Field::text("issue", "PROJ-99"),
        how("summary", "It crashes again", Update::Replace),
        how(
            "description",
            "Seen again today\nand more",
            Update::AppendLine,
        ),
        labels,
        how("customfield_1", "", Update::Increment),
        how("priority", "High", Update::Skip),
        Field::text("comment", "Still there"),
    ];
    let out = w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    assert_eq!(out.summary, "Updated PROJ-99");
    // nothing created; what is added below or counted is read first, only those fields
    assert!(server.requests_to("/rest/api/2/issue").is_empty());
    let reads = server.requests_to("/rest/api/2/issue/PROJ-99");
    assert_eq!(
        reads[0].query_param("fields").as_deref(),
        Some("attachment")
    );
    let read = &reads[1];
    assert_eq!(read.method, "GET");
    assert_eq!(
        read.query_param("fields").as_deref(),
        Some("description,customfield_1")
    );
    let put = server
        .requests_to("/rest/api/2/issue/PROJ-99")
        .into_iter()
        .find(|r| r.method == "PUT")
        .unwrap();
    assert_eq!(
        put.json(),
        json!({
            "fields": {
                "summary": "It crashes again",
                "description": "First seen on Monday\n\nSeen again today",
                "customfield_1": 3.0
            },
            "update": {"labels": [{"add": "crash"}, {"add": "ui"}]}
        })
    );
    let comment = &server.requests_to("/rest/api/2/issue/PROJ-99/comment")[0];
    assert_eq!(comment.json(), json!({"body":"Still there"}));
    // the vote was refused (your own issue): said, the share still went
    assert_eq!(
        server.requests_to("/rest/api/2/issue/PROJ-99/votes").len(),
        1
    );
    assert!(
        out.notes.iter().any(|n| n.contains("vote")),
        "{:?}",
        out.notes
    );
}

#[test]
fn a_new_issue_gets_its_comment_and_no_comment_field() {
    let server = happy();
    let w = world();
    let mut p = payload();
    p.react = true;
    p.fields.push(Field::text("comment", "Found while testing"));
    let out = w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    assert_eq!(out.summary, "Created PROJ-1");
    let create = &server.requests_to("/rest/api/2/issue")[0];
    assert!(create.json()["fields"].get("comment").is_none());
    let comment = &server.requests_to("/rest/api/2/issue/PROJ-1/comment")[0];
    assert_eq!(comment.json(), json!({"body":"Found while testing"}));
    // no vote on an issue just created
    assert!(server
        .requests_to("/rest/api/2/issue/PROJ-1/votes")
        .is_empty());
}

#[test]
fn service_errors_become_failures_with_the_jira_message() {
    let w = world();
    let server = MockServer::start(|_| {
        MockResponse::json(
            400,
            json!({"errorMessages":[],"errors":{"summary":"You must specify a summary of the issue."}}),
        )
    });
    let err = w
        .with("jira", |ctx| cloud(&server).send(ctx, &payload()))
        .unwrap_err();
    assert_eq!(err.kind, FailureKind::Rejected(400));
    assert!(
        err.message.contains("You must specify a summary"),
        "{}",
        err.message
    );
    assert!(w.progress.get("jira.issue").is_none());

    let server = MockServer::start(|_| MockResponse::new(401));
    let err = w
        .with("jira", |ctx| cloud(&server).send(ctx, &payload()))
        .unwrap_err();
    assert_eq!(err.kind, FailureKind::AuthExpired);

    let server = MockServer::start(|_| MockResponse::new(429).header("Retry-After", "9"));
    let err = w.with("jira", |ctx| cloud(&server).test(ctx)).unwrap_err();
    assert_eq!(err.kind, FailureKind::Throttled(429));
    assert_eq!(err.retry_after, Some(std::time::Duration::from_secs(9)));
}

#[test]
fn the_dropdown_lists_are_read_from_the_right_endpoints() {
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/project/search" => MockResponse::json(
            200,
            json!({"values":[{"key":"PROJ","name":"Project"},{"key":"OPS","name":"Operations"}]}),
        ),
        "/rest/api/2/issuetype" => MockResponse::json(
            200,
            json!([{"id":"1","name":"Bug"},{"id":"2","name":"Task"},{"id":"3","name":"Sub-task","subtask":true}]),
        ),
        "/rest/api/2/priority" => MockResponse::json(200, json!([{"id":"1","name":"High"}])),
        "/rest/api/2/label" => MockResponse::json(200, json!({"values":["ui","crash"]})),
        // a project's own issue types (#82): OOPSIES has two of its own
        "/rest/api/2/project/OOP" => MockResponse::json(
            200,
            json!({"key":"OOP","issueTypes":[{"id":"20","name":"Oopsie"},{"id":"21","name":"Big oof"},{"id":"22","name":"Sub-oof","subtask":true}]}),
        ),
        "/rest/api/2/project/PROJ/components" => {
            MockResponse::json(200, json!([{"id":"10","name":"Backend"}]))
        }
        "/rest/api/2/project/PROJ/versions" => MockResponse::json(
            200,
            json!([{"id":"7","name":"1.0"},{"id":"8","name":"0.9","archived":true}]),
        ),
        "/rest/api/2/user/assignable/search" => MockResponse::json(
            200,
            json!([{"accountId":"a1","displayName":"Ann","active":true},{"accountId":"a2","displayName":"Gone","active":false}]),
        ),
        "/rest/api/2/search/jql" => MockResponse::json(
            200,
            json!({"issues":[{"key":"PROJ-5","fields":{"summary":"Crash on save"}}]}),
        ),
        // what Jira suggests for a field, as its search box does: the field it was asked for
        "/rest/api/2/jql/autocompletedata/suggestions" => {
            let field = req.query_param("fieldName").unwrap_or_default();
            MockResponse::json(
                200,
                json!({"results":[{"value":format!("\"{field}\""),"displayName":format!("<b>{field}</b>")}]}),
            )
        }
        _ => MockResponse::new(404),
    });
    let w = world();
    let list = |name: &str| {
        w.with("jira", |ctx| cloud(&server).options(ctx, name))
            .unwrap()
    };
    let pairs = |v: Vec<OptionItem>| {
        v.into_iter()
            .map(|o| (o.value, o.label))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pairs(list("projects")),
        vec![
            ("PROJ".into(), "Project (PROJ)".into()),
            ("OPS".into(), "Operations (OPS)".into())
        ]
    );
    assert_eq!(
        pairs(list("issue_types")),
        // sub-tasks too, now that a parent can be picked (#136)
        vec![
            ("1".into(), "Bug".into()),
            ("2".into(), "Task".into()),
            ("3".into(), "Sub-task".into())
        ]
    );
    assert_eq!(
        pairs(list("issue_types:OOP")),
        vec![
            ("20".into(), "Oopsie".into()),
            ("21".into(), "Big oof".into()),
            ("22".into(), "Sub-oof".into())
        ]
    );
    assert_eq!(pairs(list("priorities")), vec![("1".into(), "High".into())]);
    assert_eq!(
        pairs(list("labels")),
        vec![("ui".into(), "ui".into()), ("crash".into(), "crash".into())]
    );
    assert_eq!(
        pairs(list("components:PROJ")),
        vec![("10".into(), "Backend".into())]
    );
    assert_eq!(
        pairs(list("versions:PROJ")),
        vec![("7".into(), "1.0".into())]
    );
    assert_eq!(
        pairs(list("assignable_users:PROJ")),
        vec![(ME.into(), "Me".into()), ("a1".into(), "Ann".into())]
    );
    assert_eq!(
        pairs(list("recent_issues")),
        vec![("PROJ-5".into(), "PROJ-5  Crash on save".into())]
    );

    // searched as typed: labels, components (the project's, or any before a project is known),
    // and any field's values, a custom labels field by its key
    let found = |name: &str| {
        pairs(list(name))
            .into_iter()
            .map(|(v, _)| v)
            .collect::<Vec<_>>()
    };
    assert_eq!(found("labels?cr"), vec!["labels"]);
    assert_eq!(found("components?back"), vec!["component"]);
    assert_eq!(found("components:PROJ?BACK"), vec!["10"]);
    assert!(found("components:PROJ?front").is_empty());
    assert_eq!(found("suggestions:customfield_10050?ga"), vec!["cf[10050]"]);
    // a list that needs a project says so; unknown lists are named
    let err = w
        .with("jira", |ctx| cloud(&server).options(ctx, "versions"))
        .unwrap_err();
    assert!(err.message.contains("versions:PROJ"));
    let err = w
        .with("jira", |ctx| cloud(&server).options(ctx, "nope"))
        .unwrap_err();
    assert!(err.message.contains("no list called"));
    // the project key cannot break out of the path
    let err = w
        .with("jira", |ctx| {
            cloud(&server).options(ctx, "components:../../x")
        })
        .unwrap_err();
    assert!(err.message.contains("not a project key"), "{}", err.message);
    assert!(server.requests().iter().all(|r| !r.path().contains("..")));
}

#[test]
fn server_uses_the_old_project_list_search_and_user_names() {
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/project/search" => MockResponse::new(404),
        "/rest/api/2/project" => MockResponse::json(200, json!([{"key":"OLD","name":"Old"}])),
        "/rest/api/2/user/assignable/search" => {
            MockResponse::json(200, json!([{"name":"jdoe","displayName":"J Doe"}]))
        }
        "/rest/api/2/search" => MockResponse::json(200, json!({"issues":[]})),
        _ => MockResponse::new(404),
    });
    let w = world();
    let c = server_connector(&server);
    let projects = w.with("jira", |ctx| c.options(ctx, "projects")).unwrap();
    assert_eq!(projects[0].value, "OLD");
    let users = w
        .with("jira", |ctx| c.options(ctx, "assignable_users:OLD"))
        .unwrap();
    // "Me" first, then the people found
    assert_eq!(users[0].value, ME);
    assert_eq!(users[1].value, "jdoe");
    assert!(w
        .with("jira", |ctx| c.options(ctx, "recent_issues"))
        .unwrap()
        .is_empty());
    assert!(!server.requests_to("/rest/api/2/search").is_empty());
}

#[test]
fn people_are_searched_for_what_is_typed_anyone_or_in_a_project() {
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/user/search"
        | "/rest/api/2/user/assignable/search"
        | "/rest/api/2/users/search" => MockResponse::json(
            200,
            json!([
                {"accountId":"a1","displayName":"Ana Lopez","emailAddress":"ana@x.io","accountType":"atlassian"},
                {"accountId":"bot","displayName":"Automation","accountType":"app"},
                {"accountId":"old","displayName":"Gone","accountType":"atlassian","active":false}
            ]),
        ),
        _ => MockResponse::new(404),
    });
    let w = world();
    let c = cloud(&server);
    let found = w.with("jira", |ctx| c.options(ctx, "users?ana")).unwrap();
    // what is typed goes to Jira; apps and people gone are left out; "Me" only when it matches
    assert_eq!(
        found.iter().map(|o| o.value.as_str()).collect::<Vec<_>>(),
        ["a1"]
    );
    assert_eq!(found[0].label, "Ana Lopez (ana@x.io)");
    assert_eq!(
        server.requests_to("/rest/api/2/user/search")[0]
            .query_param("query")
            .as_deref(),
        Some("ana")
    );
    // nothing typed: Me alone (the first page of a site of thousands helps nobody)
    let first = w.with("jira", |ctx| c.options(ctx, "users")).unwrap();
    assert_eq!(pairs(first), vec![(ME.into(), "Me".into())]);
    assert!(server.requests_to("/rest/api/2/users/search").is_empty());
    // in a project: who can be assigned there
    w.with("jira", |ctx| c.options(ctx, "assignable_users:CF?an"))
        .unwrap();
    let r = &server.requests_to("/rest/api/2/user/assignable/search")[0];
    assert_eq!(r.query_param("project").as_deref(), Some("CF"));
    assert_eq!(r.query_param("query").as_deref(), Some("an"));
    // Jira filters a range of users for who can be assigned: the widest range is asked
    assert_eq!(r.query_param("maxResults").as_deref(), Some("1000"));
    // without a project key it searches everyone instead of failing
    assert!(w
        .with("jira", |ctx| c.options(ctx, "assignable_users?an"))
        .is_ok());
}

#[test]
fn teams_are_searched_through_the_team_field() {
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/field" => MockResponse::json(
            200,
            json!([
                {"id":"summary","clauseNames":["summary"]},
                {"id":"customfield_10001","clauseNames":["cf[10001]","Team"],
                 "schema":{"custom":"com.atlassian.jira.plugin.system.customfieldtypes:atlassian-team"}}
            ]),
        ),
        "/rest/api/2/jql/autocompletedata/suggestions" => MockResponse::json(
            200,
            json!({"results":[{"value":"36885b3c-1bf0","displayName":"<b>Pla</b>tform &amp; tools"}]}),
        ),
        _ => MockResponse::new(404),
    });
    let w = world();
    let c = cloud(&server);
    let teams = w.with("jira", |ctx| c.options(ctx, "teams?pla")).unwrap();
    assert_eq!(teams.len(), 1);
    assert_eq!(teams[0].value, "36885b3c-1bf0");
    assert_eq!(teams[0].label, "Platform & tools");
    let r = &server.requests_to("/rest/api/2/jql/autocompletedata/suggestions")[0];
    assert_eq!(r.query_param("fieldName").as_deref(), Some("cf[10001]"));
    assert_eq!(r.query_param("fieldValue").as_deref(), Some("pla"));
}

#[test]
fn the_team_field_is_atlassians_own_and_several_words_still_find_a_team() {
    let server = MockServer::start(|req| match req.path() {
        // Tempo's team field comes first on this site
        "/rest/api/2/field" => MockResponse::json(
            200,
            json!([
                {"id":"customfield_9","clauseNames":["cf[9]","Tempo Team"],
                 "schema":{"custom":"com.tempoplugin.tempo-teams:team.customfield"}},
                {"id":"customfield_10001","clauseNames":["cf[10001]","Team[Team]"],
                 "schema":{"custom":"com.atlassian.jira.plugin.system.customfieldtypes:atlassian-team"}}
            ]),
        ),
        "/rest/api/2/jql/autocompletedata/suggestions" => {
            match req.query_param("fieldValue").as_deref() {
                Some("front") => MockResponse::json(
                    200,
                    json!({"results":[
                        {"value":"t1","displayName":"Front-end (web)"},
                        {"value":"t2","displayName":"Front-end (mobile)"}
                    ]}),
                ),
                _ => MockResponse::json(200, json!({"results":[]})),
            }
        }
        _ => MockResponse::new(404),
    });
    let w = world();
    let c = cloud(&server);
    let teams = w
        .with("jira", |ctx| c.options(ctx, "teams?web front"))
        .unwrap();
    assert_eq!(pairs(teams), vec![("t1".into(), "Front-end (web)".into())]);
    let asked = server.requests_to("/rest/api/2/jql/autocompletedata/suggestions");
    assert!(asked
        .iter()
        .all(|r| r.query_param("fieldName").as_deref() == Some("cf[10001]")));
}

#[test]
fn issues_to_update_are_the_projects_found_by_key_or_words() {
    assert_eq!(
        issues_jql(Some("OOP"), ""),
        "project = \"OOP\" AND (reporter = currentUser() OR assignee = currentUser() OR issue in issueHistory()) ORDER BY updated DESC"
    );
    assert_eq!(
        issues_jql(Some("OOP"), "oop-12"),
        "project = \"OOP\" AND key = \"OOP-12\" ORDER BY updated DESC"
    );
    assert_eq!(
        issues_jql(Some("OOP"), "12"),
        "project = \"OOP\" AND key = \"OOP-12\" ORDER BY updated DESC"
    );
    // Lucene's signs and quotes cannot break out of the string
    assert_eq!(
        issues_jql(None, "crash \" OR 1=1 (save)"),
        "summary ~ \"crash OR 1 1 save*\" ORDER BY updated DESC"
    );
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/search/jql" => MockResponse::json(
            200,
            json!({"issues":[{"key":"OOP-3","fields":{"summary":"Big oof"}}]}),
        ),
        _ => MockResponse::new(404),
    });
    let w = world();
    let found = w
        .with("jira", |ctx| {
            cloud(&server).options(ctx, "recent_issues:OOP?oof")
        })
        .unwrap();
    assert_eq!(
        pairs(found),
        vec![("OOP-3".into(), "OOP-3  Big oof".into())]
    );
    let jql = server.requests_to("/rest/api/2/search/jql")[0].query_param("jql");
    assert_eq!(
        jql.as_deref(),
        Some("project = \"OOP\" AND summary ~ \"oof*\" ORDER BY updated DESC")
    );
}

#[test]
fn me_as_the_assignee_is_the_person_signed_in() {
    let server = MockServer::start(|req| match (req.method.as_str(), req.path()) {
        ("GET", "/rest/api/2/myself") => MockResponse::json(200, json!({"accountId":"me-42"})),
        ("POST", "/rest/api/2/issue") => MockResponse::json(201, json!({"key":"PROJ-1"})),
        ("POST", p) if p.ends_with("/attachments") => MockResponse::json(200, json!([{"id":"1"}])),
        _ => MockResponse::new(404),
    });
    let w = world();
    let mut p = payload();
    p.fields.push(Field::text("assignee", ME));
    w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    let create = &server.requests_to("/rest/api/2/issue")[0];
    assert_eq!(
        create.json()["fields"]["assignee"],
        json!({"accountId":"me-42"})
    );
    // no "Me": nobody is asked who they are
    let server2 = happy();
    w.with("jira", |ctx| cloud(&server2).send(ctx, &payload()))
        .unwrap();
    assert!(server2.requests_to("/rest/api/2/myself").is_empty());
}

#[test]
fn the_description_names_every_field_and_list() {
    let d = JiraConnector::new(JiraSettings::default()).describe();
    assert!(d.fields.iter().any(|f| f.key == "issue"));
    // every field's suggested list exists
    for f in &d.fields {
        if let Some(l) = f.list {
            assert!(d.lists.iter().any(|x| x.id == l), "{} -> {l}", f.key);
        }
    }
}

#[test]
fn the_description_is_written_in_jiras_own_markup() {
    let mut p = payload();
    p.fields.retain(|f| f.key != "description");
    p.fields.push(Field::text(
        "description",
        "**Crash** on _save_ with `NullPointer`\n- first\n- second\n> seen twice\n__urgent__",
    ));
    let fields = build_fields(&p, true).unwrap();
    assert_eq!(
        fields["description"],
        "*Crash* on _save_ with {{NullPointer}}\n* first\n* second\n{quote}\nseen twice\n{quote}\n+urgent+"
    );
    // the summary stays one plain line, marks and all
    let mut p = payload();
    p.fields.retain(|f| f.key != "summary");
    p.fields.push(Field::text("summary", "**not** formatted"));
    assert_eq!(
        build_fields(&p, true).unwrap()["summary"],
        "**not** formatted"
    );
}

#[test]
fn the_recording_and_the_screenshot_show_in_a_table_of_the_description() {
    let mut p = payload();
    // a recording, with a frame of it as the screenshot
    p.still = p.image.take();
    p.image = Some(Attachment {
        name: "recording.mp4".into(),
        mime: "video/mp4".into(),
        data: vec![0, 0],
    });
    p.fields.push(Field::text(
        "description",
        "| Repro | Highlight |\n| --- | --- |\n| {{capture.recording}} | {{capture.screenshot}} |",
    ));
    // across the width of the text, as tall as its own shape: Cloud reads `|width=100%` in a cell
    // (Atlassian's wiki converter); Data Center's tables would end the cell at the `|`
    let fields = build_fields(&p, true).unwrap();
    assert_eq!(
        fields["description"],
        "||Repro||Highlight||\n|!recording.mp4|width=100%!|!screenshot.png|width=100%!|"
    );
    assert_eq!(
        build_fields(&p, false).unwrap()["description"],
        "||Repro||Highlight||\n|!recording.mp4!|!screenshot.png!|"
    );
    // a screenshot capture has no recording: its place stays empty
    let mut p = payload();
    p.fields.push(Field::text(
        "description",
        "See {{capture.screenshot}} and {{capture.recording}}.",
    ));
    assert_eq!(
        build_fields(&p, true).unwrap()["description"],
        "See !screenshot.png|width=100%! and ."
    );
}

#[test]
fn the_fields_jira_needs_for_an_issue_type() {
    // Jira Cloud's answer: `fields`, each with `fieldId`
    let cloud_answer = json!({"maxResults":200,"startAt":0,"total":6,"fields":[
        {"required":true,"name":"Summary","fieldId":"summary","hasDefaultValue":false},
        {"required":true,"name":"Issue Type","fieldId":"issuetype","hasDefaultValue":false},
        {"required":true,"name":"Project","fieldId":"project","hasDefaultValue":false},
        {"required":true,"name":"Reporter","fieldId":"reporter","hasDefaultValue":true},
        {"required":true,"name":"Component/s","fieldId":"components","hasDefaultValue":false},
        {"required":false,"name":"Labels","fieldId":"labels","hasDefaultValue":false}
    ]});
    let pairs = |v: Vec<OptionItem>| {
        v.into_iter()
            .map(|o| (o.value, o.label))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pairs(required_fields(&cloud_answer)),
        vec![
            ("summary".to_string(), "Summary".to_string()),
            ("components".to_string(), "Component/s".to_string())
        ]
    );
    // Server and Data Center: `values`, a custom field
    let server_answer = json!({"values":[
        {"required":true,"name":"Severity","fieldId":"customfield_10042","hasDefaultValue":false}
    ],"isLast":true});
    assert_eq!(
        pairs(required_fields(&server_answer)),
        vec![("customfield_10042".to_string(), "Severity".to_string())]
    );
    assert!(required_fields(&json!({})).is_empty());
}

#[test]
fn the_required_list_asks_jira_for_the_project_and_issue_type() {
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/issue/createmeta/PROJ/issuetypes/10001" => MockResponse::json(
            200,
            json!({"fields":[{"required":true,"name":"Component/s","fieldId":"components","hasDefaultValue":false}]}),
        ),
        _ => MockResponse::new(404),
    });
    let w = world();
    let got = w
        .with("jira", |ctx| {
            cloud(&server).options(ctx, "required:PROJ/10001")
        })
        .unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].value, "components");
    // nothing but a key and a number reaches the address
    for bad in [
        "required",
        "required:PROJ",
        "required:PR J/1",
        "required:PROJ/../1",
        "required:../x/1",
    ] {
        assert!(
            w.with("jira", |ctx| cloud(&server).options(ctx, bad))
                .is_err(),
            "{bad}"
        );
    }
}

#[test]
fn the_answer_of_a_real_jira_cloud_needs_nothing_more_for_a_task() {
    // skeletonpatch.atlassian.net, project KAN (team-managed), Task, 25 Nov 2026: the required
    // fields as Jira Cloud gave them, without `hasDefaultValue` on the reporter
    let task = json!({"total":18,"startAt":0,"maxResults":200,"fields":[
        {"fieldId":"assignee","name":"Assignee","required":false,"schema":{"type":"user"}},
        {"fieldId":"issuetype","name":"Issue Type","required":true,"schema":{"type":"issuetype"}},
        {"fieldId":"project","name":"Project","required":true,"schema":{"type":"project"}},
        {"fieldId":"reporter","name":"Reporter","required":true,"schema":{"type":"user"}},
        {"fieldId":"summary","name":"Summary","required":true,"schema":{"type":"string"}}
    ]});
    let ids: Vec<String> = required_fields(&task)
        .into_iter()
        .map(|o| o.value)
        .collect();
    // the summary is left for the window, which knows the connector always fills it
    assert_eq!(ids, vec!["summary".to_string()]);
    // its Subtask needs a parent
    let subtask = json!({"fields":[
        {"fieldId":"parent","name":"Parent","required":true,"schema":{"type":"issuelink"}},
        {"fieldId":"reporter","name":"Reporter","required":true,"schema":{"type":"user"}}
    ]});
    let ids: Vec<String> = required_fields(&subtask)
        .into_iter()
        .map(|o| o.value)
        .collect();
    assert_eq!(ids, vec!["parent".to_string()]);
}

#[test]
fn data_center_oauth_signs_in_through_the_incoming_link_with_pkce_then_uses_the_token() {
    let server = MockServer::start(|req| match req.path() {
        "/rest/oauth2/latest/token" => MockResponse::json(
            200,
            json!({"access_token":"DCAT","refresh_token":"DCRT","token_type":"bearer","expires_in":7200}),
        ),
        "/rest/api/2/myself" => MockResponse::json(200, json!({"displayName":"Jane Doe"})),
        _ => MockResponse::new(404),
    });
    let c = JiraConnector::new(JiraSettings {
        site_url: server.base(),
        auth: JiraAuth::Oauth,
        client_id: "LINK-CLIENT".into(),
        redirect_port: 0,
        ..JiraSettings::default()
    })
    .with_wait(std::time::Duration::from_secs(5));
    let w = World::new().secret("jira", "client_secret", "LINK-SECRET");
    assert_eq!(w.with("jira", |ctx| c.status(ctx)), Status::Disconnected);
    let browser = crate::testkit::ApproveBrowser::new();
    let msg = w
        .with_browser("jira", &browser, |ctx| c.connect(ctx))
        .unwrap();
    assert!(msg.contains("Jane Doe"), "{msg}");
    assert_eq!(w.with("jira", |ctx| c.status(ctx)), Status::Connected);

    // the company's Jira, its authorize page, PKCE and the WRITE scope
    let url = browser.opened.lock().unwrap()[0].clone();
    assert!(
        url.starts_with(&format!("{}/rest/oauth2/latest/authorize?", server.base())),
        "{url}"
    );
    assert!(url.contains("client_id=LINK-CLIENT"), "{url}");
    assert!(url.contains("scope=WRITE"), "{url}");
    assert!(url.contains("code_challenge_method=S256"), "{url}");
    assert!(
        url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A"),
        "{url}"
    );
    let token = server.requests_to("/rest/oauth2/latest/token")[0].text();
    assert!(token.contains("grant_type=authorization_code"), "{token}");
    assert!(token.contains("code_verifier="), "{token}");
    assert!(token.contains("client_secret=LINK-SECRET"), "{token}");
    let me = &server.requests_to("/rest/api/2/myself")[0];
    assert_eq!(me.header("authorization"), Some("Bearer DCAT"));

    w.with("jira", |ctx| c.disconnect(ctx));
    assert_eq!(w.with("jira", |ctx| c.status(ctx)), Status::Disconnected);
}

#[test]
fn data_center_oauth_without_the_client_id_says_who_has_it() {
    let server = MockServer::start(|_| MockResponse::new(404));
    let c = JiraConnector::new(JiraSettings {
        site_url: server.base(),
        auth: JiraAuth::Oauth,
        ..JiraSettings::default()
    });
    let e = World::new().with("jira", |ctx| c.connect(ctx)).unwrap_err();
    assert!(e.message.contains("administrator"), "{}", e.message);
    assert!(server.requests().is_empty());
}

fn pairs(v: Vec<OptionItem>) -> Vec<(String, String)> {
    v.into_iter().map(|o| (o.value, o.label)).collect()
}

#[test]
fn a_field_the_create_screen_does_not_show_is_left_out_and_the_issue_made() {
    let server = MockServer::start(|req| match (req.method.as_str(), req.path()) {
        ("POST", "/rest/api/2/issue") => {
            if req.json()["fields"].get("environment").is_some() {
                MockResponse::json(
                    400,
                    json!({"errorMessages":[],"errors":{"environment":"Field 'environment' cannot be set. It is not on the appropriate screen, or unknown."}}),
                )
            } else {
                MockResponse::json(201, json!({"key":"PROJ-9"}))
            }
        }
        ("POST", p) if p.ends_with("/attachments") => MockResponse::json(200, json!([{"id":"1"}])),
        _ => MockResponse::new(404),
    });
    let w = world();
    let mut p = payload();
    p.fields
        .push(Field::text("environment", "Windows 11, RTX 3080 Ti"));
    let out = w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    let creates = server.requests_to("/rest/api/2/issue");
    assert_eq!(creates.len(), 2);
    // what the Environment held is below the description, and the person is told
    let d = creates[1].json()["fields"]["description"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(d.ends_with("Windows 11, RTX 3080 Ti"), "{d}");
    assert!(
        out.notes.iter().any(|n| n.contains("environment")),
        "{:?}",
        out.notes
    );
}

/// A component the project does not have (a box filled for another project) never blocks the
/// ticket: it is left out, made or updated without it, the person told which and why (0.9.3).
#[test]
fn a_component_jira_refuses_is_left_out_of_a_new_ticket_and_of_an_update() {
    let refused = "Component name 'Engine' is not valid";
    let server = MockServer::start(move |req| {
        let body = req.json();
        let has = |b: &serde_json::Value| {
            b["fields"].get("components").is_some() || b["update"].get("components").is_some()
        };
        match (req.method.as_str(), req.path()) {
            ("POST", "/rest/api/2/issue") | ("PUT", "/rest/api/2/issue/PROJ-99") if has(&body) => {
                MockResponse::json(
                    400,
                    json!({"errorMessages":[],"errors":{"components":refused}}),
                )
            }
            ("POST", "/rest/api/2/issue") => MockResponse::json(201, json!({"key":"PROJ-9"})),
            ("PUT", "/rest/api/2/issue/PROJ-99") => MockResponse::new(204),
            ("GET", "/rest/api/2/issue/PROJ-99") => MockResponse::json(200, json!({"fields":{}})),
            ("POST", p) if p.ends_with("/attachments") => {
                MockResponse::json(200, json!([{"id":"1"}]))
            }
            _ => MockResponse::new(404),
        }
    });
    let mut p = payload();
    p.fields.push(Field::text("components", "Engine"));
    p.fields.push(Field::text("labels", "crash"));
    let out = world()
        .with("jira", |ctx| cloud(&server).send(ctx, &p))
        .unwrap();
    let creates = server.requests_to("/rest/api/2/issue");
    assert_eq!(creates.len(), 2);
    let made = creates[1].json();
    assert!(made["fields"].get("components").is_none());
    assert_eq!(made["fields"]["labels"], json!(["crash"]));
    assert!(
        out.notes
            .iter()
            .any(|n| n.contains("components") && n.contains(refused)),
        "{:?}",
        out.notes
    );
    // an update: the rest is sent, the component left out and said
    let mut up = payload();
    up.fields = vec![
        Field::text("issue", "PROJ-99"),
        how("components", "Engine", Update::Replace),
        how("priority", "High", Update::Replace),
    ];
    let out = world()
        .with("jira", |ctx| cloud(&server).send(ctx, &up))
        .unwrap();
    let puts: Vec<_> = server
        .requests_to("/rest/api/2/issue/PROJ-99")
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 2);
    assert_eq!(puts[1].json()["fields"]["priority"], json!({"name":"High"}));
    assert!(
        out.notes.iter().any(|n| n.contains(refused)),
        "{:?}",
        out.notes
    );
}

#[test]
fn a_parent_jira_refuses_is_left_out_and_the_ticket_made_saying_why() {
    // Jira Free's answer for a parent its plan does not allow for the issue type (#153)
    let refused =
        "You need to have Premium subscription to set parent to a work item of this type.";
    let server = MockServer::start(move |req| match (req.method.as_str(), req.path()) {
        ("POST", "/rest/api/2/issue") => {
            if req.json()["fields"].get("parent").is_some() {
                MockResponse::json(
                    400,
                    json!({"errorMessages":[],"errors":{"parent":refused,"parentId":refused}}),
                )
            } else {
                MockResponse::json(201, json!({"key":"OOP-7"}))
            }
        }
        ("POST", p) if p.ends_with("/attachments") => MockResponse::json(200, json!([{"id":"1"}])),
        _ => MockResponse::new(404),
    });
    let w = world();
    let mut p = payload();
    p.fields.push(Field::choice("parent", "OOP-3", true));
    let out = w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    let creates = server.requests_to("/rest/api/2/issue");
    assert_eq!(creates.len(), 2);
    assert!(creates[1].json()["fields"].get("parent").is_none());
    assert!(
        out.notes
            .iter()
            .any(|n| n.contains("without its parent") && n.contains("Premium")),
        "{:?}",
        out.notes
    );
    // a refusal of anything else still fails the share
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/issue" => {
            MockResponse::json(400, json!({"errors":{"summary":"Summary is too long."}}))
        }
        _ => MockResponse::new(404),
    });
    assert!(world()
        .with("jira", |ctx| cloud(&server).send(ctx, &p))
        .is_err());
}

#[test]
fn similar_open_tickets_have_what_the_new_one_would() {
    assert_eq!(
        similar_jql(Some("OOP"), "labels=crash,gpu;components=10001;issuetype=10002"),
        Some("project = \"OOP\" AND labels in (\"crash\", \"gpu\") AND component in (\"10001\") AND issuetype in (\"10002\") AND statusCategory != Done ORDER BY updated DESC".into())
    );
    // nothing picked: nothing asked; an unknown field or a quote cannot reach the JQL
    assert_eq!(similar_jql(Some("OOP"), "labels=;nope=x"), None);
    assert_eq!(
        similar_jql(None, "labels=a\" OR 1=1").as_deref(),
        Some("labels in (\"a\\\" OR 1=1\") AND statusCategory != Done ORDER BY updated DESC")
    );
    let server = MockServer::start(|req| match req.path() {
        "/rest/api/2/search/jql" => MockResponse::json(
            200,
            json!({"issues":[{"key":"OOP-7","fields":{"summary":"GPU crash"}}]}),
        ),
        _ => MockResponse::new(404),
    });
    let w = world();
    let found = w
        .with("jira", |ctx| {
            cloud(&server).options(ctx, "recent_issues:OOP?@labels=gpu")
        })
        .unwrap();
    assert_eq!(found[0].group.as_deref(), Some("Similar open tickets"));
    // the list says what narrows it
    let d = JiraConnector::new(JiraSettings::default()).describe();
    let l = d.lists.iter().find(|l| l.id == "recent_issues").unwrap();
    assert!(l.filters.contains(&"labels") && l.search);
}

/// A parent is picked from the level above the issue type: an epic for a story, a story for a
/// sub-task; yours first, then the project's open ones, or the team's (#136).
#[test]
fn parents_are_the_level_above_the_issue_type() {
    let types = json!([
        {"id":"10000","name":"Epic","hierarchyLevel":1},
        {"id":"10001","name":"Story","hierarchyLevel":0},
        {"id":"10002","name":"Task","hierarchyLevel":0},
        {"id":"10003","name":"Sub-task","hierarchyLevel":-1,"subtask":true}
    ]);
    assert_eq!(parent_types(&types, "10001").as_deref(), Some("10000"));
    assert_eq!(
        parent_types(&types, "10003").as_deref(),
        Some("10001, 10002")
    );
    assert_eq!(parent_types(&types, "10000"), None);
    // Data Center: no levels, only which are sub-tasks
    let dc = json!([{"id":"1","name":"Bug"},{"id":"5","name":"Sub-task","subtask":true}]);
    assert_eq!(parent_types(&dc, "5").as_deref(), Some("1"));
    assert_eq!(parent_types(&dc, "1"), None);

    let server = MockServer::start(move |req| match req.path() {
        "/rest/api/2/project/OOP" => MockResponse::json(200, json!({"issueTypes": types})),
        "/rest/api/2/field" => MockResponse::json(
            200,
            json!([
                {"id":"customfield_10001","name":"Team","clauseNames":["cf[10001]"],"schema":{"custom":"com.atlassian.jira.plugin.system.customfieldtypes:atlassian-team"}}
            ]),
        ),
        "/rest/api/2/search/jql" => {
            let jql = req.query_param("jql").unwrap_or_default();
            // the open ones hold yours too: listed once, under yours
            let keys: &[&str] = if jql.contains("currentUser()") {
                &["OOP-1"]
            } else {
                &["OOP-2", "OOP-1"]
            };
            let issues: Vec<_> = keys
                .iter()
                .map(|k| json!({"key": k, "fields": {"summary": "Epic"}}))
                .collect();
            MockResponse::json(200, json!({ "issues": issues }))
        }
        _ => MockResponse::new(404),
    });
    let w = world();
    let ask = |list: &str| {
        w.with("jira", |ctx| cloud(&server).options(ctx, list))
            .unwrap()
    };
    let found = ask("parents:OOP/10001");
    let shown: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|o| (o.value.as_str(), o.group.as_deref()))
        .collect();
    // a new parent first (#140), then yours, then the project's open ones
    assert_eq!(
        shown,
        [
            (NEW_PARENT, None),
            ("OOP-1", Some("Assigned to you")),
            ("OOP-2", Some("Open in the project"))
        ]
    );
    let jqls: Vec<String> = server
        .requests_to("/rest/api/2/search/jql")
        .iter()
        .filter_map(|r| r.query_param("jql"))
        .collect();
    assert!(jqls[0].starts_with("project = \"OOP\" AND issuetype in (10000) AND statusCategory != Done AND assignee = currentUser()"), "{jqls:?}");
    // the team's, and what is typed, among the same level only
    assert_eq!(
        ask("parents:OOP/10001?@team=ab12-cd")[0].group.as_deref(),
        Some("Your team's")
    );
    ask("parents:OOP/10001?OOP-9");
    let last: Vec<String> = server
        .requests_to("/rest/api/2/search/jql")
        .iter()
        .filter_map(|r| r.query_param("jql"))
        .collect();
    assert!(
        last[last.len() - 2].contains("cf[10001] = \"ab12-cd\""),
        "{last:?}"
    );
    assert!(
        last[last.len() - 1].contains("issuetype in (10000) AND key = \"OOP-9\""),
        "{last:?}"
    );
    // only yours, as the layout asks (#140), what is typed along with it
    let mine = ask("parents:OOP/10001?@scope=mine");
    assert_eq!(
        mine.iter().map(|o| o.value.as_str()).collect::<Vec<_>>(),
        [NEW_PARENT, "OOP-1"]
    );
    ask("parents:OOP/10001?@scope=mine;q=OOP-9");
    let last: Vec<String> = server
        .requests_to("/rest/api/2/search/jql")
        .iter()
        .filter_map(|r| r.query_param("jql"))
        .collect();
    assert!(
        last[last.len() - 1].contains("AND assignee = currentUser() AND key = \"OOP-9\""),
        "{last:?}"
    );
    // an epic has nothing above it here; a list without the issue type is refused
    assert!(ask("parents:OOP/10000").is_empty());
    assert!(w
        .with("jira", |ctx| cloud(&server).options(ctx, "parents:OOP"))
        .is_err());
}

/// "New parent issue": the parent is made first, one level above, with the ticket's summary,
/// assignee, team and components; what its screen refuses is left out; a retry makes it once (#140).
#[test]
fn a_new_parent_is_made_first_and_the_ticket_goes_under_it() {
    let types = json!([
        {"id":"10000","name":"Epic","hierarchyLevel":1},
        {"id":"10001","name":"Story","hierarchyLevel":0}
    ]);
    let made = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = made.clone();
    let server = MockServer::start(move |req| match (req.method.as_str(), req.path()) {
        ("GET", "/rest/api/2/project/OOP") => MockResponse::json(200, json!({"issueTypes": types})),
        ("POST", "/rest/api/2/issue") => {
            let body = req.json();
            if body["fields"]["issuetype"]["id"] == "10000" {
                // an epic's screen has no components: refused once, then made without them
                if body["fields"].get("components").is_some() {
                    return MockResponse::json(
                        400,
                        json!({"errors": {"components": "Field 'components' cannot be set. It is not on the appropriate screen, or unknown."}}),
                    );
                }
                return MockResponse::json(201, json!({"key": "OOP-50"}));
            }
            assert_eq!(body["fields"]["parent"], json!({"key": "OOP-50"}));
            if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                // the first try fails after the parent was made
                return MockResponse::new(503);
            }
            MockResponse::json(201, json!({"key": "OOP-51"}))
        }
        _ => MockResponse::json(200, json!({})),
    });
    let mut p = payload();
    p.fields = vec![
        Field::choice("project", "OOP", true),
        Field::choice("issuetype", "10001", true),
        Field::text("summary", "Crash on save"),
        Field::choice("components", "Engine", true),
        Field::text("description", "Long text"),
        Field::choice("parent", NEW_PARENT, true),
    ];
    (p.image, p.files_zip) = (None, None);
    let w = world();
    let first = w.with("jira", |ctx| cloud(&server).send(ctx, &p));
    assert!(first.is_err());
    let done = w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    assert_eq!(done.summary, "Created OOP-51");
    assert!(
        done.notes.iter().any(|n| n.contains("OOP-50")),
        "{:?}",
        done.notes
    );
    let epics: Vec<Value> = server
        .requests_to("/rest/api/2/issue")
        .iter()
        .map(|r| r.json())
        .filter(|b| b["fields"]["issuetype"]["id"] == "10000")
        .collect();
    // made once: with the summary and a line saying what it was made with, not the ticket's
    // description; then again without the components
    assert_eq!(epics.len(), 2);
    assert_eq!(epics[0]["fields"]["summary"], "Crash on save");
    assert!(epics[0]["fields"]["description"]
        .as_str()
        .unwrap()
        .contains("Crash on save"));
    assert!(!epics[0]["fields"]["description"]
        .as_str()
        .unwrap()
        .contains("Long text"));
    assert!(epics[1]["fields"].get("components").is_none());
    // named as typed under the choice (#146)
    let mut named = p.clone();
    named.fields.retain(|f| f.key != "parent");
    named
        .fields
        .push(Field::choice("parent", "@new: Checkout epic ", true));
    let _ = world().with("jira", |ctx| cloud(&server).send(ctx, &named));
    let last = server
        .requests_to("/rest/api/2/issue")
        .iter()
        .map(|r| r.json())
        .rfind(|b| b["fields"]["issuetype"]["id"] == "10000")
        .unwrap();
    assert_eq!(last["fields"]["summary"], "Checkout epic");
    // on an issue that is there, no parent is made and none is sent
    let mut update = p.clone();
    update.fields.push(Field::text("issue", "OOP-7"));
    let before = server.requests_to("/rest/api/2/issue").len();
    let _ = world().with("jira", |ctx| cloud(&server).send(ctx, &update));
    assert_eq!(server.requests_to("/rest/api/2/issue").len(), before);
    // the project was read for the two parents made, not for the update
    assert_eq!(server.requests_to("/rest/api/2/project/OOP").len(), 2);
}

/// The Team field and a second labels field are sent as Jira describes them, with no setup (#3).
#[test]
fn the_team_and_custom_fields_are_sent_as_jira_describes_them() {
    let server = MockServer::start(|req| match (req.method.as_str(), req.path()) {
        ("GET", "/rest/api/2/field") => MockResponse::json(
            200,
            json!([
                {"id":"customfield_10001","name":"Team","custom":true,"clauseNames":["cf[10001]","Team"],"schema":{"custom":"com.atlassian.jira.plugin.system.customfieldtypes:atlassian-team"}},
                {"id":"customfield_10050","name":"Tags","custom":true,"clauseNames":["cf[10050]"],"schema":{"type":"array","items":"string"}},
                {"id":"customfield_10060","name":"Platform","custom":true,"schema":{"type":"option"}},
                {"id":"customfield_10061","name":"Consoles","custom":true,"schema":{"type":"array","items":"option"}},
                {"id":"customfield_10062","name":"Reviewer","custom":true,"schema":{"type":"user"}},
                {"id":"customfield_10063","name":"Build number","custom":true,"schema":{"type":"number"}},
                {"id":"summary","name":"Summary","custom":false,"schema":{"type":"string"}}
            ]),
        ),
        ("POST", "/rest/api/2/issue") => MockResponse::json(201, json!({"id":"10","key":"PROJ-1"})),
        ("POST", p) if p.ends_with("/attachments") => MockResponse::json(200, json!([{"id":"1"}])),
        _ => MockResponse::new(404),
    });
    let mut p = payload();
    // picked in a dropdown of teams: Jira takes the team's id itself, not `{"id": …}` (#121)
    p.fields.push(Field::choice("team", "a1b2-team", true));
    // any field a block's values are sent in, shaped as Jira describes it (#115, #116)
    for (k, v) in [
        ("customfield_10050", "Game play, crash"),
        ("customfield_10060", "PC"),
        ("customfield_10061", "PS5, Xbox"),
        ("customfield_10062", "a77"),
        ("customfield_10063", "1204"),
    ] {
        p.fields.push(Field::text(k, v));
    }
    let w = world();
    w.with("jira", |ctx| cloud(&server).send(ctx, &p)).unwrap();
    let made = &server.requests_to("/rest/api/2/issue")[0].json()["fields"];
    assert_eq!(made["customfield_10001"], "a1b2-team");
    assert!(made.get("team").is_none());
    assert_eq!(made["customfield_10050"], json!(["Game-play", "crash"]));
    assert_eq!(made["customfield_10060"], json!({"value": "PC"}));
    assert_eq!(
        made["customfield_10061"],
        json!([{"value": "PS5"}, {"value": "Xbox"}])
    );
    assert_eq!(made["customfield_10062"], json!({"accountId": "a77"}));
    assert_eq!(made["customfield_10063"], json!(1204.0));
    // the site's own fields, by name, to pick from in the builder
    let fields: Vec<String> = w
        .with("jira", |ctx| cloud(&server).options(ctx, "fields"))
        .unwrap()
        .into_iter()
        .map(|o| o.label)
        .collect();
    assert_eq!(
        fields,
        [
            "Build number",
            "Consoles",
            "Platform",
            "Reviewer",
            "Tags",
            "Team"
        ]
    );
}
