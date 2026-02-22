# Indexeur Ethereum

Indexeur Ethereum en Rust : récupère blocs, transactions, receipts et logs via un nœud RPC (WebSocket) et les stocke dans une base SQLite.

## Prérequis

- [Rust](https://www.rust-lang.org/) (édition 2021)

## Configuration

| Variable   | Description                    | Défaut                              |
|-----------|--------------------------------|--------------------------------------|
| `RPC_URL` | URL WebSocket du nœud Ethereum | `wss://ethereum-rpc.publicnode.com`  |

Pour éviter les rate-limits (erreur 1015), utilise de préférence une URL RPC avec clé (Alchemy, Infura, QuickNode, etc.).

## Installation

```bash
cargo build --release
```

## Utilisation

### Indexation en continu (par défaut)

Reprend à partir du dernier bloc indexé, ou du dernier bloc en chaîne si la base est vide :

```bash
cargo run
# ou avec un fichier DB personnalisé
cargo run -- --db /chemin/vers/indexeur.db
```

### Backfill : indexer une plage de blocs

```bash
cargo run -- backfill --from 19000000 --to 19000100
```

### Mode live à partir d’un bloc donné

```bash
cargo run -- live --start-block 20000000
```

### Options globales

| Option   | Description           | Défaut        |
|----------|-----------------------|---------------|
| `--db`   | Fichier base SQLite   | `indexeur.db` |

## Structure de la base SQLite

- **cursor** : curseur d’indexation (`last_block`)
- **blocks** : numéro, hash, parent_hash, timestamp, gas_limit, gas_used, miner
- **transactions** : hash, block_number, from/to, value, gas, gas_price, input, etc.
- **receipts** : hash, block_number, gas_used, status, contract_address
- **logs** : block_number, transaction_hash, log_index, address, topic0..3, data

Des index sont créés sur `block_number`, `from_address`, `to_address`, `address`, `topic0` pour les requêtes courantes.

## Comportement

- Connexion WebSocket au RPC ; en cas d’échec, reconnexion avec délais (2s, 5s, 10s).
- En indexation continue : backoff exponentiel (jusqu’à 300s) en cas d’erreur RPC (rate-limit, nœud inaccessible).
- Délai de 150 ms entre chaque bloc pour limiter le rate-limit.

## Licence

À définir.
