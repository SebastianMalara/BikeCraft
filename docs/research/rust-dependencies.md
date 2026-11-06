# Dipendenze Rust selezionate

Inventario generato con `cargo metadata --offline --format-version 1` dal `Cargo.lock` del workspace. Le espressioni sono quelle dichiarate nei metadati dei pacchetti; `OR` indica alternative, `AND` condizioni cumulative. L'inventario include dipendenze transitive e macro di compilazione, non soltanto quelle dirette.

| Pacchetto | Versione | Espressione di licenza |
| --- | --- | --- |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| bumpalo | 3.20.3 | MIT OR Apache-2.0 |
| cfg-if | 1.0.4 | MIT OR Apache-2.0 |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| equivalent | 1.0.2 | Apache-2.0 OR MIT |
| generic-array | 0.14.7 | MIT |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 |
| indexmap | 2.12.1 | Apache-2.0 OR MIT |
| itoa | 1.0.15 | MIT OR Apache-2.0 |
| libc | 0.2.178 | MIT OR Apache-2.0 |
| memchr | 2.7.6 | Unlicense OR MIT |
| once_cell | 1.21.3 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.103 | MIT OR Apache-2.0 |
| quote | 1.0.42 | MIT OR Apache-2.0 |
| rustversion | 1.0.23 | MIT OR Apache-2.0 |
| ryu | 1.0.20 | Apache-2.0 OR BSL-1.0 |
| serde | 1.0.228 | MIT OR Apache-2.0 |
| serde_core | 1.0.228 | MIT OR Apache-2.0 |
| serde_derive | 1.0.228 | MIT OR Apache-2.0 |
| serde_json | 1.0.145 | MIT OR Apache-2.0 |
| sha2 | 0.10.9 | MIT OR Apache-2.0 |
| syn | 2.0.111 | MIT OR Apache-2.0 |
| typenum | 1.19.0 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.22 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| version_check | 0.9.5 | MIT/Apache-2.0 |
| wasm-bindgen | 0.2.106 | MIT OR Apache-2.0 |
| wasm-bindgen-macro | 0.2.106 | MIT OR Apache-2.0 |
| wasm-bindgen-macro-support | 0.2.106 | MIT OR Apache-2.0 |
| wasm-bindgen-shared | 0.2.106 | MIT OR Apache-2.0 |

La licenza del codice BikeCraft non è ancora stata definita: nel repository non è presente un file `LICENSE` e il README richiede esplicitamente di definirla prima di una distribuzione open source. I crate locali non sono destinati alla pubblicazione finché questa decisione non viene presa. Le licenze delle dipendenze non determinano la licenza del progetto né i diritti sugli asset e sulle fonti di terzi.
