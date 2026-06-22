use crate::errors::SearchError;
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

#[derive(Debug, Deserialize)]
pub struct Doc {
    #[serde(rename = "_id")]
    pub id: String,
    pub title: String,
    pub text: String,
}

pub fn parse_docs(path: &Path) -> Result<Vec<Doc>, SearchError> {
    let content = fs::read_to_string(path)?;
    let mut docs = Vec::new();
    for l in content.lines() {
        let doc = serde_json::de::from_str(l)?;
        docs.push(doc);
    }
    Ok(docs)
}

#[derive(Debug, Deserialize)]
pub struct Topic {
    #[serde(rename = "_id")]
    pub id: String,
    pub text: String,
}

pub fn parse_topics(path: &Path) -> Result<Vec<Topic>, SearchError> {
    let content = fs::read_to_string(path)?;
    let mut topics = Vec::new();
    for l in content.lines() {
        let topic = serde_json::de::from_str(l)?;
        topics.push(topic);
    }
    Ok(topics)
}

#[derive(Debug, Default)]
pub struct Assess {
    pub good_docs: HashSet<String>,
    pub bad_docs: HashSet<String>,
}

pub fn gen_topic_docs(path: &Path) -> Result<HashMap<String, Assess>, SearchError> {
    let mut map: HashMap<String, Assess> = HashMap::new();
    let asses = fs::read_to_string(path)?;
    let mut lines = asses.lines();
    // skip the first line
    lines.next();
    for l in lines {
        let data = l.split_whitespace().collect::<Vec<_>>();
        if data.len() != 3 {
            eprintln!("{:?}", data);
            return Err(SearchError::internal("invalid assessment"));
        }
        let topic_no = data[0].to_string();
        let doc_no = data[1];
        // let topic_no = topic_no - 1;
        let good = data[2] != "1";
        map.entry(topic_no)
            .and_modify(|docs| {
                if good {
                    docs.good_docs.insert(doc_no.to_string());
                } else {
                    docs.bad_docs.insert(doc_no.to_string());
                }
            })
            .or_insert_with(|| {
                let mut assess = Assess::default();
                if good {
                    assess.good_docs.insert(doc_no.to_string());
                } else {
                    assess.bad_docs.insert(doc_no.to_string());
                }
                assess
            });
    }
    Ok(map)
}
