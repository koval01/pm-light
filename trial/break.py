import sys

B = {
    "none": [],
    "core-save-forgets": [("core/src/service/sending.rs", "        state.draft_id = Some(id.clone());\n", "")],
    "core-send-forgets": [("core/src/service/sending.rs", "        state.draft_id = mail.draft_id;\n", "")],
    "close-deaf": [
        (
            "app/src/composer/leaving.rs",
            '    if !saving::keep(&service, &held).await {\n        log::warn!("the letter was not kept, so it stays open");\n        return;\n    }\n',
            "    let _ = saving::keep(&service, &held).await;\n",
        )
    ],
    "close-early": [
        (
            "app/src/composer/leaving.rs",
            "pub(super) async fn close_once_kept(service: Arc<Service>) {\n",
            "pub(super) async fn close_once_kept(service: Arc<Service>) {\n    if saving::writing(|draft| draft.changed) == Some(false) {\n        saving::end(|_| ());\n        return;\n    }\n",
        )
    ],
    "discard-early": [
        (
            "app/src/composer/saving.rs",
            "pub(super) async fn discard(service: Arc<Service>) {\n    let _held = SAVING.lock().await;\n",
            "pub(super) async fn discard(service: Arc<Service>) {\n",
        )
    ],
    "over-unheeded": [("app/src/composer/saving.rs", ".filter(|draft| !draft.over)", ".filter(|_| true)")],
    "core-wrong-code": [("core/src/service/sending.rs", "SAVED_TOO_LATE: i64 = 15034", "SAVED_TOO_LATE: i64 = 15033")],
    "core-codes-mixed": [("core/src/service/sending.rs", "if code == its_code", "if [15034, 11114, 2500].contains(&code) && its_code > 0")],
    "went-whatever": [("app/src/composer/saving.rs", "!draft.tries.is_empty() && draft.tries.iter().all(same)", "{ let _ = same; true }")],
    "went-empty": [("app/src/composer/saving.rs", "!draft.tries.is_empty() && ", "")],
    "went-options": [("app/src/composer/saving.rs", "chosen.is_none_or(|chosen| chosen == options)", "chosen.is_none_or(|_| *options == *options)")],
    "went-any": [("app/src/composer/saving.rs", ".iter().all(same)", ".iter().any(same)")],
    "files-lost": [("app/src/composer/saving.rs", "&existing).await?", "&existing).await.unwrap_or_default()")],
    "words-lost": [
        ("app/src/composer/editor.rs", "const ask = (kind) => { tellLast(); post", "const ask = (kind) => { post")
    ],
}
for f, o, n in B[sys.argv[1]]:
    t = open(f).read()
    assert t.count(o) == 1, (f, o)
    open(f, "w").write(t.replace(o, n))
