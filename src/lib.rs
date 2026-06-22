use std::{collections::HashMap, fs, path::Path};

use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::{
    errors::SearchError,
    parse::{gen_topic_docs, parse_topics},
    search::search_index,
};

pub mod errors;
pub mod index;
pub mod jieba;
pub mod parse;
pub mod search;

pub const INDEX_DIR: &str = "./search/data";
// pub const DOC_PATH: &str = "./scifact/corpus.jsonl";
// pub const TOPIC_PATH: &str = "./scifact/queries.jsonl";
// pub const ASSES_PATH: &str = "./scifact/qrels/test.tsv";
pub const DOC_PATH: &str = "corpus.jsonl";
pub const TOPIC_PATH: &str = "queries.jsonl";
pub const ASSES_PATH: &str = "qrels";

pub fn assess_search(basic: &Path, assess_file: &str) -> Result<(), SearchError> {
    let assess_path = basic.join(ASSES_PATH).join(assess_file);
    let assess = gen_topic_docs(&assess_path)?;
    let topics = parse_topics(&basic.join(TOPIC_PATH))?;
    let result: HashMap<String, HashMap<String, f32>> = topics
        .into_par_iter()
        .filter_map(|topic| {
            let Some(_) = assess.get(&topic.id) else {
                return None;
            };
            let no_score = search_index(&topic.text).ok()?;
            Some((topic.id, no_score.into_iter().collect::<HashMap<_, _>>()))
        })
        .collect();
    let s = serde_json::ser::to_string(&result).unwrap();
    fs::write("./result.json", s.as_bytes())?;

    Ok(())
}
