//! Bounded-concurrency A2S_INFO batches with progress and cancellation.

use futures::StreamExt;
use tokio_util::sync::CancellationToken;

use crate::a2s::{self, QueryOptions};
use crate::model::Addr;
use crate::worker::{EventSink, UiEvent};

const PROGRESS_EVERY: usize = 100;

/// Query every address once, sending an event per result as soon as it arrives.
/// Duplicates are skipped; the order of `addrs` is the order queries start in.
pub async fn query_batch(
    addrs: Vec<Addr>,
    opts: QueryOptions,
    concurrency: usize,
    cancel: CancellationToken,
    events: EventSink,
    report_progress: bool,
) {
    let mut seen = std::collections::HashSet::new();
    let addrs: Vec<Addr> = addrs.into_iter().filter(|a| seen.insert(*a)).collect();
    let total = addrs.len();
    if report_progress {
        events.send(UiEvent::Progress { done: 0, total });
    }

    let mut results = futures::stream::iter(addrs)
        .map(|addr| async move { (addr, a2s::info(addr, opts).await) })
        .buffer_unordered(concurrency.max(1));

    let mut done = 0;
    loop {
        let next = tokio::select! {
            _ = cancel.cancelled() => return,
            n = results.next() => n,
        };
        let Some((addr, result)) = next else { break };
        done += 1;
        match result {
            Ok((info, ping)) => events.send(UiEvent::Info { addr, info, ping }),
            Err(_) => events.send(UiEvent::QueryFailed(addr)),
        }
        if report_progress && (done % PROGRESS_EVERY == 0 || done == total) {
            events.send(UiEvent::Progress { done, total });
        }
    }
    if report_progress {
        events.send(UiEvent::BatchDone);
    }
}
