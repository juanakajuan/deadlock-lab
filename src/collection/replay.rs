use std::{
    fs,
    io::{self, Read},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Result, bail, ensure};
use serde::Deserialize;
use serde_json::json;

use crate::api;

const QUERIES: &str = include_str!("queries.json");

#[derive(Deserialize)]
struct Submission {
    job_id: String,
}

#[derive(Deserialize)]
struct Job {
    match_id: u64,
    job_id: String,
    status: String,
    format: String,
    result_urls: Option<Vec<String>>,
    error: Option<String>,
}

fn query(id: u64, queries: &[(String, String)]) -> Result<Vec<String>> {
    let sql: Vec<_> = queries.iter().map(|(_, sql)| sql).collect();
    let submission: Submission = ureq::post("https://api.deadlock-api.com/v1/matches/demo/query")
        .header("User-Agent", "DeadlockLab/0.1")
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .send_json(json!({"match_id": id, "format": "ndjson", "queries": sql}))?
        .body_mut()
        .read_json()?;
    let key = submission.job_id;
    ensure!(
        !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "invalid replay job ID"
    );
    eprintln!("Waiting for replay job {key}");
    let started = Instant::now();
    loop {
        let job: Job = api::get(&format!("matches/demo/query/{key}"))?;
        ensure!(
            job.job_id == key && job.match_id == id && job.format == "ndjson",
            "unexpected replay job"
        );
        match job.status.as_str() {
            "queued" | "running" => {
                ensure!(
                    started.elapsed() < Duration::from_secs(900),
                    "replay still pending, rerun to retry"
                );
                thread::sleep(Duration::from_secs(10));
            }
            "done" => {
                let urls = job.result_urls.unwrap_or_default();
                ensure!(urls.len() == queries.len(), "incomplete replay results");
                return Ok(urls);
            }
            _ => bail!(
                "replay job {}: {}",
                job.status,
                job.error.unwrap_or_default()
            ),
        }
    }
}

fn artifact(url: &str, path: &Path) -> Result<()> {
    let uri = url.parse::<ureq::http::Uri>()?;
    ensure!(
        uri.scheme_str() == Some("https") && uri.host() == Some("demo-extracts.deadlock-api.com"),
        "unexpected replay artifact host"
    );
    fetch(url, path, 64 * 1024 * 1024)?;
    let mut decoded =
        zstd::stream::read::Decoder::new(fs::File::open(path)?)?.take(512 * 1024 * 1024);
    let rows = serde_json::Deserializer::from_reader(io::BufReader::new(&mut decoded))
        .into_iter::<serde::de::IgnoredAny>();
    for row in rows {
        row?;
    }
    ensure!(decoded.limit() > 0, "oversized replay result");
    Ok(())
}

pub(super) fn download(dir: &Path, id: u64) -> Result<()> {
    #[derive(Deserialize)]
    struct Salts {
        match_id: u64,
        cluster_id: u32,
        replay_salt: u32,
    }

    let _lock = super::lock(dir, "demo.lock")?;
    let path = dir.join("match.dem.zst");
    if path.is_file() {
        return Ok(());
    }
    let salts: Salts = api::get(&format!("matches/{id}/salts?disable_steam=true"))?;
    ensure!(salts.match_id == id, "wrong match ID for replay");
    let url = format!(
        "http://replay{}.valve.net/1422450/{id}_{}.dem.bz2",
        salts.cluster_id, salts.replay_salt
    );
    let temp = dir.join("match.dem.tmp");
    let result = fetch_demo(&url, &temp).and_then(|()| Ok(fs::rename(&temp, path)?));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn fetch(url: &str, temp: &Path, limit: u64) -> Result<()> {
    let mut response = ureq::get(url)
        .config()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .call()?;
    ensure!(response.status().is_success(), "unexpected replay response");
    let mut reader = response.body_mut().with_config().limit(limit).reader();
    io::copy(&mut reader, &mut fs::File::create(temp)?)?;
    Ok(())
}

fn fetch_demo(url: &str, temp: &Path) -> Result<()> {
    fetch(url, temp, 1024 * 1024 * 1024)?;
    validate_demo(fs::File::open(temp)?)
}

fn validate_demo(input: impl Read) -> Result<()> {
    let mut demo = zstd::stream::read::Decoder::new(input)?.take(4 * 1024 * 1024 * 1024);
    let mut header = [0; 8];
    demo.read_exact(&mut header)?;
    ensure!(&header == b"PBDEMS2\0", "invalid Source 2 replay");
    io::copy(&mut demo, &mut io::sink())?;
    ensure!(demo.limit() > 0, "oversized demo");
    Ok(())
}

pub(super) fn events(dir: &Path, id: u64) -> Result<()> {
    let _lock = super::lock(dir, "events.lock")?;
    let path = dir.join("events-v1");
    if path.is_dir() {
        return Ok(());
    }
    let queries: Vec<(String, String)> = serde_json::from_str(QUERIES)?;
    let urls = query(id, &queries)?;
    let stage = dir.join("events-v1.tmp");
    fs::create_dir_all(&stage)?;
    for ((name, _), url) in queries.iter().zip(urls) {
        artifact(&url, &stage.join(format!("{name}.ndjson.zst")))?;
    }
    fs::write(stage.join("queries.json"), QUERIES)?;
    fs::rename(stage, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_truncated_or_non_demo_downloads() {
        let demo = zstd::encode_all(&b"PBDEMS2\0payload"[..], 1).unwrap();
        validate_demo(demo.as_slice()).unwrap();
        assert!(validate_demo(&demo[..demo.len() - 1]).is_err());
        let other = zstd::encode_all(&b"not a replay"[..], 1).unwrap();
        assert!(validate_demo(other.as_slice()).is_err());
    }
}
