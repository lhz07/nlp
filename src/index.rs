use crate::{DOC_PATH, INDEX_DIR, errors::SearchError, jieba::JIEBA_ANALYZER, parse::parse_docs};
use regex::Regex;
use std::{fs, path::Path, sync::LazyLock};
use tantivy::{
    Index, TantivyDocument,
    schema::{IndexRecordOption, STORED, Schema, TextFieldIndexing, TextOptions},
};

pub fn preprocess_text(text: &str) -> String {
    static RE1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-zA-Z])(\p{Han})").unwrap());
    static RE2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\p{Han})([a-zA-Z])").unwrap());
    static RE3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
    let iter1 = RE1.replace_all(text, "$1 $2");
    let iter2 = RE2.replace_all(&iter1, "$1 $2");
    RE3.replace_all(&iter2, " ").to_string()
}

/// Create schema, register tokenizers, and index .txt files.
pub fn build_index(basic: &Path) -> Result<(), SearchError> {
    // schema
    let mut schema_builder = Schema::builder();

    // prepare indexing options per-field with tokenizer name
    let zh_indexing = TextFieldIndexing::default()
        .set_tokenizer("jieba")
        .set_index_option(IndexRecordOption::WithFreqsAndPositions);

    let text_options_zh = TextOptions::default()
        .set_indexing_options(zh_indexing)
        .set_stored();

    let content_zh = schema_builder.add_text_field("content_zh", text_options_zh.clone());
    let title_field = schema_builder.add_text_field("title", text_options_zh);
    let no_field = schema_builder.add_text_field("path", STORED);

    let schema = schema_builder.build();

    // create index folder (overwrite if exists)
    let index_path = Path::new(INDEX_DIR);
    if index_path.exists() && index_path.is_dir() {
        fs::remove_dir_all(index_path)?;
    }
    fs::create_dir_all(index_path)?;
    // #[cfg(debug_assertions)]
    // let processed_path = index_path.join("processed_text");
    // #[cfg(debug_assertions)]
    // fs::create_dir(&processed_path)?;

    let index = Index::create_in_dir(index_path, schema.clone())?;

    // Register jieba tokenizer for Chinese
    index.tokenizers().register("jieba", JIEBA_ANALYZER.clone());

    // writer
    let mut writer = index.writer(50_000_000)?;
    let docs = parse_docs(&basic.join(DOC_PATH))?;
    for d in docs {
        let content = d.text;
        let text = preprocess_text(&content);
        // save processed text for debugging
        // #[cfg(debug_assertions)]
        // fs::write(processed_path.join(&d.docno).with_extension("txt"), &text)?;
        let mut doc = TantivyDocument::default();
        // store the same raw text into all analysis fields: per-field tokenizer will break it differently
        doc.add_text(content_zh, &text);
        doc.add_text(title_field, &d.title);
        doc.add_text(no_field, &d.id);
        writer.add_document(doc)?;
    }

    writer.commit()?;
    println!("Index built at '{}'", INDEX_DIR);
    Ok(())
}
