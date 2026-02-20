mod block;
mod index;
mod logger;
mod rpc;
mod storage;

use clap::{Parser, Subcommand};
use index::{index_from_cursor, index_range};
use std::path::PathBuf;
use storage::IndexerDb;

#[derive(Parser)]
#[command(name = "indexeur")]
#[command(about = "Indexeur Ethereum avec DB SQLite")]
struct Cli {
    #[arg(long, default_value = "indexeur.db", help = "Fichier SQLite")]
    db: PathBuf,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Backfill: indexer une plage de blocs [from..=to]
    Backfill {
        #[arg(long)]
        from: u64,
        #[arg(long)]
        to: u64,
    },
    /// Indexer à partir d'un bloc donné (déprécié: utiliser sans sous-commande)
    Live {
        #[arg(long)]
        start_block: u64,
    },
}

const RPC_RETRY_DELAYS: &[u64] = &[2, 5, 10];

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let cli = Cli::parse();
    let db = IndexerDb::open(&cli.db)?;

    let provider = loop {
        match rpc::get_rpc_client().await {
            Ok(p) => break p,
            Err(e) => {
                eprintln!("Connexion WebSocket: {}", e);
                eprintln!("Vérifie RPC_URL (wss://...) et réessaie dans 2s...");
                tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
            }
        }
    };

    for (i, &delay) in RPC_RETRY_DELAYS.iter().enumerate() {
        match rpc::check_connection(&provider).await {
            Ok((chain_id, block_num)) => {
                println!("Connecté: chain_id={}, dernier bloc={}", chain_id, block_num);
                break;
            }
            Err(e) => {
                let msg = e.to_string();
                let is_rate_limit = msg.contains("1015") || msg.contains("expected value");
                eprintln!("Connexion RPC ({}/{}): {} {}", i + 1, RPC_RETRY_DELAYS.len(), if is_rate_limit { "rate-limit" } else { "erreur" }, msg);
                if i + 1 < RPC_RETRY_DELAYS.len() {
                    eprintln!("Nouvelle tentative dans {}s...", delay);
                    tokio::time::sleep(tokio::time::Duration::from_secs(delay)).await;
                } else {
                    eprintln!("On continue quand même (la boucle d'indexation réessaiera).");
                }
            }
        }
    }

    match cli.command {
        Some(Commands::Backfill { from, to }) => {
            println!("Backfill blocs {}..={}", from, to);
            let n = index_range(&provider, &db, from, to, None).await?;
            println!("Indexé {} blocs.", n);
        }
        Some(Commands::Live { start_block }) => {
            let cursor = if start_block == 0 {
                db.get_last_indexed_block()?
            } else {
                start_block
            };
            println!("Live à partir du bloc {}", cursor);
            index_from_cursor(&provider, &db, cursor, None).await?;
        }
        None => {
            let cursor = db.get_last_indexed_block()?;
            let start = if cursor == 0 {
                let mut latest = 0u64;
                for &delay in RPC_RETRY_DELAYS {
                    if let Ok(n) = block::get_latest_block_number(&provider).await {
                        latest = n;
                        break;
                    }
                    tokio::time::sleep(tokio::time::Duration::from_secs(delay)).await;
                }
                if latest == 0 {
                    return Err("Impossible d'obtenir le dernier bloc (RPC rate-limit?). Réessaie plus tard ou utilise un RPC avec clé (RPC_URL).".into());
                }
                println!("Indexation continue à partir du bloc {} (dernier en chaîne: {})", latest, latest);
                latest
            } else {
                let latest = block::get_latest_block_number(&provider).await.unwrap_or(cursor);
                println!("Indexation continue à partir du bloc {} (dernier en chaîne: {})", cursor + 1, latest);
                cursor + 1
            };
            index_from_cursor(&provider, &db, start, None).await?;
        }
    }

    Ok(())
}
