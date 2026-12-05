//! Run with `cargo run -p rssr-presentation --example directory_navigation`.
use rssr_domain::EntrySummary;
use rssr_presentation::directory::{
    DirectoryModel, DirectoryPage, DirectoryState, EntriesDirectory, EntryCardRef,
    EntryDirectoryDate, EntryDirectoryMonth, Fact, JumpPage, JumpProgress, Kind,
};
use std::sync::Arc;

fn main() {
    // The caller supplies its loaded articles and the projected directory for the query.
    let articles: Vec<_> = (1..=101)
        .map(|id| {
            Arc::new(EntrySummary {
                id,
                feed_id: 1,
                title: format!("Article {id}"),
                feed_title: "Sample".into(),
                published_at: None,
                is_read: false,
                is_starred: false,
            })
        })
        .collect();
    let date = EntryDirectoryDate {
        anchor_id: "undated".into(),
        title: "无日期".into(),
        subtitle: "101".into(),
        target_page: 1,
        entry_cards: articles
            .iter()
            .enumerate()
            .map(|(index, entry)| EntryCardRef { index, id: entry.id })
            .collect(),
    };
    let directory = EntriesDirectory {
        months: vec![EntryDirectoryMonth {
            anchor_id: "month".into(),
            title: "无日期".into(),
            subtitle: "101".into(),
            target_page: 1,
            dates: vec![date],
        }],
        ..Default::default()
    };
    let page = DirectoryPage {
        current_page: 1,
        page_size: 50,
        page_start: 1,
        page_end: 50,
        active_group_anchor: Some("month".into()),
        active_directory_anchor: Some("undated".into()),
        directory: Arc::new(directory),
    };
    let model = DirectoryModel::new(Arc::new(page), Arc::new(articles));
    let mut state = DirectoryState::default();
    state.set_page(model.reset_identity("all articles".into()));
    let directory = &model.page.directory;
    let row = directory.reveal_index("undated", None, Some(101)).unwrap();
    let article = model.resolve_article(&directory.article_cards("undated")[row]).unwrap();
    let mut click = Fact::new(state.epoch(), 1, Kind::Navigate);
    click.anchor = Some(format!("entry-card-{}", article.entry.id));
    click.page = Some(article.page);
    let destination = state.receive(&click).set_page.unwrap();
    assert_eq!(destination, 3);
    let jump = JumpProgress::Waiting.observe(JumpPage::Target);
    assert_eq!(jump, JumpProgress::Arrived);
    println!("{} → 第 {} 页", article.entry.title, destination);
}
