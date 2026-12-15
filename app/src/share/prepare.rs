//! What a share sends, read from the capture and checked: the lists the window may ask for, the blocks still empty, each field's value.

use super::*;

/// [`options_asked`] with no earlier choice given.
#[cfg(test)]
pub fn options_searched(
    layout: &Layout,
    block_id: &str,
    parent: Option<&str>,
    typed: Option<&str>,
) -> Option<(String, String)> {
    options_asked(layout, block_id, parent, typed, None)
}

/// The connection and list a dropdown of the layout may be filled from, and nothing else: the
/// window cannot ask for a list the layout does not name. With `parent`, the choices so far of a
/// dropdown that goes deeper, between `/`: the list of the next step, asked for as
/// `<list>:<parent>` (`threads:123`, `parents:OOP/10001`, #136). With what is typed in a list the
/// service searches, it is asked for as `<list>?<typed>`. For a list that comes after another
/// choice (#82), `given` is that choice (a project key), put after the list's name when the
/// layout gives it no value of its own (`issue_types` becomes `issue_types:OOP`); after several,
/// all of them between `/` (`parents:OOP/10001`, #136). Letters, digits, `_`, `-` and `.` only in
/// each, so it cannot change which list or path is asked for; the connector checks the rest.
pub fn options_asked(
    layout: &Layout,
    block_id: &str,
    parent: Option<&str>,
    typed: Option<&str>,
    given: Option<&str>,
) -> Option<(String, String)> {
    let (connection, mut list, scope) = options_list(layout, block_id, parent)?;
    if let Some(given) = given.map(str::trim).filter(|g| !g.is_empty()) {
        if !is_path(given) || parent.is_some() || list.contains(':') {
            return None;
        }
        list = format!("{list}:{given}");
    }
    // `?` ends the list's own name: what is typed cannot change which list it is
    let typed = typed
        .filter(|_| parent.is_none())
        .map(|q| q.trim().replace('?', " "));
    // the narrower list the layout asks for goes first, with what is typed after it (#140)
    let query = match (scope.filter(|s| is_path(s) && !s.contains('/')), typed) {
        (None, typed) => typed,
        (Some(s), None) => Some(format!("@scope={s}")),
        (Some(s), Some(q)) if q.is_empty() => Some(format!("@scope={s}")),
        (Some(s), Some(q)) => Some(match q.strip_prefix('@') {
            Some(filters) => format!("@scope={s};{filters}"),
            None => format!("@scope={s};q={}", q.replace([';', '='], " ")),
        }),
    };
    Some(match query {
        Some(q) => (connection, format!("{list}?{q}")),
        None => (connection, list),
    })
}

/// Choices between `/`, each letters, digits, `_`, `-` and `.` (not first): they cannot change
/// which list or which part of the service's address is asked for.
fn is_path(p: &str) -> bool {
    p.len() <= 100
        && p.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        })
}

/// The connection, the list and the narrower list the layout asks for (#140).
fn options_list<'a>(
    layout: &'a Layout,
    block_id: &str,
    parent: Option<&str>,
) -> Option<(String, String, Option<&'a str>)> {
    let d = match &layout.block(block_id)?.kind {
        BlockKind::Dropdown(d) => d,
        // a Tags block may suggest from one list, never a list inside a choice
        BlockKind::Tags(t) => {
            let list = t.suggest.as_ref().filter(|_| parent.is_none())?;
            return Some((list.connection_id.clone(), list.options_id.clone(), None));
        }
        // a sharing button asks what its service needs for what is picked (Jira: the fields
        // required for an issue type in a project, `PROJ/10001`; Reddit: what a subreddit's
        // moderators require, `rust`). Letters, digits, `_` and one `/`; the connector checks the rest.
        BlockKind::SharingButton(b) => {
            let asked = parent
                .map(str::trim)
                .filter(|p| is_path(p) && p.matches('/').count() <= 1 && !p.contains(['.', '-']))?;
            return Some((b.connection_id.clone()?, format!("required:{asked}"), None));
        }
        _ => return None,
    };
    let DropdownSource::WebApi {
        connection_id,
        options_id,
    } = &d.source
    else {
        return None;
    };
    let Some(parent) = parent else {
        return Some((
            connection_id.clone(),
            options_id.clone(),
            d.scope.as_deref(),
        ));
    };
    // one choice made: the first step's list; two: the second's…
    let parent = parent.trim();
    let step = d.deeper.get(parent.split('/').count() - 1)?;
    is_path(parent).then(|| {
        (
            connection_id.clone(),
            format!("{}:{parent}", step.list),
            step.scope.as_deref(),
        )
    })
}

/// The name of block `id` when it is not filled yet: no text, no choice, no tag, no file
/// ticked, no picture or recording. A block that is gone, or that holds nothing to fill (a log
/// viewer), counts as filled.
fn unfilled(layout: &Layout, session: &Session, req: &Request, id: &str) -> Option<String> {
    let block = layout.block(id)?;
    let view = &session.view;
    let (empty, title) = match &block.kind {
        BlockKind::Text(tb) => (
            text_value(view, req, id).trim().is_empty(),
            tb.title.clone(),
        ),
        BlockKind::Tags(tb) => (tags_value(view, req, id).is_empty(), tb.title.clone()),
        BlockKind::Dropdown(d) => (
            req.dropdowns
                .get(id)
                .cloned()
                .flatten()
                .is_none_or(|v| v.trim().is_empty()),
            d.title.clone(),
        ),
        BlockKind::Files(f) => (
            req.files.get(id).is_none_or(|v| v.is_empty()),
            f.title.clone(),
        ),
        BlockKind::Screenshot(_) => (
            session.clip.is_some() && !req.still,
            t("Screenshot").to_string(),
        ),
        BlockKind::Video(_) => (session.clip.is_none(), t("Recording").to_string()),
        _ => (false, String::new()),
    };
    empty.then(|| {
        if title.trim().is_empty() {
            id.to_string()
        } else {
            title
        }
    })
}

fn update_of(m: cargoframe_layout::UpdateMode) -> cargoframe_connectors::Update {
    use cargoframe_connectors::Update as U;
    use cargoframe_layout::UpdateMode as M;
    match m {
        M::Replace => U::Replace,
        M::Append => U::Append,
        M::AppendLine => U::AppendLine,
        M::Add => U::Add,
        M::Increment => U::Increment,
        M::Skip => U::Skip,
        M::IfEmpty => U::IfEmpty,
    }
}

fn field_kind(k: InfoKind) -> FieldKind {
    match k {
        InfoKind::Text => FieldKind::Text,
        InfoKind::Choice => FieldKind::Choice,
        InfoKind::MultiChoice => FieldKind::MultiChoice,
        InfoKind::Number => FieldKind::Number,
        InfoKind::Flag => FieldKind::Flag,
    }
}

fn render(text: &str, view: &SessionView) -> String {
    template::render(text, |name| view.variables.get(name).cloned()).text
}

/// What a text block holds now (the window's value, else the capture's).
fn text_value(view: &SessionView, req: &Request, id: &str) -> String {
    req.texts
        .get(id)
        .cloned()
        .or_else(|| view.texts.get(id).map(|t| t.value.clone()))
        .unwrap_or_default()
}

/// The tags of a Tags block now (the window's, else the capture's), cleaned, at most 25.
fn tags_value(view: &SessionView, req: &Request, id: &str) -> Vec<String> {
    let given: Vec<String> = req
        .tags
        .get(id)
        .cloned()
        .or_else(|| view.tags.get(id).map(|t| t.tags.clone()))
        .unwrap_or_default();
    // a tag never holds a comma: it would split in two
    cargoframe_layout::split_tags(given.iter().map(|t| t.as_str())).0
}

/// One mapped value: the text, and whether it was picked from a list the service supplied.
fn source_value(
    layout: &Layout,
    view: &SessionView,
    req: &Request,
    source: &ValueSource,
) -> (String, bool, bool) {
    match source {
        ValueSource::Block(id) => match layout.block(id).map(|b| &b.kind) {
            Some(BlockKind::Text(_)) => (text_value(view, req, id), false, false),
            Some(BlockKind::Tags(_)) => (tags_value(view, req, id).join(", "), false, false),
            Some(BlockKind::Dropdown(d)) => {
                let value = req.dropdowns.get(id).cloned().flatten().unwrap_or_default();
                (
                    value,
                    matches!(d.source, DropdownSource::WebApi { .. }),
                    true,
                )
            }
            _ => (String::new(), false, false),
        },
        ValueSource::Rule(id) => (
            view.variables
                .get(&format!("rule.{id}"))
                .cloned()
                .unwrap_or_default(),
            false,
            false,
        ),
        // a value not found is left out, as in the window's boxes (#81)
        ValueSource::Fixed(text) => (
            template::fill(text, |name| view.variables.get(name).cloned()),
            false,
            false,
        ),
    }
}

fn blocking_reasons(layout: &Layout, button_id: &str, reg: &AppRegistry) -> Vec<String> {
    let SharingState::Disabled(codes) = sharing_state(layout, button_id, reg) else {
        return Vec::new();
    };
    let messages: Vec<String> = validate(layout, reg)
        .into_iter()
        .filter(|i| i.block_id.as_deref() == Some(button_id) && codes.contains(&i.code))
        .map(|i| i.message)
        .collect();
    if messages.is_empty() {
        vec![cargoframe_i18n::t("This sharing button cannot send right now").to_string()]
    } else {
        messages
    }
}

pub(super) fn prepare(
    svc: &Services,
    session: &Session,
    req: &Request,
) -> Result<Prepared, Vec<String>> {
    let view = &session.view;
    if req.session_id != view.session_id {
        return Err(vec![
            t("This capture is no longer open. Take a new one").to_string()
        ]);
    }
    let Some(whole) = view.layout.as_ref() else {
        return Err(vec![
            cargoframe_i18n::t("This capture has no layout").to_string()
        ]);
    };
    // Blocks shown only for other choices (a Components box of another project) are not in the
    // window: nothing of them is required, checked or sent (0.9.3).
    let hidden = whole.hidden(|id| req.dropdowns.get(id).cloned().flatten());
    let shown = whole.without(&hidden);
    let layout = &shown;
    let ticked: Option<Vec<String>> = req.send_blocks.as_ref().map(|ids| {
        ids.iter()
            .filter(|id| !hidden.contains(*id))
            .cloned()
            .collect()
    });
    if !matches!(
        layout.block(&req.button_id).map(|b| &b.kind),
        Some(BlockKind::SharingButton(_))
    ) {
        return Err(vec![cargoframe_i18n::t(cargoframe_i18n::t(
            "That sharing button is not in this layout",
        ))
        .to_string()]);
    }

    let registry = AppRegistry::from_store(svc.store, svc.connections);
    let reasons = blocking_reasons(layout, &req.button_id, &registry);
    if !reasons.is_empty() {
        return Err(reasons);
    }
    // The button as this click has it: the boxes the person ticked or cleared are applied to a
    // copy, so the layout itself never changes. Boxes are checked again here, not trusted.
    let selection = select(layout, &req.button_id, &registry, ticked.as_deref())?;
    let button: SharingButton = selection.button;
    // With no active connection the button saves a zip in the folder for saved zips.
    let local = req.save_here
        || sharing_mode(layout, &req.button_id, &registry) == SharingMode::SaveLocally;
    let destination = if local {
        None
    } else {
        let Some(id) = button.connection_id.clone() else {
            return Err(vec![cargoframe_i18n::t(cargoframe_i18n::t(
                "Choose where this button shares to",
            ))
            .to_string()]);
        };
        let connection = svc.connections.load(svc.store, &id).map_err(|e| vec![e])?;
        Some(Destination { id, connection })
    };
    let connection_id: Option<&str> = destination.as_ref().map(|d| d.id.as_str());
    let kind = connection_id
        .and_then(|id| svc.connections.info(svc.store, id))
        .map(|i| i.kind);
    let is_ai = kind.is_some_and(|k| k.is_ai_destination());

    let mut reasons: Vec<String> = Vec::new();

    // The prompt.
    let prompt = button
        .prompt_block_id
        .as_deref()
        .filter(|id| matches!(layout.block(id).map(|b| &b.kind), Some(BlockKind::Text(_))))
        .map(|id| text_value(view, req, id).trim().to_string())
        .filter(|p| !p.is_empty());
    if is_ai && prompt.is_none() {
        reasons.push(t("Write the prompt before sharing").to_string());
    }

    // The mapped fields, in the order the layout lists them.
    let infos: Vec<InfoType> = svc
        .store
        .load_all::<InfoType>(Kind::InfoTypes)
        .map(|l| l.items.into_iter().map(|(_, t)| t).collect())
        .unwrap_or_default();
    let info_for = |field: &str| {
        infos
            .iter()
            .find(|t| Some(t.connection_id.as_str()) == connection_id && t.field == field)
    };
    let mut fields: Vec<Field> = Vec::new();
    // The mappings this click uses: the button's own, the chat of a Claude button, and none for a
    // block whose box was cleared.
    let mappings = selection.mappings;
    for mapping in &mappings {
        let (value, from_dropdown_list, is_dropdown) =
            source_value(layout, view, req, &mapping.source);
        // a field fill with steps of its own runs after every block is in (below)
        let info = info_for(&mapping.field).filter(|t| !t.fills());
        if value.trim().is_empty() && info.is_some_and(|t| t.required) {
            let name = info.map(|t| t.name.as_str()).unwrap_or(&mapping.field);
            reasons.push(tf(
                "\u{201c}{name}\u{201d} needs a value",
                &[("name", &name)],
            ));
        }
        let is_tags = matches!(
            &mapping.source,
            ValueSource::Block(id) if matches!(layout.block(id).map(|b| &b.kind), Some(BlockKind::Tags(_)))
        );
        let (kind, from_list) = match info.or_else(|| info_for(&mapping.field)) {
            Some(t) => (
                field_kind(t.kind),
                from_dropdown_list || matches!(t.options, InfoOptions::Api { .. }),
            ),
            None if is_tags => (FieldKind::MultiChoice, false),
            None if is_dropdown => (FieldKind::Choice, from_dropdown_list),
            None => (FieldKind::Text, false),
        };
        fields.push(Field {
            key: mapping.field.clone(),
            value,
            kind,
            from_list,
            update: mapping.update.map(update_of),
        });
    }
    // Each step of a dropdown's path fills a field of its own, by itself, up to the first left
    // empty (a new post, no parent).
    for mapping in &mappings {
        let ValueSource::Block(id) = &mapping.source else {
            continue;
        };
        let Some(BlockKind::Dropdown(DropdownBlock { deeper, .. })) =
            layout.block(id).map(|b| &b.kind)
        else {
            continue;
        };
        let chosen = req.deeper.get(id).map(Vec::as_slice).unwrap_or_default();
        for (step, value) in deeper.iter().zip(chosen) {
            if value.trim().is_empty() {
                break;
            }
            if !fields.iter().any(|f| f.key == step.field) {
                fields.push(Field {
                    key: step.field.clone(),
                    value: value.trim().to_string(),
                    kind: FieldKind::Choice,
                    from_list: true,
                    update: None,
                });
            }
        }
    }
    // Field fills: their steps run on every share to the service, after the blocks are in.
    if connection_id.is_some() {
        let spec = connection_id
            .and_then(|id| svc.connections.describe(svc.store, id).ok())
            .unwrap_or_default();
        let fills = infos.iter().filter(|t| {
            Some(t.connection_id.as_str()) == connection_id && t.fills() && t.applies_in(&layout.id)
        });
        for t in fills {
            let at = fields.iter().position(|f| f.key == t.field);
            let mut value = at.map(|i| fields[i].value.clone()).unwrap_or_default();
            let many = t.kind == InfoKind::MultiChoice
                || spec
                    .fields
                    .iter()
                    .any(|f| f.key == t.field && f.hint.to_lowercase().contains("comma"));
            let lines = matches!(
                t.field.as_str(),
                "description" | "body" | "message" | "text" | "content" | "comment" | "environment"
            );
            for step in t.steps.iter().cloned() {
                if let Some(w) = &step.when {
                    // `rule.gpu`, `{{rule.gpu}}`, `{gpu}` or `gpu`
                    let subject = w
                        .subject
                        .trim()
                        .trim_start_matches('{')
                        .trim_end_matches('}')
                        .trim();
                    let of = if subject.is_empty() {
                        value.clone()
                    } else {
                        view.variables
                            .get(subject)
                            .or_else(|| {
                                cargoframe_context::template::rule_key(subject)
                                    .and_then(|k| view.variables.get(&format!("rule.{k}")))
                            })
                            .cloned()
                            .unwrap_or_default()
                    };
                    if !holds(w, &of) {
                        continue;
                    }
                }
                for a in &step.then {
                    value = act(&value, a.act, &render(&a.text, view), many, lines);
                }
            }
            if value.trim().is_empty() && t.required {
                reasons.push(tf(
                    "\u{201c}{name}\u{201d} needs a value",
                    &[("name", &t.name)],
                ));
            }
            match at {
                Some(i) => fields[i].value = value,
                None if !value.trim().is_empty() => fields.push(Field {
                    key: t.field.clone(),
                    value,
                    kind: field_kind(t.kind),
                    from_list: matches!(t.options, InfoOptions::Api { .. }),
                    update: None,
                }),
                None => {}
            }
        }
    }
    // A required field that no mapping fills can never be satisfied: say so.
    for t in infos
        .iter()
        .filter(|t| Some(t.connection_id.as_str()) == connection_id && t.required && !t.fills())
    {
        if !mappings.iter().any(|m| m.field == t.field) {
            reasons.push(tf(
                "\u{201c}{name}\u{201d} is required: map it to a block in the layout",
                &[("name", &t.name)],
            ));
        }
    }
    // What the service refuses to share without (a Slack channel, a subreddit): a block that
    // sends it is still empty. The window greys the button for it; this is the same check.
    if let Some(id) = connection_id {
        let has = |field: &str| {
            fields
                .iter()
                .any(|f| f.key == field && !f.value.trim().is_empty())
        };
        for need in registry.needs(id) {
            if !has(&need.field) && !need.unless.as_deref().is_some_and(has) {
                reasons.push(tf(
                    "\u{201c}{name}\u{201d} needs a value",
                    &[("name", &need.label)],
                ));
            }
        }
    }

    // The ticked files must be ones this capture offered.
    let mut selected: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    for block in &layout.blocks {
        if !matches!(block.kind, BlockKind::Files(_))
            || button.send.files == FilesHow::None
            || !selection.files_blocks.contains(&block.id)
        {
            continue;
        }
        let Some(wanted) = req.files.get(&block.id) else {
            continue;
        };
        for path in wanted {
            // found in the project, or added by hand (then already copied into the capture's folder)
            if !session.offers(&block.id, path) {
                reasons.push(tf(
                    "\u{201c}{path}\u{201d} is not one of the files offered for this capture",
                    &[("path", &path)],
                ));
            } else if seen.insert(path.clone()) {
                selected.push(path.clone());
            }
        }
    }
    // The blocks the button asks to be filled first (the window waits too; checked again here).
    for id in &button.required {
        if let Some(name) = unfilled(layout, session, req, id) {
            reasons.push(tf(
                "\u{201c}{name}\u{201d} must be filled before sharing",
                &[("name", &name)],
            ));
        }
    }
    let added_by_hand = |p: &String| p.starts_with(&format!("{}/", crate::session::ADDED));
    if selected.iter().any(|p| !added_by_hand(p)) && session.files_root.is_none() {
        reasons.push(t("There is no folder to read the ticked files from").to_string());
    }
    if !reasons.is_empty() {
        return Err(reasons);
    }

    // A video capture sends its recording where a screenshot capture sends the picture. With a
    // video block and a screenshot block in one layout, each goes by its own box, and the
    // screenshot is the picture the person took from the recording.
    let in_layout = |wanted: fn(&BlockKind) -> bool| layout.blocks.iter().find(|b| wanted(&b.kind));
    let video_block = in_layout(|k| matches!(k, BlockKind::Video(_)));
    let shot_block = in_layout(|k| matches!(k, BlockKind::Screenshot(_)));
    let goes = |b: Option<&cargoframe_layout::Block>| {
        b.is_some_and(|b| !selection.left_out.contains(&b.id))
    };
    let (image, still) = match &session.clip {
        Some(clip) => {
            let both = video_block.is_some() && shot_block.is_some();
            let recording_goes = if both {
                goes(video_block)
            } else {
                button.send.screenshot
            };
            let recording = if recording_goes {
                let edited = match edited_recording(svc, session, clip, req.clip_edit) {
                    Ok(c) => c,
                    Err(why) => return Err(vec![why]),
                };
                match video_attachment(edited.as_deref().unwrap_or(&clip.path), kind) {
                    Ok(a) => Some(a),
                    Err(why) => return Err(vec![why]),
                }
            } else {
                None
            };
            let picture = (both && req.still && goes(shot_block)).then(|| Attachment {
                name: "screenshot.png".into(),
                mime: "image/png".into(),
                data: session.image_to_send(),
            });
            match (recording, picture) {
                // without the recording the picture is the one thing sent, where it would be
                (None, picture) => (picture, None),
                (recording, picture) => (recording, picture),
            }
        }
        None if !button.send.screenshot => (None, None),
        None => (
            Some(Attachment {
                name: "screenshot.png".into(),
                mime: "image/png".into(),
                data: if req.image_edited {
                    session.image_to_send()
                } else {
                    session.png.clone()
                },
            }),
            None,
        ),
    };
    // named by the layout (`{capture.date}_{project.name}_Screenshot`): the first block of each
    // name role that is sent, its values filled in
    let named = |role: TextRole, ext: &str| {
        layout
            .blocks
            .iter()
            .find(|b| matches!(&b.kind, BlockKind::Text(t) if t.role == role))
            .filter(|b| !selection.left_out.contains(&b.id))
            .and_then(|b| custom_file_name(&text_value(view, req, &b.id), ext))
    };
    let (shot_name, clip_name) = (
        named(TextRole::ScreenshotName, "png"),
        named(TextRole::RecordingName, "mp4"),
    );
    let rename = |a: Option<Attachment>| {
        a.map(|mut a| {
            let name = if a.mime.starts_with("video/") {
                &clip_name
            } else {
                &shot_name
            };
            if let Some(n) = name {
                a.name = n.clone();
            }
            a
        })
    };
    let (image, still) = (rename(image), rename(still));
    let title = view
        .app
        .as_ref()
        .map(|a| a.title.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "Screen".to_string());
    let payload = Payload {
        title,
        image,
        still,
        files_zip: None,
        local: None,
        inline_files: Vec::new(),
        prompt,
        fields,
        vars: view.variables.clone(),
        react: button.react,
    };
    // the screenshot and the recording can be put in the text only where the service shows
    // them there; elsewhere their places are taken out, and the files go the usual way
    let payload = match kind {
        Some(ConnectionKind::Jira | ConnectionKind::Github | ConnectionKind::Teams) => payload,
        _ => payload.without_media_places(),
    };
    let service = match &destination {
        None => "local".to_string(),
        Some(d) if d.connection.name.trim().is_empty() => d.id.clone(),
        Some(d) => d.connection.name.trim().to_string(),
    };
    // Only the first block with the Zip name role counts.
    let zip_name = layout
        .blocks
        .iter()
        .find(|b| matches!(&b.kind, BlockKind::Text(t) if t.role == TextRole::ZipName))
        .filter(|b| !selection.left_out.contains(&b.id))
        .and_then(|b| custom_zip_file_name(&text_value(view, req, &b.id)));
    Ok(Prepared {
        service,
        destination,
        trigger_name: view.trigger_name.clone(),
        payload,
        selected,
        files_root: session.files_root.clone(),
        zip_name,
        staged_root: None,
        staged: BTreeMap::new(),
        send: button.send,
        close: button.on_success == OnSuccess::CloseWindow,
        notes: Vec::new(),
    })
}
