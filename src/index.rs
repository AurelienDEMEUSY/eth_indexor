use crate::block::{get_block_receipts, get_block_with_txs};
use crate::logger::filter_logs_by_topic;
use crate::storage::IndexerDb;
use ethers::types::{H256, Transaction};
use ethers::providers::{Provider, Ws};
use std::time::Duration;

#[inline(never)]
fn debug_log(block_number: u64, step: &str, hypothesis_id: &str, err: Option<&str>) {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let data = if let Some(e) = err {
        format!(r#"{{"block":{},"step":"{}","error":"{}"}}"#, block_number, step, e.replace('"', "\\\""))
    } else {
        format!(r#"{{"block":{},"step":"{}"}}"#, block_number, step)
    };
    let line = format!(
        r#"{{"sessionId":"edd7f2","location":"index.rs","message":"index_block","data":{},"hypothesisId":"{}","timestamp":{}}}"#,
        data, hypothesis_id, ts
    );
    let _ = std::fs::OpenOptions::new().create(true).append(true).open("/home/aurelien/rust/.cursor/debug-edd7f2.log").and_then(|mut f| std::io::Write::write_all(&mut f, format!("{}\n", line).as_bytes()));
}
// #endregion

/// Indexe un seul bloc : récupère bloc + receipts, filtre les logs, stocke en DB.
pub async fn index_block(
    provider: &Provider<Ws>,
    db: &IndexerDb,
    block_number: u64,
    topic_filter: Option<&[H256]>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    debug_log(block_number, "start", "E", None);
    let block = get_block_with_txs(provider, block_number)
        .await
        .map_err(|e| {
            debug_log(block_number, "fetch_block", "A", Some(&e.to_string()));
            e
        })?
        .ok_or_else(|| {
            let msg = "block not found";
            debug_log(block_number, "fetch_block", "A", Some(msg));
            msg
        })?;
    debug_log(block_number, "after_block", "A", None);
    let block_timestamp = block.timestamp.as_u64();
    let txs: &[Transaction] = block.transactions.as_slice();
    db.store_transactions(block_number, block_timestamp, txs)?;

    let receipts = get_block_receipts(provider, block_number)
        .await
        .map_err(|e| {
            debug_log(block_number, "fetch_receipts", "B", Some(&e.to_string()));
            e
        })?;
    debug_log(block_number, "after_receipts", "B", None);
    db.store_receipts(block_number, &receipts)?;
    let logs: Vec<_> = receipts.iter().flat_map(|r| r.logs.clone()).collect();
    let filtered = filter_logs_by_topic(logs, topic_filter);
    db.store_logs(block_number, &filtered)?;

    db.store_block(block_number, &block)?;
    Ok(())
}

/// Indexe une plage de blocs [from, to] (to inclus).
pub async fn index_range(
    provider: &Provider<Ws>,
    db: &IndexerDb,
    from: u64,
    to: u64,
    topic_filter: Option<&[H256]>,
) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
    let mut indexed = 0u64;
    for block_number in from..=to {
        if let Err(e) = index_block(provider, db, block_number, topic_filter).await {
            eprintln!("index block {} error: {}", block_number, e);
            continue;
        }
        indexed += 1;
    }
    Ok(indexed)
}

/// Délai entre chaque bloc pour limiter le rate-limit RPC (1015).
const DELAY_BETWEEN_BLOCKS_MS: u64 = 150;

/// Indexe en continu à partir de `cursor` (polling du dernier bloc).
/// En cas d'erreur RPC (ex. rate-limit 1015), attend et réessaie au lieu de quitter.
pub async fn index_from_cursor(
    provider: &Provider<Ws>,
    db: &IndexerDb,
    mut cursor: u64,
    topic_filter: Option<&[H256]>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut backoff_secs = 12u64;
    loop {
        let latest = match crate::block::get_latest_block_number(provider).await {
            Ok(n) => {
                backoff_secs = 12;
                n
            }
            Err(e) => {
                eprintln!("RPC error (rate-limit?): {}, backoff {}s", e, backoff_secs);
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                backoff_secs = (backoff_secs * 2).min(300);
                continue;
            }
        };
        while cursor <= latest {
            if let Err(e) = index_block(provider, db, cursor, topic_filter).await {
                let msg = e.to_string();
                let transient = msg.contains("1015")
                    || msg.contains("expected value")
                    || msg.contains("Node inaccessible")
                    || msg.contains("-32603");
                if transient {
                    eprintln!("RPC transient/bloc {} (Node inaccessible?): backoff {}s", cursor, backoff_secs);
                    tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                    backoff_secs = (backoff_secs * 2).min(300);
                    continue;
                }
                eprintln!("index block {} error: {}", cursor, e);
            } else {
                println!("Indexé bloc {}", cursor);
                backoff_secs = 12;
            }
            cursor += 1;
            tokio::time::sleep(Duration::from_millis(DELAY_BETWEEN_BLOCKS_MS)).await;
        }
        tokio::time::sleep(Duration::from_secs(12)).await;
    }
}
