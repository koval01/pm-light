import sys

B = {
    "none": [],
    "save-forgets": [("core/src/service/sending.rs", "        state.draft_id = Some(id.clone());\n", "")],
    "send-forgets": [("core/src/service/sending.rs", "        state.draft_id = mail.draft_id;\n", "")],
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
    "words-lost": [
        ("app/src/composer/editor.rs", "const ask = (kind) => { tellLast(); post", "const ask = (kind) => { post")
    ],
}
for f, o, n in B[sys.argv[1]]:
    t = open(f).read()
    assert t.count(o) == 1, (f, o)
    open(f, "w").write(t.replace(o, n))
