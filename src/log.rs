use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::{collections::HashSet, fs::File, num::NonZeroU64, path::Path, time::SystemTime};

#[derive(Default)]
pub struct MatchLog {
    cursor: Cursor,
    seen: HashSet<u64>,
}

#[derive(Default)]
struct Cursor {
    created: Option<SystemTime>,
    offset: u64,
    tail: Vec<u8>,
    active: Option<u64>,
    checkpoint: Option<(u64, Vec<u8>)>,
}

impl MatchLog {
    pub fn poll(&mut self, path: &Path) -> io::Result<Vec<u64>> {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                self.cursor = Cursor::default();
                return Ok(Vec::new());
            }
            Err(e) => return Err(e),
        };

        // A truncated log can grow past the old offset between polls.
        let old = &self.cursor;
        let metadata = file.metadata()?;
        let mut next = Cursor {
            created: metadata.created().ok(),
            ..Cursor::default()
        };
        let overlap = old.tail.len() as u64;
        file.seek(SeekFrom::Start(old.offset - overlap))?;
        (&mut file).take(overlap).read_to_end(&mut next.tail)?;
        let unchanged = if let Some((offset, expected)) = &old.checkpoint {
            let mut actual = Vec::new();
            file.seek(SeekFrom::Start(*offset))?;
            (&mut file)
                .take(expected.len() as u64)
                .read_to_end(&mut actual)?;
            file.seek(SeekFrom::Start(old.offset))?;
            actual == *expected
        } else {
            true
        };
        if unchanged && next.created == old.created && next.tail == old.tail {
            next.offset = old.offset;
            next.active = old.active;
            next.checkpoint.clone_from(&old.checkpoint);
        } else {
            file.rewind()?;
            next.tail.clear();
        }

        let mut reader = BufReader::new(file.take(metadata.len().saturating_sub(next.offset)));
        let mut ids = Vec::new();
        let mut line = Vec::new();
        loop {
            line.clear();
            let n = reader.read_until(b'\n', &mut line)?;
            if !line.ends_with(b"\n") {
                break;
            }
            next.offset += n as u64;
            next.tail.extend_from_slice(&line[n.saturating_sub(256)..]);
            next.tail.drain(..next.tail.len().saturating_sub(256));
            let previous = next.active;
            let finished = completed(&line, &mut next.active);
            if next.active != previous && next.active.is_some()
                || previous.is_none() && finished.is_some()
            {
                let len = n.min(128);
                next.checkpoint = Some((next.offset - len as u64, line[n - len..].to_vec()));
            }
            ids.extend(finished);
        }
        self.cursor = next;
        ids.retain(|id| self.seen.insert(*id));
        Ok(ids)
    }
}

fn completed(line: &[u8], active: &mut Option<u64>) -> Option<u64> {
    let text = String::from_utf8_lossy(line);
    let mut words = text.split_ascii_whitespace().rev();
    let (action, id) = match (words.next()?, words.next()?, words.next()?) {
        ("(8)", "PostGame", "OnGameStateChanged:") => return active.take(),
        (action @ ("created" | "destroyed"), id, "Match") => (action, id),
        _ => return None,
    };
    let id = id.parse::<NonZeroU64>().ok()?.get();
    let ("for", lobby, "Lobby") = (words.next()?, words.next()?, words.next()?) else {
        return None;
    };
    lobby.parse::<u64>().ok()?;
    if action == "created" {
        *active = Some(id);
        return None;
    }
    if *active == Some(id) {
        *active = None;
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};

    #[test]
    fn postgame_precedes_destruction() -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new()?;
        let mut log = MatchLog::default();
        file.write_all(b"\xff 12/31 00:01:02 Lobby 6 for Match 90 destroyed\r\n")?;
        writeln!(file, "Lobby 8 for Match 14 destroyed")?;
        file.write_all(b"Lobby 4 for Match 31 created\r\nOnGameStateChanged: PostGa")?;
        assert_eq!(log.poll(file.path())?, [90, 14]);
        file.write_all(b"me (8)\r\n")?;
        assert_eq!(log.poll(file.path())?, [31]);
        writeln!(file, "Lobby 4 for Match 31 destroyed")?;
        assert!(log.poll(file.path())?.is_empty());
        Ok(())
    }

    #[test]
    fn rewrite_with_same_tail_tracks_new_match() -> io::Result<()> {
        let file = tempfile::NamedTempFile::new()?;
        let mut log = MatchLog::default();
        let prefix = |id| format!("Lobby 1 for Match {id} created\n{}\n", "x".repeat(300));
        fs::write(file.path(), prefix(21))?;
        assert!(log.poll(file.path())?.is_empty());
        fs::write(
            file.path(),
            prefix(22) + "OnGameStateChanged: PostGame (8)\n",
        )?;
        assert_eq!(log.poll(file.path())?, [22]);
        for id in [23, 24] {
            fs::write(
                file.path(),
                format!("Lobby 1 for Match {id} destroyed\n{}\n", "x".repeat(300)),
            )?;
            assert_eq!(log.poll(file.path())?, [id]);
        }
        Ok(())
    }

    #[test]
    fn rewrites_reset_active_but_not_seen() -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new()?;
        let mut log = MatchLog::default();
        writeln!(file, "Lobby 1 for Match 33 created")?;
        let path = file.path().to_owned();
        assert!(log.poll(&path)?.is_empty());
        fs::write(
            &path,
            "OnGameStateChanged: PostGame (8)\nLobby 2 for Match 72 destroyed\n",
        )?;
        assert_eq!(log.poll(&path)?, [72]);
        fs::write(
            &path,
            "Lobby 2 for Match 72 destroyed\nLobby 5 for Match 47 destroyed\n",
        )?;
        assert_eq!(log.poll(&path)?, [47]);
        file.close()?;
        assert!(log.poll(&path)?.is_empty());
        Ok(())
    }
}
