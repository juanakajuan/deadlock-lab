use std::{fs, path::Path};

pub fn scan(dir: &Path, check: fn(&Path, &str) -> Vec<usize>, violations: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            scan(&path, check, violations);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let source = fs::read_to_string(&path).unwrap();
            for line in check(&path, &source) {
                violations.push(format!("{}:{line}", path.display()));
            }
        }
    }
}
