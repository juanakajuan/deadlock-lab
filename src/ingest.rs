use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::num::NonZeroU64;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
struct Row {
    match_id: NonZeroU64,
    ingested_at: u64,
}

#[derive(Default)]
pub struct IngestLog {
    stamp: Option<(u64, SystemTime, u64)>,
    pending: BTreeMap<u64, u64>,
    seen: HashSet<u64>,
}

impl IngestLog {
    pub fn poll(&mut self, path: &Path) -> io::Result<Vec<u64>> {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                self.stamp = None;
                return Err(e);
            }
            Err(e) => return Err(e),
        };
        let meta = file.metadata()?;
        #[cfg(unix)]
        let inode = std::os::unix::fs::MetadataExt::ino(&meta);
        #[cfg(not(unix))]
        let inode = 0;
        let stamp = (meta.len(), meta.modified()?, inode);
        let now = UNIX_EPOCH.elapsed().unwrap_or_default().as_secs();
        let cutoff = now.saturating_sub(6 * 3600);
        if self.stamp != Some(stamp) {
            let start = meta.len().saturating_sub(64 * 1024 + 1);
            file.seek(SeekFrom::Start(start))?;
            let mut bytes = Vec::new();
            file.take(meta.len() - start).read_to_end(&mut bytes)?;
            let lines = bytes.split_inclusive(|&b| b == b'\n');
            for line in lines.skip(usize::from(start != 0)) {
                if !line.ends_with(b"\n") || !line.trim_ascii_start().starts_with(b"{") {
                    continue;
                }
                let Ok(row) = serde_json::from_slice::<Row>(line) else {
                    continue;
                };
                let id = row.match_id.get();
                if (cutoff..=now + 300).contains(&row.ingested_at) && !self.seen.contains(&id) {
                    let at = self.pending.entry(id).or_default();
                    *at = (*at).max(row.ingested_at);
                }
            }
            self.stamp = Some(stamp);
        }

        self.pending.retain(|_, at| *at >= cutoff);
        let mut ids = Vec::new();
        while ids.len() < 8 {
            let Some((id, _)) = self.pending.pop_last() else {
                break;
            };
            self.seen.insert(id);
            ids.push(id);
        }
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::IngestLog;
    use std::fs::{self, File};
    use std::io::Write;
    use std::time::UNIX_EPOCH;

    fn row(id: u64, age: u64) -> String {
        let at = UNIX_EPOCH.elapsed().unwrap().as_secs() - age;
        format!(r#"{{"match_id":{id},"ingested_at":{at},"source":"memory"}}"#)
    }

    #[test]
    fn waits_for_newline_and_reports_each_append_once() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut log = IngestLog::default();
        file.write_all(&vec![b'x'; 70_000]).unwrap();
        writeln!(file, "\ngarbage\n{}", row(0, 0)).unwrap();
        write!(file, "{}\n{}", row(57, 0), row(58, 0)).unwrap();
        assert_eq!(log.poll(file.path()).unwrap(), [57]);
        assert!(log.poll(file.path()).unwrap().is_empty());
        writeln!(file, "\n{}\n{}", row(57, 0), row(59, 0)).unwrap();
        assert_eq!(log.poll(file.path()).unwrap(), [59, 58]);
        assert!(log.poll(file.path()).unwrap().is_empty());
    }

    #[test]
    fn skips_stale_backfills_and_duplicates_across_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("matches");
        let mut log = IngestLog::default();
        assert_eq!(
            log.poll(&path).unwrap_err().kind(),
            std::io::ErrorKind::NotFound
        );
        let mut file = File::create(&path).unwrap();
        assert!(log.poll(&path).unwrap().is_empty());
        writeln!(file, "{}\n{}", row(77, 0), row(99, 21601)).unwrap();
        writeln!(
            file,
            "{}",
            serde_json::json!({"match_id": 88, "ingested_at": u64::MAX})
        )
        .unwrap();
        assert_eq!(log.poll(&path).unwrap(), [77]);
        drop(file);
        fs::rename(&path, dir.path().join("old")).unwrap();
        let mut replacement = File::create(&path).unwrap();
        writeln!(replacement, "{}\n{}", row(77, 0), row(70, 60)).unwrap();
        assert_eq!(log.poll(&path).unwrap(), [70]);
    }

    #[test]
    fn drains_unique_matches_in_descending_batches() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut log = IngestLog::default();
        for id in [6, 1, 7, 9, 2, 5, 8, 4, 3, 9] {
            writeln!(file, "{}", row(id, 0)).unwrap();
        }
        assert_eq!(log.poll(file.path()).unwrap(), [9, 8, 7, 6, 5, 4, 3, 2]);
        assert_eq!(log.poll(file.path()).unwrap(), [1]);
        assert!(log.poll(file.path()).unwrap().is_empty());
    }
}
