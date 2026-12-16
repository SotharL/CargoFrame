use super::*;
use crate::model::Notion as NotionSettings;
use crate::payload::{Attachment, Field};
use crate::testkit::World;
use cargoframe_net::mock::{MockResponse, MockServer};
use serde_json::json;

const DB: &str = "0123456789abcdef0123456789abcdef";
const DB_ID: &str = "01234567-89ab-cdef-0123-456789abcdef";
const UP: &str = "11111111-2222-3333-4444-555555555555";

fn connector(server: &MockServer) -> NotionConnector {
    NotionConnector::new(NotionSettings {
        database: format!("https://www.notion.so/team/Bugs-{DB}?v=1"),
        api_url: server.base(),
    })
}

fn world() -> World {
    World::new().secret("notion", "token", "ntn_secret")
}

fn payload() -> Payload {
    Payload {
        title: "Editor - main.rs".into(),
        image: Some(Attachment {
            name: "screenshot.png".into(),
            mime: "image/png".into(),
            data: vec![0x89, b'P', b'N', b'G'],
        }),
        still: None,
        files_zip: None,
        local: None,
        inline_files: Vec::new(),
        prompt: None,
        fields: vec![
            Field::text("title", "It crashes"),
            Field::text("body", "Seen in **Maya**\n- twice\n{{capture.screenshot}}"),
            Field::text("tags", "crash, gpu"),
            Field::text("Severity", "High"),
            Field::text("Nope", "x"),
            Field::text("environment", "System: Windows 11\nGraphics: RTX"),
        ],
        vars: Default::default(),
        react: false,
    }
}

fn server() -> MockServer {
    MockServer::start(|req| match (req.method.as_str(), req.path()) {
        ("GET", p) if p == format!("/v1/databases/{DB_ID}") => MockResponse::json(
            200,
            json!({"properties": {
                "Name": {"type": "title"},
                "Labels": {"type": "multi_select", "multi_select": {"options": [{"name": "crash"}, {"name": "ui"}]}},
                "Severity": {"type": "select"}
            }}),
        ),
        ("POST", "/v1/file_uploads") => {
            MockResponse::json(200, json!({"id": UP, "upload_url": "x"}))
        }
        ("POST", p) if p == format!("/v1/file_uploads/{UP}/send") => {
            MockResponse::json(200, json!({"id": UP, "status": "uploaded"}))
        }
        ("POST", "/v1/pages") => MockResponse::json(
            200,
            json!({"id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee", "url": "https://www.notion.so/It-crashes-aaaa"}),
        ),
        ("POST", "/v1/search") => MockResponse::json(
            200,
            json!({"results": [{"object": "database", "id": DB_ID, "title": [{"plain_text": "Bugs"}]}]}),
        ),
        ("GET", "/v1/users/me") => MockResponse::json(200, json!({"name": "CargoFrame"})),
        _ => MockResponse::new(404),
    })
}

#[test]
fn an_id_is_read_from_a_link_or_as_it_is() {
    assert_eq!(
        notion_id(&format!("https://www.notion.so/t/Bugs-{DB}?v=9")).as_deref(),
        Some(DB_ID)
    );
    assert_eq!(notion_id(DB_ID).as_deref(), Some(DB_ID));
    assert_eq!(notion_id("not an id"), None);
    // a name typed in place of a link, with letters of two bytes where the cut would fall
    assert_eq!(notion_id("Équipe produit: rapports de bugs, été"), None);
    assert_eq!(notion_id("https://www.notion.so/../../x"), None);
}

#[test]
fn the_text_becomes_notion_blocks_with_its_marks() {
    let b = blocks("# Crash\nSeen in **Maya** and [the log](https://x.io/l)\n- once\n1. first\n> note\n```\ncode\n```\n| a | b |\n| 1 | 2 |");
    let kinds: Vec<&str> = b.iter().map(|x| x["type"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "heading_1",
            "paragraph",
            "bulleted_list_item",
            "numbered_list_item",
            "quote",
            "code",
            "code"
        ]
    );
    let words = &b[1]["paragraph"]["rich_text"];
    assert_eq!(words[1]["text"]["content"], "Maya");
    assert_eq!(words[1]["annotations"]["bold"], true);
    assert_eq!(words[3]["text"]["link"]["url"], "https://x.io/l");
    // a snake_case name stays as it is
    assert_eq!(rich("my_var_name")[0]["text"]["content"], "my_var_name");
    // only web links become links
    assert!(rich("[x](javascript:alert(1))")[0]["text"]
        .get("link")
        .is_none());
}

#[test]
fn values_take_the_shape_of_their_property() {
    assert_eq!(
        property("multi_select", "a, b").unwrap(),
        json!({"multi_select": [{"name": "a"}, {"name": "b"}]})
    );
    assert_eq!(property("number", "3,5").unwrap(), json!({"number": 3.5}));
    assert_eq!(
        property("checkbox", "yes").unwrap(),
        json!({"checkbox": true})
    );
    assert!(property("number", "many").is_none());
    assert!(property("people", "me").is_none());
}

#[test]
fn a_share_makes_a_row_with_its_properties_text_picture_and_environment_once() {
    let server = server();
    let w = world();
    let c = connector(&server);
    let out = w.with("notion", |ctx| c.send(ctx, &payload())).unwrap();
    assert_eq!(
        out.url.as_deref(),
        Some("https://www.notion.so/It-crashes-aaaa")
    );
    let page = server.requests_to("/v1/pages")[0].json();
    assert_eq!(page["parent"]["database_id"], DB_ID);
    let props = &page["properties"];
    assert_eq!(props["Name"]["title"][0]["text"]["content"], "It crashes");
    assert_eq!(
        props["Labels"]["multi_select"],
        json!([{"name": "crash"}, {"name": "gpu"}])
    );
    assert_eq!(props["Severity"]["select"]["name"], "High");
    // a field the database has no property for is said, not sent
    assert!(
        out.notes.iter().any(|n| n.contains("Nope")),
        "{:?}",
        out.notes
    );
    let children = page["children"].as_array().unwrap();
    let kinds: Vec<&str> = children
        .iter()
        .map(|x| x["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["paragraph", "bulleted_list_item", "image", "toggle"]
    );
    assert_eq!(children[2]["image"]["file_upload"]["id"], UP);
    assert_eq!(
        children[3]["toggle"]["children"].as_array().unwrap().len(),
        2
    );
    // every request names the version and the token
    let r = &server.requests_to("/v1/pages")[0];
    assert_eq!(r.header("Notion-Version"), Some("2022-06-28"));
    assert_eq!(r.header("Authorization"), Some("Bearer ntn_secret"));
    // tried again: nothing uploaded or made twice
    w.with("notion", |ctx| c.send(ctx, &payload())).unwrap();
    assert_eq!(server.requests_to("/v1/pages").len(), 1);
    assert_eq!(server.requests_to("/v1/file_uploads").len(), 1);
}

#[test]
fn without_a_database_or_a_page_it_says_what_to_pick() {
    let server = server();
    let c = NotionConnector::new(NotionSettings {
        database: String::new(),
        api_url: server.base(),
    });
    let err = world()
        .with("notion", |ctx| c.send(ctx, &payload()))
        .unwrap_err();
    assert!(
        err.message.contains("database or a page"),
        "{}",
        err.message
    );
}

#[test]
fn lists_and_the_test_say_what_the_integration_reaches() {
    let server = server();
    let w = world();
    let c = connector(&server);
    let dbs = w
        .with("notion", |ctx| c.options(ctx, "databases?bug"))
        .unwrap();
    assert_eq!(dbs[0].label, "Bugs");
    assert_eq!(server.requests_to("/v1/search")[0].json()["query"], "bug");
    let tags = w
        .with("notion", |ctx| c.options(ctx, &format!("tags:{DB}")))
        .unwrap();
    assert_eq!(
        tags.iter().map(|o| o.value.as_str()).collect::<Vec<_>>(),
        ["crash", "ui"]
    );
    let said = w.with("notion", |ctx| c.test(ctx)).unwrap();
    assert!(said.contains("CargoFrame") && said.contains('1'), "{said}");
}

#[test]
fn every_field_list_is_described() {
    let d = NotionConnector::new(NotionSettings::default()).describe();
    for f in &d.fields {
        if let Some(l) = f.list {
            assert!(d.lists.iter().any(|x| x.id == l), "{} -> {l}", f.key);
        }
    }
}
