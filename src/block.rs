use ethers::middleware::Middleware;
use ethers::types::{Block, BlockId, Transaction, TransactionReceipt, H256};
use ethers::providers::{Provider, Ws};

/// Dernier numéro de bloc.
pub async fn get_latest_block_number(
    provider: &Provider<Ws>,
) -> Result<u64, ethers::providers::ProviderError> {
    Ok(provider.get_block_number().await?.as_u64())
}

/// Bloc par numéro (hashes des tx uniquement).
#[allow(dead_code)]
pub async fn get_block_by_number(
    provider: &Provider<Ws>,
    block_number: u64,
) -> Result<Option<Block<H256>>, ethers::providers::ProviderError> {
    provider.get_block(BlockId::Number(block_number.into())).await
}

/// Bloc avec transactions complètes.
pub async fn get_block_with_txs(
    provider: &Provider<Ws>,
    block_number: u64,
) -> Result<Option<Block<Transaction>>, ethers::providers::ProviderError> {
    provider
        .get_block_with_txs(BlockId::Number(block_number.into()))
        .await
}

/// Receipt d'une transaction.
#[allow(dead_code)]
pub async fn get_transaction_receipt(
    provider: &Provider<Ws>,
    tx_hash: H256,
) -> Result<Option<TransactionReceipt>, ethers::providers::ProviderError> {
    provider.get_transaction_receipt(tx_hash).await
}

/// Tous les receipts d'un bloc (plus efficace que N appels get_transaction_receipt).
pub async fn get_block_receipts(
    provider: &Provider<Ws>,
    block_number: u64,
) -> Result<Vec<TransactionReceipt>, ethers::providers::ProviderError> {
    let receipts = provider.get_block_receipts(block_number).await?;
    Ok(receipts)
}
