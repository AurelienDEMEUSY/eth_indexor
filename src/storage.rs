
use ethers::types::{Block, Log, Transaction, TransactionReceipt};
use rusqlite::{params, Connection};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

const CURSOR_KEY: &str = "last_block";

fn to_hex(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Base de données SQLite pour l’indexeur (schéma propre, champs nommés).
pub struct IndexerDb {
    conn: Mutex<Connection>,
}

impl IndexerDb {
    /// Ouvre ou crée la DB et les tables. Crée le répertoire parent si besoin.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, rusqlite::Error> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            }
        }
        let conn = Connection::open(path)?;
        Self::init_schema(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn init_schema(conn: &Connection) -> Result<(), rusqlite::Error> {
        conn.execute_batch(
            "
            -- Curseur d’indexation
            CREATE TABLE IF NOT EXISTS cursor (
                name TEXT PRIMARY KEY,
                value INTEGER NOT NULL
            );
            INSERT OR IGNORE INTO cursor (name, value) VALUES ('last_block', 0);

            -- Blocs (number, hash, parent_hash, timestamp, gas_limit, gas_used, miner)
            CREATE TABLE IF NOT EXISTS blocks (
                block_number INTEGER PRIMARY KEY,
                hash TEXT,
                parent_hash TEXT,
                timestamp INTEGER NOT NULL,
                gas_limit TEXT NOT NULL,
                gas_used TEXT NOT NULL,
                miner TEXT
            );

            -- Transactions (hash, block_number, from_address, to_address, value, gas, gas_price, input, …)
            CREATE TABLE IF NOT EXISTS transactions (
                transaction_hash TEXT PRIMARY KEY,
                block_number INTEGER NOT NULL,
                transaction_index INTEGER NOT NULL,
                from_address TEXT NOT NULL,
                to_address TEXT,
                value TEXT NOT NULL,
                gas TEXT,
                gas_price TEXT,
                input TEXT,
                block_timestamp INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_transactions_block ON transactions(block_number);
            CREATE INDEX IF NOT EXISTS idx_transactions_from ON transactions(from_address);
            CREATE INDEX IF NOT EXISTS idx_transactions_to ON transactions(to_address);

            -- Receipts (transaction_hash, block_number, gas_used, status, contract_address)
            CREATE TABLE IF NOT EXISTS receipts (
                transaction_hash TEXT PRIMARY KEY,
                block_number INTEGER NOT NULL,
                gas_used TEXT,
                status INTEGER,
                contract_address TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_receipts_block ON receipts(block_number);

            -- Logs (block_number, transaction_hash, log_index, address, topic0..3, data)
            CREATE TABLE IF NOT EXISTS logs (
                block_number INTEGER NOT NULL,
                transaction_hash TEXT NOT NULL,
                log_index INTEGER NOT NULL,
                address TEXT NOT NULL,
                topic0 TEXT,
                topic1 TEXT,
                topic2 TEXT,
                topic3 TEXT,
                data TEXT,
                PRIMARY KEY (block_number, transaction_hash, log_index)
            );
            CREATE INDEX IF NOT EXISTS idx_logs_block ON logs(block_number);
            CREATE INDEX IF NOT EXISTS idx_logs_address ON logs(address);
            CREATE INDEX IF NOT EXISTS idx_logs_topic0 ON logs(topic0);
            ",
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO cursor (name, value) VALUES (?1, 0)",
            rusqlite::params![CURSOR_KEY],
        )?;
        Ok(())
    }

    /// Enregistre un bloc et met à jour le curseur.
    pub fn store_block(
        &self,
        block_number: u64,
        block: &Block<Transaction>,
    ) -> Result<(), rusqlite::Error> {
        let hash = block.hash.as_ref().map(|h| to_hex(h.as_ref()));
        let parent_hash = to_hex(block.parent_hash.as_ref());
        let timestamp = block.timestamp.as_u64() as i64;
        let gas_limit = block.gas_limit.to_string();
        let gas_used = block.gas_used.to_string();
        let miner = block.author.as_ref().map(|a| to_hex(a.as_ref()));

        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidParameterName("lock".into()))?;
        conn.execute(
            "INSERT OR REPLACE INTO blocks (block_number, hash, parent_hash, timestamp, gas_limit, gas_used, miner) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                block_number as i64,
                hash,
                parent_hash,
                timestamp,
                gas_limit,
                gas_used,
                miner,
            ],
        )?;
        conn.execute(
            "UPDATE cursor SET value = ?1 WHERE name = ?2",
            params![block_number as i64, CURSOR_KEY],
        )?;
        Ok(())
    }

    /// Enregistre les transactions d’un bloc (transaction_hash, from_address, to_address, value, gas, …).
    pub fn store_transactions(
        &self,
        block_number: u64,
        block_timestamp: u64,
        txs: &[Transaction],
    ) -> Result<(), rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidParameterName("lock".into()))?;
        for (tx_index, tx) in txs.iter().enumerate() {
            let transaction_hash = to_hex(tx.hash.as_ref());
            let from_address = to_hex(tx.from.as_ref());
            let to_address = tx.to.as_ref().map(|a| to_hex(a.as_ref()));
            let value = tx.value.to_string();
            let gas = tx.gas.to_string();
            let gas_price = tx.gas_price.as_ref().map(|g| g.to_string());
            let input = to_hex(tx.input.as_ref());
            conn.execute(
                "INSERT OR REPLACE INTO transactions (transaction_hash, block_number, transaction_index, from_address, to_address, value, gas, gas_price, input, block_timestamp) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    transaction_hash,
                    block_number as i64,
                    tx_index as i64,
                    from_address,
                    to_address,
                    value,
                    gas,
                    gas_price,
                    input,
                    block_timestamp as i64,
                ],
            )?;
        }
        Ok(())
    }

    /// Enregistre les receipts (transaction_hash, block_number, gas_used, status, contract_address).
    pub fn store_receipts(
        &self,
        block_number: u64,
        receipts: &[TransactionReceipt],
    ) -> Result<(), rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidParameterName("lock".into()))?;
        for r in receipts {
            let transaction_hash = to_hex(r.transaction_hash.as_ref());
            let gas_used = r.gas_used.map(|g| g.to_string());
            let status = r.status.map(|s| s.as_u64() as i64);
            let contract_address = r.contract_address.as_ref().map(|a| to_hex(a.as_ref()));
            conn.execute(
                "INSERT OR REPLACE INTO receipts (transaction_hash, block_number, gas_used, status, contract_address) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    transaction_hash,
                    block_number as i64,
                    gas_used,
                    status,
                    contract_address,
                ],
            )?;
        }
        Ok(())
    }

    /// Enregistre les logs (address, topic0..3, data).
    pub fn store_logs(&self, block_number: u64, logs: &[Log]) -> Result<(), rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidParameterName("lock".into()))?;
        for log in logs {
            let transaction_hash = log
                .transaction_hash
                .as_ref()
                .map(|h| to_hex(h.as_ref()))
                .unwrap_or_default();
            let log_index = log.log_index.map(|u| u.as_u64()).unwrap_or(0) as i64;
            let address = to_hex(log.address.as_ref());
            let topic0 = log.topics.get(0).map(|t| to_hex(t.as_ref()));
            let topic1 = log.topics.get(1).map(|t| to_hex(t.as_ref()));
            let topic2 = log.topics.get(2).map(|t| to_hex(t.as_ref()));
            let topic3 = log.topics.get(3).map(|t| to_hex(t.as_ref()));
            let data = to_hex(log.data.as_ref());
            conn.execute(
                "INSERT OR REPLACE INTO logs (block_number, transaction_hash, log_index, address, topic0, topic1, topic2, topic3, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    block_number as i64,
                    transaction_hash,
                    log_index,
                    address,
                    topic0,
                    topic1,
                    topic2,
                    topic3,
                    data,
                ],
            )?;
        }
        Ok(())
    }

    /// Dernier bloc indexé (0 si vide).
    pub fn get_last_indexed_block(&self) -> Result<u64, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidParameterName("lock".into()))?;
        let v: i64 = conn
            .query_row("SELECT value FROM cursor WHERE name = ?1", [CURSOR_KEY], |row| {
                row.get(0)
            })
            .unwrap_or(0);
        Ok(v as u64)
    }
}
