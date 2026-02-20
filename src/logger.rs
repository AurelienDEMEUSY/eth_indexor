use ethers::types::{Log, H256};

/// Passe un log tel quel (point d'extension pour décodage ABI plus tard).
pub fn parse_log(log: &Log) -> Log {
    Log {
        address: log.address,
        topics: log.topics.clone(),
        data: log.data.clone(),
        block_hash: log.block_hash,
        block_number: log.block_number,
        transaction_hash: log.transaction_hash,
        transaction_index: log.transaction_index,
        log_index: log.log_index,
        ..Default::default()
    }
}

/// Filtre les logs par topic(s). Si `topic_filter` est None, garde tous les logs.
pub fn filter_logs_by_topic(logs: Vec<Log>, topic_filter: Option<&[H256]>) -> Vec<Log> {
    let filter = match topic_filter {
        None => return logs,
        Some(t) => t.to_vec(),
    };
    logs.into_iter()
        .filter(|log| {
            filter.iter().any(|t| log.topics.iter().any(|u| u == t))
        })
        .map(|log| parse_log(&log))
        .collect()
}
