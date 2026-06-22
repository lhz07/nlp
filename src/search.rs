use crate::{
    INDEX_DIR,
    errors::SearchError,
    jieba::{self, JIEBA_ANALYZER},
};
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    fs,
    sync::LazyLock,
};
use tantivy::{
    Index, IndexReader, TantivyDocument,
    collector::TopDocs,
    query::{BooleanQuery, BoostQuery, Occur, Query, TermQuery},
    schema::{IndexRecordOption, Value},
    tokenizer::{LowerCaser, RemoveLongFilter, TextAnalyzer},
};

static STOP_WORDS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let file = fs::read_to_string("./search/cn_stopwords.txt").unwrap();
    file.lines().map(|s| s.to_string()).collect()
});

fn is_stop_word(word: &str) -> bool {
    STOP_WORDS.contains(word)
}

fn chars_bigger_than(word: &str, count: usize) -> bool {
    word.chars().nth(count).is_some()
}

/// detect whether a token contains any CJK character
pub fn contains_cjk(s: &str) -> bool {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{Han}]+$").unwrap());
    RE.is_match(s)
}

pub fn is_cjk_or_en(s: &str) -> bool {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z\p{Han}]+$").unwrap());
    RE.is_match(s)
}

// Use lazy static to avoid reopening the index and reloading reader every time

static INDEX: LazyLock<Index> = LazyLock::new(|| {
    let index = Index::open_in_dir(INDEX_DIR).unwrap();
    index.tokenizers().register("jieba", JIEBA_ANALYZER.clone());
    index
});
static READER: LazyLock<IndexReader> = LazyLock::new(|| INDEX.reader().unwrap());

pub fn search_index_new(query_text: &str) -> Result<Vec<(String, f32)>, SearchError> {
    let schema = INDEX.schema();

    let content = schema.get_field("content_zh")?;
    let title_field = schema.get_field("title")?;
    let path_field = schema.get_field("path")?;

    let searcher = READER.searcher();

    // =========================
    // Tokenization (unchanged)
    // =========================
    let mut jieba_analyzer = JIEBA_ANALYZER.clone();
    let mut token_stream = jieba_analyzer.token_stream(query_text);

    let mut token_freq: std::collections::HashMap<String, f32> = std::collections::HashMap::new();

    while let Some(token) = token_stream.next() {
        let t = token.text.trim();

        if !t.is_empty() && is_cjk_or_en(t) && !is_stop_word(t) && chars_bigger_than(t, 1) {
            *token_freq.entry(t.to_string()).or_insert(0.0) += 1.0;
        }
    }

    if token_freq.is_empty() {
        return Ok(Vec::new());
    }

    let tokens: Vec<(String, f32)> = token_freq.into_iter().collect();

    // =========================
    // Build query clauses
    // =========================
    let mut clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();

    for (tk, weight) in tokens.iter() {
        let term = tantivy::Term::from_field_text(content, tk);
        let term_title = tantivy::Term::from_field_text(title_field, tk);

        let content_query = TermQuery::new(term, IndexRecordOption::WithFreqsAndPositions);
        let title_query = TermQuery::new(term_title, IndexRecordOption::WithFreqsAndPositions);

        clauses.push((
            Occur::Should,
            Box::new(BoostQuery::new(Box::new(content_query), *weight)),
        ));

        clauses.push((
            Occur::Should,
            Box::new(BoostQuery::new(Box::new(title_query), 1.5 * weight)),
        ));
    }

    // =========================
    // Base boolean query
    // =========================
    let mut base_query = BooleanQuery::from(clauses);

    if tokens.len() >= 3 {
        let must_clause = BooleanQuery::from(vec![(
            Occur::Should,
            Box::new(base_query) as Box<dyn Query>,
        )]);

        base_query = must_clause;
    }

    let mut jieba_search =
        TextAnalyzer::builder(jieba::JiebaTokenizer::with_mode(jieba::JiebaMode::Search))
            .filter(RemoveLongFilter::limit(40))
            .filter(LowerCaser)
            .build();

    let mut token_stream = jieba_search.token_stream(query_text);

    let mut phrase_terms = Vec::new();

    while let Some(token) = token_stream.next() {
        let t = token.text.trim();
        if !t.is_empty() && is_cjk_or_en(t) && !is_stop_word(t) {
            phrase_terms.push(tantivy::Term::from_field_text(content, t));
        }
    }

    let mut final_query: Box<dyn Query> = Box::new(base_query);

    // Only apply phrase boost for short queries
    if phrase_terms.len() >= 2 && phrase_terms.len() <= 5 {
        let mut phrase_query = tantivy::query::PhraseQuery::new(phrase_terms);
        phrase_query.set_slop(3);

        let boosted_phrase = BoostQuery::new(Box::new(phrase_query), 1.3);

        final_query = Box::new(BooleanQuery::from(vec![
            (Occur::Must, final_query),
            (Occur::Should, Box::new(boosted_phrase)),
        ]));
    }

    // =========================
    // Execute search
    // =========================
    let top_docs = searcher.search(&final_query, &TopDocs::with_limit(1000))?;

    if top_docs.is_empty() {
        return Ok(Vec::new());
    }

    // =========================
    // Collect results
    // =========================
    let mut result = Vec::new();

    for (score, addr) in top_docs {
        let doc: TantivyDocument = searcher.doc(addr)?;

        let doc_no = doc
            .get_first(path_field)
            .and_then(|v| v.as_str())
            .ok_or(SearchError::internal("Cannot get doc id"))?;

        result.push((doc_no.to_string(), score));
    }

    Ok(result)
}

pub fn search_index(query_text: &str) -> Result<Vec<(String, f32)>, SearchError> {
    let schema = INDEX.schema();

    let content = schema.get_field("content_zh")?;
    let title_field = schema.get_field("title")?;
    let path_field = schema.get_field("path")?;

    let searcher = READER.searcher();

    // =========================
    // 1. Query tokenization + TF
    // =========================
    let mut jieba_analyzer = JIEBA_ANALYZER.clone();
    let mut token_stream = jieba_analyzer.token_stream(query_text);

    let mut tf: HashMap<String, f32> = HashMap::new();

    while let Some(token) = token_stream.next() {
        let t = token.text.trim();

        if !t.is_empty() && is_cjk_or_en(t) && !is_stop_word(t) && chars_bigger_than(t, 1) {
            *tf.entry(t.to_string()).or_insert(0.0) += 1.0;
        }
    }

    if tf.is_empty() {
        return Ok(Vec::new());
    }

    let query_len = tf.len() as f32;

    // =========================
    // 2. Build BM25F-like query
    // =========================
    let mut clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();

    for (term, freq) in tf.iter() {
        let term_c = tantivy::Term::from_field_text(content, term);
        let term_t = tantivy::Term::from_field_text(title_field, term);

        let tf_weight = 1.0 + (*freq).ln();

        // ---- content signal (main BM25) ----
        let content_q = BoostQuery::new(
            Box::new(TermQuery::new(
                term_c,
                IndexRecordOption::WithFreqsAndPositions,
            )),
            tf_weight,
        );

        // ---- title signal (BM25F-style field weight) ----
        let title_q = BoostQuery::new(
            Box::new(TermQuery::new(
                term_t,
                IndexRecordOption::WithFreqsAndPositions,
            )),
            tf_weight * 1.3,
        );

        clauses.push((Occur::Should, Box::new(content_q)));
        clauses.push((Occur::Should, Box::new(title_q)));
    }

    // =========================
    // 3. Soft match constraint
    // =========================
    let base_query = BooleanQuery::from(clauses);

    let base_query: Box<dyn Query> = if query_len >= 3.0 {
        Box::new(BooleanQuery::from(vec![(
            Occur::Should,
            Box::new(base_query) as Box<dyn Query>,
        )]))
    } else {
        Box::new(base_query)
    };

    // =========================
    // 4. Phrase / proximity (soft signal)
    // =========================
    let mut jieba_phrase =
        TextAnalyzer::builder(jieba::JiebaTokenizer::with_mode(jieba::JiebaMode::Search))
            .filter(LowerCaser)
            .build();

    let mut token_stream = jieba_phrase.token_stream(query_text);

    let mut phrase_terms = Vec::new();

    while let Some(token) = token_stream.next() {
        let t = token.text.trim();

        if !t.is_empty() && is_cjk_or_en(t) && !is_stop_word(t) {
            phrase_terms.push(tantivy::Term::from_field_text(content, t));
        }
    }

    let mut final_query: Box<dyn Query> = base_query;

    if phrase_terms.len() >= 2 && phrase_terms.len() <= 5 {
        let mut phrase_query = tantivy::query::PhraseQuery::new(phrase_terms);
        phrase_query.set_slop(3);

        let phrase_boost = BoostQuery::new(Box::new(phrase_query), 1.15);

        final_query = Box::new(BooleanQuery::from(vec![
            (Occur::Must, final_query),
            (Occur::Should, Box::new(phrase_boost)),
        ]));
    }

    // =========================
    // 5. Execute retrieval
    // =========================
    let top_docs = searcher.search(&final_query, &TopDocs::with_limit(1000))?;

    if top_docs.is_empty() {
        return Ok(Vec::new());
    }

    // =========================
    // 6. Score normalization (IMPORTANT)
    // =========================
    let mut raw_results = Vec::new();

    let mut min_score = f32::MAX;
    let mut max_score = f32::MIN;

    for (score, addr) in top_docs.iter() {
        min_score = min_score.min(*score);
        max_score = max_score.max(*score);

        let doc: TantivyDocument = searcher.doc(*addr)?;

        let doc_no = doc
            .get_first(path_field)
            .and_then(|v| v.as_str())
            .ok_or(SearchError::internal("Cannot get doc id"))?;

        raw_results.push((doc_no.to_string(), *score));
        // println!("{i} doc: {doc_no}, score: {score}");
    }

    let denom = (max_score - min_score).max(1e-6);

    let result = raw_results
        .into_iter()
        .map(|(doc, score)| {
            let norm = (score - min_score) / denom;

            // query-length normalization (stabilizes MAP/NDCG)
            let final_score = norm / (query_len.ln() + 1.0);

            (doc, final_score)
        })
        .collect::<Vec<_>>();

    Ok(result)
}
