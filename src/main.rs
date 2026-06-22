use std::path::Path;

use nlp::{assess_search, index::build_index};

fn main() {
    let mut args = std::env::args();
    args.next();
    if let Some(s) = args.next() {
        if s == "build" {
            return build_index(Path::new(args.next().unwrap().as_str())).unwrap();
        } else if s == "test" {
            if let Err(e) = assess_search(
                Path::new(args.next().unwrap().as_str()),
                args.next().unwrap().as_str(),
            ) {
                eprintln!("{e}");
            }
        }
    }
}
