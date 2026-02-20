use ethers::middleware::Middleware;
use ethers::providers::{Provider, Ws};

/// Retourne l'URL RPC (env RPC_URL ou défaut). Utilise ws(s):// pour WebSocket.
pub fn get_rpc_url() -> String {
    std::env::var("RPC_URL").unwrap_or_else(|_| "wss://ethereum-rpc.publicnode.com".to_string())
}

/// Connexion au nœud Ethereum en WebSocket.
pub async fn connect_rpc(url: &str) -> Result<Provider<Ws>, ethers::providers::ProviderError> {
    let ws = Ws::connect(url).await?;
    Ok(Provider::new(ws))
}

/// Client RPC par défaut (WebSocket, async).
pub async fn get_rpc_client() -> Result<Provider<Ws>, ethers::providers::ProviderError> {
    connect_rpc(&get_rpc_url()).await
}

/// Vérifie que le nœud répond (chain_id + block number).
pub async fn check_connection(
    provider: &Provider<Ws>,
) -> Result<(u64, u64), ethers::providers::ProviderError> {
    let chain_id = provider.get_chainid().await?.as_u64();
    let block_number = provider.get_block_number().await?.as_u64();
    Ok((chain_id, block_number))
}
