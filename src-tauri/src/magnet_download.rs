use std::{
    collections::HashSet,
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, Session, SessionOptions,
    limits::LimitsConfig,
};
use reqwest::Url;
use tokio::sync::watch;

use crate::{
    download_eta::EtaMeter,
    download_queue::transfer::{Bandwidth, Progress, Transfer, TransferError, TransferRecorder},
    download_resolver::ResolveError,
};

const POLL_INTERVAL: Duration = Duration::from_millis(500);
const METADATA_TIMEOUT: Duration = Duration::from_secs(25);
const DEFAULT_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.tracker.cl:1337/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://tracker.theoks.net:6969/announce",
    "udp://tracker-udp.gbitt.info:80/announce",
    "udp://explodie.org:6969/announce",
    "udp://tracker2.dler.org:80/announce",
    "udp://tracker.dler.org:6969/announce",
    "udp://tracker.bittor.pw:1337/announce",
    "udp://tracker.fnix.net:6969/announce",
    "udp://tracker.filemail.com:6969/announce",
    "udp://bittorrent-tracker.e-n-c-r-y-p-t.net:1337/announce",
    "udp://tracker.qu.ax:6969/announce",
    "http://tracker.renfei.net:8080/announce",
    "http://tracker.mywaifu.best:6969/announce",
    "http://tracker1.itzmx.com:8080/announce",
    "https://tracker.pmman.tech:443/announce",
    "https://tracker.foreverpirates.co:443/announce",
];

fn merged_trackers(uri: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut trackers = Vec::new();
    if let Ok(parsed) = Url::parse(uri) {
        for (key, value) in parsed.query_pairs() {
            if key == "tr" {
                let tracker = value.trim();
                if !tracker.is_empty() && seen.insert(tracker.to_owned()) {
                    trackers.push(tracker.to_owned());
                }
            }
        }
    }
    for tracker in DEFAULT_TRACKERS {
        if seen.insert((*tracker).to_owned()) {
            trackers.push((*tracker).to_owned());
        }
    }
    trackers
}

fn leech_only_options(download_bps: u64) -> SessionOptions {
    let download_bps = NonZeroU32::new(download_bps.min(u32::MAX as u64) as u32);
    SessionOptions {
        dht: Some(DhtSessionConfig {
            persistence: None,
            ..Default::default()
        }),
        persistence: None,
        fastresume: false,
        listen: None,
        disable_local_service_discovery: true,
        disable_upload: true,
        ratelimits: LimitsConfig {
            upload_bps: None,
            download_bps,
        },
        ..Default::default()
    }
}

fn is_supported_archive(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["zip", "7z", "rar"]
                .iter()
                .any(|supported| ext.eq_ignore_ascii_case(supported))
        })
}

/// Picks the single ZIP, 7z or RAR archive inside a torrent file listing.
fn select_single_archive(files: &[(PathBuf, u64)]) -> Result<(usize, PathBuf, u64), String> {
    if files.len() == 1 {
        let (path, size) = &files[0];
        if !is_supported_archive(path) {
            return Err(
                "The magnet link does not provide a supported ZIP, 7z or RAR archive".into(),
            );
        }
        return Ok((0, path.clone(), *size));
    }
    let mut archives = files
        .iter()
        .enumerate()
        .filter(|(_, (path, _))| is_supported_archive(path));
    let Some((index, (path, size))) = archives.next() else {
        return Err("The magnet link contains no supported ZIP, 7z or RAR archive".into());
    };
    if archives.next().is_some() {
        return Err("The magnet link contains multiple independent archives".into());
    }
    Ok((index, path.clone(), *size))
}

async fn resolve_metadata(
    session: &Arc<Session>,
    uri: &str,
) -> Result<(usize, PathBuf, u64), ResolveError> {
    let added = tokio::time::timeout(
        METADATA_TIMEOUT,
        session.add_torrent(
            AddTorrent::from_url(uri),
            Some(AddTorrentOptions {
                list_only: true,
                trackers: Some(merged_trackers(uri)),
                ..Default::default()
            }),
        ),
    )
    .await
    .map_err(|_| ResolveError::Network("Timed out waiting for magnet metadata".to_owned()))?
    .map_err(|error| ResolveError::Link(format!("Failed to resolve magnet metadata: {error}")))?;
    let AddTorrentResponse::ListOnly(listed) = added else {
        return Err(ResolveError::Link(
            "Magnet metadata lookup did not return a file list".to_owned(),
        ));
    };
    let files: Vec<(PathBuf, u64)> = listed
        .info
        .iter_file_details()
        .map(|detail| (detail.filename.to_pathbuf(), detail.len))
        .collect();
    let (index, path, size) = select_single_archive(&files).map_err(ResolveError::Link)?;
    if size == 0 {
        return Err(ResolveError::Link("The magnet archive is empty".to_owned()));
    }
    Ok((index, path, size))
}

/// Fetches torrent metadata without downloading payloads to check the archive size.
pub(crate) async fn inspect(uri: &str) -> Result<u64, ResolveError> {
    if !crate::hydra_source::is_magnet_uri(uri) {
        return Err(ResolveError::Link("Invalid magnet URI".to_owned()));
    }
    let work_dir =
        std::env::temp_dir().join(format!("legio-magnet-probe-{}", uuid::Uuid::new_v4()));
    tokio::fs::create_dir_all(&work_dir)
        .await
        .map_err(|error| {
            ResolveError::Network(format!("Could not create temp directory: {error}"))
        })?;
    let session = Session::new_with_opts(work_dir.clone(), leech_only_options(0))
        .await
        .map_err(|error| {
            ResolveError::Network(format!("Could not start torrent session: {error}"))
        })?;
    let result = resolve_metadata(&session, uri)
        .await
        .map(|(_, _, size)| size);
    session.stop().await;
    let _ = tokio::fs::remove_dir_all(&work_dir).await;
    result
}

/// Downloads a single archive from a magnet URI with uploads disabled and stops
/// the session as soon as the download completes or is stopped.
pub(crate) async fn download<R: TransferRecorder>(
    job: &mut Transfer,
    work_dir: &Path,
    finished: &Path,
    published_size: Option<u64>,
    bandwidth: &Bandwidth<'_>,
    recorder: &R,
    stopped: &mut watch::Receiver<bool>,
) -> Result<(), TransferError> {
    let uri = job.url.clone();
    if !crate::hydra_source::is_magnet_uri(&uri) {
        return Err(TransferError::Link("Invalid magnet URI".to_owned()));
    }
    tokio::fs::create_dir_all(work_dir).await.map_err(|error| {
        TransferError::Local(format!(
            "Could not create magnet download directory: {error}"
        ))
    })?;
    let initial_limit = bandwidth.limit.load(Ordering::Relaxed);
    let session = Session::new_with_opts(work_dir.to_path_buf(), leech_only_options(initial_limit))
        .await
        .map_err(|error| {
            TransferError::Network(format!("Could not start torrent session: {error}"))
        })?;

    let outcome = run_session(
        &session,
        &uri,
        job,
        work_dir,
        finished,
        published_size,
        recorder,
        stopped,
    )
    .await;

    // Always tear down the session immediately so nothing stays connected or seeds.
    session.stop().await;
    if outcome.is_ok() {
        let _ = tokio::fs::remove_dir_all(work_dir).await;
    }
    outcome
}

#[allow(clippy::too_many_arguments)]
async fn run_session<R: TransferRecorder>(
    session: &Arc<Session>,
    uri: &str,
    job: &mut Transfer,
    work_dir: &Path,
    finished: &Path,
    published_size: Option<u64>,
    recorder: &R,
    stopped: &mut watch::Receiver<bool>,
) -> Result<(), TransferError> {
    let (file_index, relative_path, archive_size) = tokio::select! {
        biased;
        _ = stopped.changed() => return Err(TransferError::Stopped),
        result = resolve_metadata(session, uri) => result?,
    };
    if !crate::download_selection::size_matches(published_size, archive_size)
        || (published_size.is_none() && job.size > 0 && archive_size != job.size)
    {
        return Err(TransferError::Link(
            "Download does not match the size published by the source".to_owned(),
        ));
    }
    if archive_size != job.size {
        recorder.save_size(archive_size).await?;
        job.size = archive_size;
    }
    let added = tokio::select! {
        biased;
        _ = stopped.changed() => return Err(TransferError::Stopped),
        result = session.add_torrent(
            AddTorrent::from_url(uri),
            Some(AddTorrentOptions {
                overwrite: true,
                only_files: Some(vec![file_index]),
                trackers: Some(merged_trackers(uri)),
                ..Default::default()
            }),
        ) => result.map_err(|error| TransferError::Link(format!("Failed to add magnet link: {error}")))?,
    };
    let handle = added
        .into_handle()
        .ok_or_else(|| TransferError::Link("Magnet torrent did not return a handle".to_owned()))?;
    let mut meter = EtaMeter::default();

    loop {
        if *stopped.borrow() {
            return Err(TransferError::Stopped);
        }
        let stats = handle.stats();
        if let Some(error) = stats.error {
            return Err(TransferError::Network(error));
        }
        let bytes = stats.progress_bytes.min(archive_size);
        let (speed, eta) = meter.update(bytes, archive_size);
        recorder
            .save_progress(Progress {
                bytes,
                speed,
                remaining_seconds: eta,
                etag: None,
            })
            .await?;
        if stats.finished {
            break;
        }
        tokio::select! {
            biased;
            _ = stopped.changed() => return Err(TransferError::Stopped),
            _ = tokio::time::sleep(POLL_INTERVAL) => {},
        }
    }

    recorder
        .save_progress(Progress {
            bytes: archive_size,
            speed: 0,
            remaining_seconds: None,
            etag: None,
        })
        .await?;
    let source_path = work_dir.join(&relative_path);
    if !source_path.is_file() {
        return Err(TransferError::Local(
            "Downloaded magnet archive could not be found".to_owned(),
        ));
    }
    tokio::fs::rename(&source_path, finished)
        .await
        .map_err(|error| {
            TransferError::Local(format!(
                "Could not finalize downloaded magnet archive: {error}"
            ))
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_single_supported_archive() {
        let files = vec![
            (PathBuf::from("README.txt"), 100),
            (PathBuf::from("game.7z"), 2048),
        ];
        let (index, path, size) = select_single_archive(&files).unwrap();
        assert_eq!(index, 1);
        assert_eq!(path, PathBuf::from("game.7z"));
        assert_eq!(size, 2048);
    }

    #[test]
    fn rejects_multiple_or_missing_archives() {
        assert!(select_single_archive(&[(PathBuf::from("setup.exe"), 10)]).is_err());
        assert!(
            select_single_archive(&[(PathBuf::from("a.zip"), 10), (PathBuf::from("b.rar"), 20),])
                .is_err()
        );
    }

    #[test]
    fn merges_and_deduplicates_magnet_trackers() {
        let uri = "magnet:?xt=urn:btih:abc&tr=udp%3A%2F%2Fcustom.example%3A6969%2Fannounce&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce";
        let trackers = merged_trackers(uri);
        assert_eq!(trackers[0], "udp://custom.example:6969/announce");
        assert_eq!(
            trackers
                .iter()
                .filter(|t| t.as_str() == "udp://tracker.opentrackr.org:1337/announce")
                .count(),
            1
        );
        assert!(trackers.len() > DEFAULT_TRACKERS.len());
    }
}
