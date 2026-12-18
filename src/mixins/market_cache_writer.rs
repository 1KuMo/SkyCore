fn defer_market_cache(
    root: &FileRoot,
    file: &ConfigPath,
    bytes: &[u8],
) -> ::core::ops::ControlFlow<Result<(), ConfigFileError>> {
    use std::sync::{OnceLock, mpsc};
    use ::core::ops::ControlFlow;

    // Only our disposable market snapshots are asynchronous. User settings,
    // locks, bindings, split bests and every other mod keep the normal API.
    if !root.bulk
        || mod_api::content::crash::current_native_mod() != Some("skyblock_core")
        || !skyblock_core::is_market_cache_file(file.as_str())
    {
        return ControlFlow::Continue(());
    }
    if bytes.len() as u64 > root.cap() {
        return ControlFlow::Break(Err(ConfigFileError::TooLarge));
    }
    if let Err(error) = check_ownership(root, file, "skyblock_core") {
        return ControlFlow::Break(Err(error));
    }
    struct Job {
        root: FileRoot,
        file: ConfigPath,
        bytes: Vec<u8>,
    }
    static WRITER: OnceLock<Result<mpsc::SyncSender<Job>, String>> = OnceLock::new();
    let writer = WRITER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<Job>(8);
        std::thread::Builder::new()
            .name("skycore-cache".to_owned())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    // Retain the engine's exact caps, owned root, no-symlink
                    // traversal, disk quota, storage lock and atomic rename.
                    // Never re-enter the hook or borrow a Game/Host on this thread.
                    let result = write_for_with_quota(
                        &job.root, &job.file, &job.bytes, "skyblock_core",
                        Some(job.root.quota()),
                    );
                    if let Err(error) = result {
                        eprintln!("skyblock_core: background market cache {}: {error}",
                            job.file.as_str());
                    }
                }
            })
            .map(|_| tx)
            .map_err(|error| error.to_string())
    });
    let tx = match writer {
        Ok(tx) => tx,
        // No worker: keep the old synchronous behaviour rather than lose data.
        Err(_) => return ControlFlow::Continue(()),
    };
    // A full queue is a cache miss, not permission to block the frame.
    let result = tx
        .try_send(Job {
            root: FileRoot {
                path: root.path.clone(),
                bulk: root.bulk,
                unlinked: root.unlinked,
                direct_storage: root.direct_storage,
            },
            file: file.clone(),
            bytes: bytes.to_vec(),
        })
        .map_err(|error| ConfigFileError::Io(error.to_string()));
    ControlFlow::Break(result)
}
