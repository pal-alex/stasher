use super::*;
fn history() -> History {
    History::init(Connection::open_in_memory().unwrap()).unwrap()
}

#[test]
fn repeated_copy_moves_entry_without_losing_its_pin() -> Result<()> {
    let mut history = history();
    let clip = Clip::Text("0012".into());
    history.record(&clip)?;
    let id = history.entries()?[0].id;
    history.toggle_pin(id)?;
    history.record(&Clip::Text("other".into()))?;
    history.record(&clip)?;
    history.clear_recent()?;
    let entries = history.entries()?;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, id);
    assert_eq!(entries[0].clip, clip);
    assert!(entries[0].pinned);
    Ok(())
}

#[test]
fn text_and_binary_are_distinct_and_lossless() -> Result<()> {
    let mut history = history();
    let text = Clip::Text("  Привет\n".into());
    let image = Clip::Png("  Привет\n".as_bytes().to_vec());
    for clip in [&image, &image, &text, &Clip::Text("\t ".into())] {
        history.record(clip)?;
    }
    assert_eq!(
        history
            .entries()?
            .into_iter()
            .map(|e| e.clip)
            .collect::<Vec<_>>(),
        [text, image]
    );
    Ok(())
}

#[test]
fn pins_are_outside_the_recent_limit() -> Result<()> {
    let mut history = history();
    history.record(&Clip::Text("keep".into()))?;
    let id = history.entries()?[0].id;
    history.toggle_pin(id)?;
    for i in 0..=CAPACITY {
        history.record(&Clip::Text(i.to_string()))?;
    }
    let entries = history.entries()?;
    assert_eq!(entries.len(), CAPACITY + 1);
    assert_eq!(entries[0].id, id);
    assert_eq!(entries[1].clip, Clip::Text(CAPACITY.to_string()));
    history.toggle_pin(id)?;
    assert_eq!(history.entries()?.len(), CAPACITY);
    history.remove(entries[1].id)?;
    assert_eq!(history.entries()?.len(), CAPACITY - 1);
    Ok(())
}

#[test]
fn history_survives_an_application_restart() -> Result<()> {
    let path = std::env::temp_dir().join(format!(
        "stasher-test-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let clip = Clip::Text("copy\nexactly".into());
    let mut first = History::open(&path)?;
    first.record(&clip)?;
    let id = first.entries()?[0].id;
    first.toggle_pin(id)?;
    drop(first);
    let next = History::open(&path)?;
    assert_eq!(next.content(id)?, clip);
    assert!(next.entries()?[0].pinned);
    drop(next);
    std::fs::remove_file(path).unwrap();
    Ok(())
}
