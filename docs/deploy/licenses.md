# Licenze dei materiali distribuiti

La scelta MIT OR Apache-2.0 riguarda il contributo originale di BikeCraft. Titolare proposto per il 2026: **BikeCraft contributors**, da confermare. La politica su nome, logo e interfaccia resta una decisione del titolare. Il modello SolidCraft ha una licenza di marchio separata.

## Criteri di lettura

La colonna licenza vale per **ogni** voce della riga. MIT (inclusa MIT-0), BSD, Apache, Zlib, ISC, PSF, 0BSD, BSL, Unlicense, CC0 e Unicode consentono la distribuzione insieme al progetto alle rispettive condizioni di avviso e attribuzione. Nelle alternative con OR si può scegliere un ramo permissivo. AND richiede entrambe le condizioni, anche IJG (riconoscimento dell’Independent JPEG Group) o Unicode per i dati. MPL, LGPL, FIPL e i componenti con provenienza incompleta sono trattati sotto. La doppia licenza del progetto non sostituisce i termini di terzi.

## Wheel Python

Risoluzione CPython per macOS arm64 e Linux arm64/x86_64, vincolata in `deploy/selfhost/requirements.lock`. Il manifest di rilascio elenca i nomi effettivi dei wheel per ciascun archivio. I testi e gli SBOM presenti nelle directory `*.dist-info` viaggiano nei wheel originali. Hatchling, pytest, toolchain Rust e Playwright sono strumenti del builder.

| Licenza nei METADATA | Distribuzioni e versioni |
| --- | --- |
| Apache-2.0 | cadquery-ocp-novtk 8.0.1.1.0, cadquery-ocp-proxy 8.0.1.1.0, python-multipart 0.0.34 |
| Apache-2.0 OR BSD-3-Clause | cryptography 50.0.2 |
| BSD-3-Clause | click 8.5.1, httpcore 1.0.9, httpx 0.28.1, idna 3.20, pycparser 3.12, python-dotenv 1.2.4, sse-starlette 3.7.1, starlette 1.10.0, uvicorn 0.54.0 |
| MIT | PyJWT 2.15.1, annotated-types 0.8.0, anyio 4.16.0, attrs 26.1.0, h11 0.16.0, httpx-sse 0.4.3, jsonschema 4.26.0, jsonschema-specifications 2025.9.1, mcp 1.30.0, pydantic 2.14.4, pydantic-settings 2.16.3, pydantic_core 2.50.5, referencing 0.37.0, rpds-py 2026.9.1, typing-inspection 0.4.5 |
| MIT-0 | cffi 2.1.1 |
| MPL-2.0 | certifi 2026.11.20 |
| PSF-2.0 | typing_extensions 4.16.0 |

**Certifi**, MPL-2.0, è distribuibile come componente separato conservando licenza e disponibilità dei file sorgente coperti. Il bundle contiene il file dei certificati in forma leggibile. **Cryptography** incorpora OpenSSL. **CFFI** comprende codice libffi (MIT). Le licenze delle crate annidate seguono gli SBOM dei fornitori di cryptography, pydantic-core e rpds-py. I nomi comprendono anche dipendenze specifiche di altre destinazioni riportate dai fornitori.

| Licenza SBOM | Componenti annidati e versioni |
| --- | --- |
| (MIT OR Apache-2.0) AND Unicode-3.0 | unicode-ident 1.0.22, unicode-ident 1.0.24 |
| (MIT OR Apache-2.0) AND Unicode-DFS-2016 | unicode-ident 1.0.12 |
| Apache-2.0 | openssl 0.10.81, openssl 4.0.3 |
| Apache-2.0 OR BSD-3-Clause | cryptography-cffi 0.50.2, cryptography-crypto 0.50.2, cryptography-keepalive 0.50.2, cryptography-key-parsing 0.50.2, cryptography-openssl 0.50.2, cryptography-x509 0.50.2, cryptography-x509-verification 0.50.2 |
| Apache-2.0 OR GPL-2.0-only | self_cell 1.3.0 |
| Apache-2.0 OR MIT | autocfg 1.3.0, equivalent 1.0.3, idna_adapter 1.2.0, indexmap 2.14.0, portable-atomic 1.14.0, portable-atomic 1.6.0, utf16_iter 1.0.5, utf8_iter 1.0.4, uuid 1.23.4, write16 1.0.0 |
| Apache-2.0 WITH LLVM-exception | target-lexicon 0.13.3, target-lexicon 0.13.4, target-lexicon 0.13.5 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | wasi 0.14.2+wasi-0.2.4, wit-bindgen-rt 0.39.0 |
| BSD-2-Clause OR Apache-2.0 OR MIT | zerocopy 0.8.25, zerocopy-derive 0.8.25 |
| BSD-3-Clause | asn1 0.24.1, asn1_derive 0.24.1 |
| MIT | archery 1.2.3, bitvec 1.0.1, funty 2.0.0, jiter 0.19.0, lru 0.18.5, openssl-sys 0.9.117, pem 4.0.0, radium 0.7.0, rpds 1.2.1, speedate 0.18.0, strum 0.28.0, strum_macros 0.28.0, synstructure 0.13.1, tap 1.0.1, wyz 0.5.1, zmij 1.0.6 |
| MIT OR Apache-2.0 | ahash 0.8.12, arrayvec 0.7.8, base64 0.23.0, base64 0.23.1, bitflags 2.13.1, bitflags 2.9.1, bumpalo 3.19.0, cc 1.4.0, cfg-if 1.0.0, cfg-if 1.0.4, displaydoc 0.2.5, enum_dispatch 0.3.13, find-msvc-tools 0.1.9, foreign-types 0.3.2, foreign-types-shared 0.1.1, form_urlencoded 1.2.2, getrandom 0.3.3, hashbrown 0.17.1, heck 0.5.0, hex 0.4.3, idna 1.1.0, itoa 1.0.11, itoa 1.0.18, js-sys 0.3.77, lexical-parse-float 1.0.6, lexical-parse-integer 1.0.6, lexical-util 1.0.7, libc 0.2.177, libc 0.2.185, libc 0.2.189, log 0.4.27, num-bigint 0.4.6, num-integer 0.1.46, num-traits 0.2.19, once_cell 1.21.3, once_cell 1.21.4, openssl-macros 0.1.1, percent-encoding 2.3.2, pkg-config 0.3.33, proc-macro2 1.0.103, proc-macro2 1.0.107, pyo3 0.29.2, pyo3 0.29.3, pyo3 0.30.1, pyo3-build-config 0.29.2, pyo3-build-config 0.29.3, pyo3-build-config 0.30.1, pyo3-ffi 0.29.2, pyo3-ffi 0.29.3, pyo3-ffi 0.30.1, pyo3-macros 0.29.2, pyo3-macros 0.29.3, pyo3-macros 0.30.1, pyo3-macros-backend 0.29.2, pyo3-macros-backend 0.29.3, pyo3-macros-backend 0.30.1, quote 1.0.42, quote 1.0.44, quote 1.0.47, regex 1.13.1, regex-automata 0.4.18, regex-syntax 0.8.11, serde 1.0.229, serde_core 1.0.229, serde_derive 1.0.229, serde_json 1.0.151, shlex 2.0.1, smallvec 1.15.1, smallvec 1.16.2, stable_deref_trait 1.2.0, syn 2.0.111, syn 2.0.119, syn 2.0.82, syn 3.0.6, triomphe 0.1.16, url 2.5.8, vcpkg 0.2.15, version_check 0.9.5, wasm-bindgen 0.2.100, wasm-bindgen-backend 0.2.100, wasm-bindgen-macro 0.2.100, wasm-bindgen-macro-support 0.2.100, wasm-bindgen-shared 0.2.100 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | r-efi 5.2.0 |
| Unicode-3.0 | icu_collections 1.5.0, icu_locid 1.5.0, icu_locid_transform 1.5.0, icu_locid_transform_data 1.5.0, icu_normalizer 1.5.0, icu_normalizer_data 1.5.0, icu_properties 1.5.1, icu_properties_data 1.5.0, icu_provider 1.5.0, icu_provider_macros 1.5.0, litemap 0.7.3, tinystr 0.7.6, writeable 0.5.5, yoke 0.7.4, yoke-derive 0.7.4, zerofrom 0.1.4, zerofrom-derive 0.1.4, zerovec 0.10.4, zerovec-derive 0.10.3 |
| Unlicense OR MIT | aho-corasick 1.1.3, memchr 2.7.4 |
| Zlib | foldhash 0.2.0 |

## OCP, kernel e librerie native

I due wheel CadQuery 8.0.1.1.0 dichiarano Apache-2.0. Le sorgenti generate dei binding sono Apache-2.0. Le docstring ricavate dagli header OCCT restano attribuite a OPEN CASCADE SAS. Il kernel condiviso **OCCT 8.0.1** (`libTK*`) è LGPL-2.1-only con Open CASCADE exception. La distribuzione insieme a BikeCraft è condizionata a conservare avvisi, testo LGPL ed eccezione, permettere la sostituzione delle librerie e fornire accesso ai sorgenti corrispondenti nei termini applicabili. I wheel ispezionati non contengono i due testi. La distribuzione BikeCraft li accompagna in THIRD-PARTY-NOTICES.txt. Prima della pubblicazione verificare e rendere disponibili sorgenti esatti, patch e istruzioni dei binari effettivamente distribuiti. [Binding](https://github.com/CadQuery/OCP#license) · [Ricetta dei wheel](https://github.com/CadQuery/ocp-build-system) · [OCCT 8.0.1](https://github.com/Open-Cascade-SAS/OCCT/tree/V8_0_1)

L’elenco deriva dai nomi in `OCP/.dylibs` (Mac) e `cadquery_ocp_novtk.libs` (ELF Linux arm64/x86_64). Le licenze di progetto sotto indicano la verifica necessaria per la copia binaria del fornitore. Un soname da solo non identifica sorgenti, patch o opzioni di compilazione.

| Librerie | Licenza a monte e condizioni |
| --- | --- |
| OpenEXR / IlmImf, OpenEXRCore, Iex, IexMath, IlmThread, Half, Imath | BSD-3-Clause, conservare gli avvisi |
| OpenJPEG (openjp2), OpenJPH | BSD-2-Clause, conservare gli avvisi |
| WebP, WebPMux, SharpYUV | BSD-3-Clause e grant brevettuale del progetto |
| Little CMS 2, libdeflate, fmt | MIT o licenza permissiva della revisione fmt, conservare gli avvisi |
| PNG16, zlib | Libpng / Zlib, conservare gli avvisi |
| JPEG / libjpeg-turbo | IJG, BSD e zlib per le rispettive parti, riconoscere IJG |
| JPEG XR / jxrglue | Licenza permissiva del reference codec Microsoft/ITU. Verificare testo e condizioni della copia |
| LERC | Apache-2.0 |
| libc++ | Apache-2.0 WITH LLVM-exception, verificare la versione incorporata |
| FreeType | FTL oppure GPL-2.0. Verificare ramo FTL e attribuzione |
| fontconfig, libuuid (Linux) | Licenze permissive MIT/BSD per i rispettivi componenti, verificare revisione e avvisi |
| JasPer, libtiff, bzip2 (Linux per JasPer e bzip2) | JasPer-2.0, libtiff, bzip2-1.0.6. Conservare gli avvisi specifici |
| XZ/liblzma | Licenze diverse per revisione e file, tra cui pubblico dominio e 0BSD. Verificare il build |
| Zstandard | BSD-3-Clause oppure GPL-2.0, ramo BSD disponibile |
| FreeImage | FIPL-1.0 oppure GPL. Verificare il ramo, gli avvisi, i sorgenti e i codec incorporati |
| LibRaw | LGPL-2.1 oppure CDDL-1.0. Confermare opzione e sorgenti corrispondenti |
| libgomp (Linux) | GPL-3.0 con GCC Runtime Library Exception alle sue condizioni. Verificare versione e applicabilità |

**Da risolvere per la distribuzione pubblica.** L’inventario dei wheel rivela librerie ulteriori rispetto ai soli OCP/OCCT. Completare la raccolta degli avvisi e dei sorgenti corrispondenti alle build dei codec, in particolare FreeImage e LibRaw. La compatibilità di una distribuzione binaria che omette questi adempimenti non è accertata. Questi file restano negli artefatti di prova.

## Crate Rust del core, CLI e moduli WASM

`cargo metadata --locked --format-version 1` identifica tutte le 120 dipendenze esterne del workspace. Il perimetro include anche macro, dipendenze di compilazione e target condizionali. Le sei crate BikeCraft ereditano la licenza del workspace. La barra nelle vecchie dichiarazioni MIT/Apache indica licenze alternative. I testi forniti dalle crate, compresi i profili ICC CC0 di krilla, sono raccolti in THIRD-PARTY-NOTICES.txt. Riconoscimento IJG: Questo software si basa in parte sul lavoro dell’Independent JPEG Group.

| Licenza Cargo | Crate e versioni |
| --- | --- |
| (MIT OR Apache-2.0) AND IJG | jpeg-encoder 0.7.1 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | unicode-ident 1.0.22, unicode-properties 0.1.5 |
| 0BSD OR MIT OR Apache-2.0 | adler2 2.0.1 |
| Apache-2.0 OR BSL-1.0 | ryu 1.0.20 |
| Apache-2.0 OR MIT | autocfg 1.5.1, equivalent 1.0.2, indexmap 2.12.1, kurbo 0.13.1, resvg 0.47.0, rustc-hash 2.1.3, simplecss 0.2.2, svgtypes 0.16.2, usvg 0.47.0 |
| BSD-2-Clause | arrayref 0.3.9 |
| BSD-3-Clause | tiny-skia 0.12.0, tiny-skia-path 0.12.0 |
| MIT | cfg_aliases 0.2.2, color_quant 1.1.0, core_maths 0.1.1, float-cmp 0.9.0, fontconfig-parser 0.5.8, fontdb 0.23.0, generic-array 0.14.7, imagesize 0.14.0, libm 0.2.16, nix 0.31.3, pico-args 0.5.0, rgb 0.8.53, rustybuzz 0.20.1, simd-adler32 0.3.10, strict-num 0.1.1, synstructure 0.14.0, xmlwriter 0.1.0, zip 9.4.1 |
| MIT OR Apache-2.0 | arrayvec 0.7.8, base64 0.22.1, bitflags 2.13.2, block-buffer 0.10.4, bumpalo 3.20.3, cfg-if 1.0.4, cpufeatures 0.2.17, crc32fast 1.5.4, crypto-common 0.1.7, data-url 0.3.2, digest 0.10.7, euclid 0.22.14, fdeflate 0.3.7, flate2 1.1.11, font-types 0.11.3, getrandom 0.4.3, gif 0.14.2, hashbrown 0.16.1, image-webp 0.2.4, itoa 1.0.15, js-sys 0.3.83, krilla 0.8.2, krilla-svg 0.8.1, libc 0.2.191, log 0.4.35, memmap2 0.9.12, num-traits 0.2.19, once_cell 1.21.3, pdf-writer 0.14.0, pdf-writer 0.15.0, png 0.18.1, polycool 0.4.0, proc-macro2 1.0.103, quote 1.0.47, read-fonts 0.39.2, roxmltree 0.20.0, roxmltree 0.21.2, rustversion 1.0.23, serde 1.0.228, serde_core 1.0.228, serde_derive 1.0.228, serde_json 1.0.145, sha2 0.10.9, siphasher 1.0.4, skrifa 0.42.1, smallvec 1.16.5, stable_deref_trait 1.2.1, subsetter 0.2.6, syn 2.0.111, syn 3.0.9, ttf-parser 0.25.1, typed-path 0.13.0, typenum 1.19.0, unicode-bidi 0.3.18, unicode-script 0.5.9, wasm-bindgen 0.2.106, wasm-bindgen-macro 0.2.106, wasm-bindgen-macro-support 0.2.106, wasm-bindgen-shared 0.2.106, weezl 0.1.12, windows-link 0.2.1, windows-sys 0.61.2, write-fonts 0.48.1, xmp-writer 0.3.3 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | r-efi 6.0.0 |
| MIT OR Apache-2.0 OR Zlib | zune-core 0.5.3, zune-jpeg 0.5.15 |
| MIT OR Zlib OR Apache-2.0 | miniz_oxide 0.8.9, miniz_oxide 0.9.1 |
| MIT/Apache-2.0 | quick-error 2.0.1, unicode-bidi-mirroring 0.4.0, unicode-ccc 0.4.0, unicode-vo 0.1.0, version_check 0.9.5 |
| Unicode-3.0 | yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8 |
| Unlicense OR MIT | byteorder-lite 0.1.0, memchr 2.7.6 |
| Zlib | slotmap 1.1.1, zlib-rs 0.6.8 |
| Zlib OR Apache-2.0 OR MIT | bytemuck 1.25.2, bytemuck_derive 1.12.1, tinyvec 1.13.3 |

## Cataloghi, font e icone

| File o risorsa | Provenienza, licenza e compatibilità |
| --- | --- |
| `data/component_library.json`, `minivelo_presets.json`, `special_frames.json` in `src/bikecraft/` | Definizioni, parametri e preset mantenuti nel repository, senza avviso di terzi separato. MIT OR Apache-2.0 per le parti originali, restano da confermare i diritti su eventuali contributi esterni |
| `data/catalog.json` | Curatela originale e valori tecnici con riferimenti per fonte. La licenza del codice non autorizza a riprodurre i cataloghi dei fornitori. Verificare eventuali diritti sulle banche dati o sulle selezioni estratte |
| `data/assets/openframe-dl0009-v02/DL0009-as-assembled.step` | MIT, copyright 2025 openframe-cc. Riproduzione consentita con l’adiacente LICENSE.txt, uso sperimentale indicato nel catalogo |
| `crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf` e `DejaVuSansMono.ttf` | Bitstream Vera / Arev, modifiche DejaVu in pubblico dominio. Inclusi nei binari e nei WASM. Distribuibili con avvisi, limiti ai nomi modificati e alla vendita del solo font. Testo originale in `src/bikecraft/data/licenses/DejaVuSans.txt` |
| Font CSS di Studio (Inter, SF Pro Text, Segoe UI, fallback di sistema) | Selezione del font disponibile sul dispositivo. I corrispondenti file font non sono inclusi |
| Icone di Studio e `static_demo/favicon.svg` | SVG, segni e controlli inclusi nei sorgenti. Nessun pacchetto di icone o icon font esterno identificato. Politica sul marchio ancora aperta |

### Fonti del catalogo

Le righe identificano i riferimenti presenti nel JSON. Per i produttori, l’assenza di licenza di redistribuzione dei documenti originali resta un punto distinto dalla distribuzione di valori tecnici e link. Il modello Paragon privo di permesso è descritto nel catalogo, il suo file CAD non è nel pacchetto.

| Fonte | Nota di redistribuzione nel catalogo |
| --- | --- |
| [columbus-2021](https://www.columbustubi.com/wp-content/uploads/2020/12/Columbus-2021-Steel-Catalogue-v2-web.pdf) | Not established; source PDF not bundled |
| [nordest-albarda3](https://nordestcycles.com/en/product/albarda-3-frame) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [nordest-albarda3-es](https://nordestcycles.com/producto/cuadro-albarda-3) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [seido-mgv410](https://www.seido-components.com/products/mgv-fork) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [seido-mgv410-manual](https://cdn.shopify.com/s/files/1/0560/1918/9819/files/Seido_Fork_Manual.pdf?v=1723802445#page=14) | Manufacturer manual cited by link; PDF not bundled |
| [ritchey-beacon](https://ritcheylogic.com/bike/handlebars/comp-beacon-handlebar) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [ritchey-beacon-drawing](https://cdn.sanity.io/files/pbcwwn3b/production/c219fe70604c31e208185c7196d140ff65f5f519.pdf#page=1) | Manufacturer drawing cited by link; no PDF or CAD bundled |
| [tektro-cy2026-cyclocross](https://www.tektro.com/upload/Product/CY2026%20-%20Tektro.pdf#page=50) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [bfs-jbypm3019](https://www.bikefabsupply.com/yokes-mtbgravel/p/jbypm3019-plate-yoke-kit-mtb-29x26275x28-tire-for-19mm-stays-any-bb-shell) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [firsthand-paragon-t47-steel-2in](https://firsthand.bike/collections/paragon-machine-works/products/bb-shell-steel-t47-2-od-108mm) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [paragon-dr0079](https://paragonmachineworks.com/files/public-docs/DR0079.pdf) | Drawing requires permission for reproduction; linked, not bundled |
| [firsthand-paragon-dr0079](https://firsthand.bike/products/dropout-titanium-sram-udh-flat-mount-140-160-integrated-eccentric) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [openframe-v02-7d0f914](https://github.com/openframe-cc/openframe-v0.2-experimental/blob/7d0f91432d3b644b24582dff4d7fd32deeaab03f/Openframe_frame_only_V0.2.stp) | MIT, subject to inclusion of copyright and license notice; experimental research only |
| [openframe-v02-mit](https://github.com/openframe-cc/openframe-v0.2-experimental/blob/7d0f91432d3b644b24582dff4d7fd32deeaab03f/LICENSE) | MIT; bundled notice accompanies the extracted asset |
| [shimano-fc-rx820-2-product](https://bike.shimano.com/en-AU/products/components/pdp.P-FC-RX820-2.html) | Manufacturer product information cited by link; no source page or CAD bundled |
| [shimano-spec-handbook-2024-2025-v032-grx-crank](https://productinfo.shimano.com/pdfs/product/archive/2024-2025_Specifications_v032_en.pdf#page=103) | Manufacturer handbook cited by link; no source PDF or CAD bundled |
| [shimano-rt-6b750](https://bike.shimano.com/en-NA/products/components/pdp.P-RT-6B750.html) | Product information cited by link; no CAD or source page bundled |
| [shimano-rt-cl750](https://bike.shimano.com/en-NA/products/components/pdp.P-RT-CL750.html) | Product information cited by link; no CAD or source page bundled |
| [shimano-road-caliper-specs](https://productinfo.shimano.com/index.html/spec/road-brake-caliper-brake) | Product information cited by link; no CAD or source page bundled |
| [growtac-equal-flat-clearance-20220928-p2](https://growtac.com/wp/wp-content/uploads/mdbc_fm_clearance_check_en_20220928.pdf#page=2) | Manufacturer drawing cited by link; no source PDF or CAD bundled |
| [growtac-equal-flat-clearance-20220928](https://growtac.com/wp/wp-content/uploads/mdbc_fm_clearance_check_en_20220928.pdf#page=1) | Manufacturer drawing cited by link; no source PDF or CAD bundled |
| [paul-duplex-instructions](https://www.paulcomp.com/wp-content/uploads/2015/08/duplex_lever_instructions.pdf#page=2) | Manufacturer instructions cited by link; no source PDF or CAD bundled |
| [hope-pro5-straight-pull-pcd](https://www.hopetech.com/_repository/1/documents/Pro5_PCD_Straight_Pull.pdf#page=1) | Manufacturer drawing cited by link; no source PDF or CAD bundled |
| [cane-creek-hellbender-70](https://www.canecreek.com/products/hellbender-70) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [cane-creek-ec44-40-bore](https://support.canecreek.com/support/solutions/articles/62000202393-do-you-make-an-adapter-that-will-allow-me-to-use-a-tapered-fork-on-my-bike-) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [sram-force-1-wide-d2-product](https://www.sram.com/en/sram/models/fc-frc-1w-d2) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [sram-force-1-wide-d2-service](https://www.sram.com/en/service/models/fc-frc-1w-d2) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [sram-red-e1-product](https://www.sram.com/en/sram/models/fc-red-e1) | Nessuna licenza dichiarata per il materiale originale. Riferimento a specifiche tecniche. |
| [sram-road-frame-fit-2024](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=92) | Not established; source PDF not bundled |
| [dedacciai-steel-2025](https://dedacciai.com/pub/media/wysiwyg/download/dedacciai-steel-tubes-catalog-2025.pdf) | Manufacturer catalogue cited by link; PDF not bundled |
| [dedacciai-zero-2017](https://dedacciai.com/media/wysiwyg/download/steel.pdf) | Manufacturer catalogue cited by link; PDF not bundled |

## Immagine Docker

L’immagine ufficiale Python aggiunge quattro distribuzioni a quelle installate dal wheelhouse: **pip 24.0** (MIT), **setuptools 79.0.1** (MIT), **wheel 0.46.3** (MIT), **packaging 26.4** (Apache-2.0 OR BSD-2-Clause). Queste licenze consentono la ridistribuzione con gli avvisi originali. Le copie vendorizzate da pip e setuptools mantengono le proprie licenze nelle directory del fornitore. Per identificare le versioni effettive di una base successiva: `docker compose exec studio python -m pip list`. Gli archivi offline creano il venv con il Python presente sul computer.

I binari CLI e WASM includono parti della libreria standard Rust (MIT OR Apache-2.0 con avvisi separati per le componenti di terze parti). [Distribuzione e copyright di Rust 1.93.0](https://github.com/rust-lang/rust/blob/1.93.0/COPYRIGHT)

Base runtime Python 3.11 (PSF-2.0 e avvisi CPython), Debian Bookworm e pacchetti di sistema per GL, GLU e OpenMP. La licenza di BikeCraft riguarda l’applicazione. Per ogni immagine il manifest registra l’ID e la dimensione, e il file `debian-<arch>.txt` registra ogni pacchetto Debian, versione e licenze dichiarate negli avvisi Debian. I testi integrali si trovano in `/usr/share/doc/<pacchetto>/copyright` e `/usr/share/common-licenses`. Alcuni testi sono in prosa. L’immagine include programmi GPL, librerie LGPL e software con eccezioni, soggetti ai rispettivi obblighi di distribuzione, avvisi e sorgenti. Verificare le condizioni per i pacchetti della base esatta prima del push. Python di sistema dell’utente, FreeCAD e SolidCraft non sono inclusi nell’archivio offline.
