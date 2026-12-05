# Estendere Craft Anything

[Indice italiano](README.md) · [Originale inglese](../extending.md)

Traduzione assistita da AI della fonte alla revisione `eef22259`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.

Le parti che si modificano più spesso hanno un punto di estensione: un trait oppure una tabella
con elementi integrati e un punto dove aggiungere i propri. Segui [AGENTS.md](../../AGENTS.md):
nessun crash, rispetto dei livelli e programmi esterni tramite `craft_anything_platform::process`.
Ogni aggiunta deve avere test.

| Cosa aggiungere | Dove | Come |
|---|---|---|
| Un tool | `crates/engine/src/tools/<area>.rs` | Un `ToolSpec`: id secondo [tool-ids.md](tool-ids.md), titolo, riepilogo, testo per principianti, toolset, effetti dichiarati correttamente, tipo dei parametri schemars e `run`; aggiungi `v.extend(<area>::specs())` in `tools/mod.rs`. Diventa comando CLI, tool MCP e chiamabile da agent e app. Funziona solo in Deep finché non è elencato in `crates/engine/src/clean_room.rs`: inseriscilo lì solo se non tocca il target oppure lo osserva dall'esterno come farebbe un visitatore o utente. |
| Un tool di livello superiore | nella relativa crate, per esempio `crates/ai/src/rebuild/tools.rs` | `ToolSpec` statici passati a `Engine::shared(session, extra)`; raggiungi l'engine con `ctx.session.ext.get::<EngineRef>()`. Non bloccare un tool su lavoro che richiama l'engine: avvialo e restituisci il controllo. |
| Un tipo di risultato da realizzare | `crates/ai/src/rebuild/kinds/` | Implementa `TargetKind`: punteggio di rilevamento, stack predefinito, sezioni del brief, check, messaggio di rifinitura formulato in base alla capacità del builder di vedere immagini (`BriefCx::sees_pictures`) e testi dell'app. Registralo con `KindRegistry::register`. |
| Un criterio di valutazione della build | `crates/ai/src/rebuild/kinds/` | Implementa `Check` (`run(&mut CheckCx) -> CheckResult`; `applies` lo esclude da alcune esecuzioni, oppure usa `DeepOnly`), poi restituiscilo da `checks` del tipo. Decidi tramite `passed`/`similarity`, mai tramite il testo. Registra confronti non misurati in `unknowns`; `can_refine` può restituire false quando un altro turno del builder non può risolverli: inoltralo nei wrapper. I programmi del check passano da `cx.stop()`; `CheckStop` porta con sé Pausa e limite temporale del ciclo, evitando attese silenziose se un passo si blocca. |
| Uno stack | `crates/ai/src/rebuild/stacks.toml` | Una voce `[[stack]]`: nome, passi del builder, frasi che lo richiedono, engine, dipendenze package.json o Cargo.toml che identificano lo stack della build, file che identificano lo stack della cartella dell'utente e toolchain di verifica (toolchains.toml). Una libreria di componenti o stile è una voce `[[library]]`: nome, frasi, stack compatibili e passi. |
| Un modo per compilare, testare o avviare un progetto | `crates/engine/src/toolchains.toml` | Una voce `[[toolchain]]`: nome, file marker, comandi build/test, messaggi per assenza di test e ricette `launch` opzionali. I marker precedenti hanno priorità; `standalone_entrypoints` rileva progetti di soli script dopo tutti i manifest. Ogni ricetta ha `file` e argv `command`: percorso esatto, suffisso in cartella fissa (`*.csproj`, `target/*.jar`) o un file per sottocartella (`cmd/*/main.go`, `*/__main__.py`). `{file}` sostituisce il percorso relativo senza shell; `{package}` è la sua cartella come `./<folder>`, `{module}` la cartella come modulo Python. `runnable_jar = true` conta solo JAR con `Main-Class` nel manifest. Solo un entrypoint radice senza wildcard rende una cartella un progetto `standalone_entrypoints`; una wildcard deve trovare esattamente un file nella scansione limitata. `local_programs` e `windows_program` sostituiscono il programma della toolchain nei comandi build, test e launch, non altri programmi come `java` di Maven. Pacchetti, Electron e Godot conservano la priorità. `stacks::Toolchain` e `toolchain_in` dell'AI riesportano questo catalogo condiviso. |
| Un coding agent | `crates/ai/src/cli_agents/adapters.rs` | Implementa `AgentAdapter` (argomenti, flag obbligatori, parsing dello stream, ripresa e controllo dell'accesso) e registralo in `AgentAdapters`. Per gli agent nativi aggiungi anche `cli_agents::KNOWN` e `BackendKind::AgentCli::suggested_models`, così Rileva li trova e Impostazioni li propone. Usa `has_model_catalog`, `model_catalog`, `validate_model` e il selettore/tool condivisi `AgentModel`/`ModelContext` per modello e ragionamento; imposta `model_catalog_depends_on_selection` se i metadati dipendono dal modello selezionato. Gli agent ACP richiedono una riga in `cli_agents::acp::ACP_AGENTS` e, se la modalità ACP riceve il modello del backend, anche in `ACP_MODEL_FLAGS`. I flag successivi alle parole della modalità vanno in `acp_mode_options`, un sottocomando finale come `stdio` di Grok Build in `acp_trailing`, e le opzioni impostate con `session/set_config_option` dopo l'apertura in `acp_session_config`. Imposta `acp_mcp_stdio_type` solo se l'elenco della sessione richiede `"type": "stdio"` per il server MCP, come Grok Build. Rifiuta in `validate_access` le modalità non supportate: Grok Build rifiuta Clean room, chat Deep e domande. Sovrascrivi opzioni di avvio ACP, configurazione del processo o `requires_acp` se serve. Aggiungi la riga a `cli_agents::grants` (`DECLARED`: server tool, approvazioni, nota durante il turno e percorso di accesso all'agent). Un test richiede che la riga esista e corrisponda ad argomenti o sessione: verifica l'effettiva esposizione dei tool, non solo l'avvio. |
| Un provider di asset | `crates/engines/src/assets/` | Implementa `AssetProvider`; `key_env` nomina la variabile d'ambiente. Se funziona sul computer o sulla rete dell'utente, fai restituire false a `needs_key`, così opera senza chiave ed è escluso dai check che la richiedono. Aggiungi modelli e prezzi a `assets.toml`. La chiave è propria del provider: `assets_key_set` con `provider`, salvata come `assets:<id>`. |
| Un engine esterno | `crates/engines/src/table.rs` | Una voce `ExternalEngine`: eseguibili, percorsi noti, scopo, versioni fissate per l'installazione con SHA-256 verificato contro il publisher. Aggiungi un id `tool_paths!` in `settings.rs` se si può indicare un'installazione personale. |
| Un front end per le build | qualsiasi punto sopra L5 | Mantieni un `rebuild::RunSet`, che accoda oltre il limite, e interrogalo con `poll`. Testalo con `RunSet::with_starter(StandIns::starter())`: le esecuzioni riportano solo quanto invia il test. |
| Un file persistente | nel modulo proprietario | Campo di versione e passo di migrazione: vedi [formati dei file](file-formats.md). |
| Schermata, controllo o dimensione desktop | `crates/ui-egui/src/` | Usa i componenti `widgets.rs` e la scala `theme.rs`; una nuova misura o colore appartiene alla scala. Vedi [design system](design-system.md). |
| Una lingua UI | `crates/ui-egui/src/i18n/` e `i18n.rs` | Catalogo TSV e voce nel registro lingue; conserva i placeholder ed esegui test dei cataloghi e `cargo xtask i18n-coverage`. Vedi [localizzazione](localization.md) per ambito e font. |

## Plugin: server MCP esterni

Qualsiasi server MCP, locale stdio o remoto Streamable HTTP, può aggiungere tool senza cambiare
codice. Aggiungilo da Settings → Plugins, con `plugins_add`
(`craft-anything-cli plugins-add --id notes --command notes-mcp --args '["--stdio"]'`),
oppure in `config.toml`. Un plugin aggiunto dal tool o dall'app chiede sempre prima di ogni
chiamata; `plugins_remove` lo rimuove.

Il blocco di configurazione resta identico all'originale, inclusi i commenti tecnici:

```toml
[[plugins.mcp]]
id = "notes"            # its toolset id; its tools become notes_<tool>
name = "Notes"          # shown to people (default: the id)
command = "notes-mcp"
args = ["--stdio"]
consent = true          # ask before each call (the default): it runs someone else's code
# enabled = false       # keep it configured but off
# env = { NOTES_DIR = "C:/notes" }

[[plugins.mcp]]
id = "docs"             # a remote server: url instead of command
url = "https://mcp.example.com/mcp"   # https, or http:// to this computer
headers = { Authorization = "Bearer …" }
```

`craft-anything-cli plugins-refresh --allow-run` lo avvia una volta e memorizza l'elenco dei tool;
dall'avvio successivo sono disponibili ovunque in un toolset separato. Gli agent MCP lo attivano
con `enable_toolset`. `plugins-list` mostra configurazione e cache.

- Un server locale parte alla prima chiamata e resta attivo per la sessione; se termina, viene
  riavviato. Quello remoto viene contattato alla prima chiamata e riceve il session id a ogni richiesta.
- Gli effetti derivano dalle annotazioni dei tool (`readOnlyHint`, `destructiveHint`,
  `openWorldHint`), più avvio di processo per i server locali o rete per quelli remoti.
  Con `consent = true` ogni chiamata chiede prima.
- I valori `env` e `headers` non sono mai mostrati da `settings_show` o `plugins_list`.
- Un nuovo trasporto implementa `engines::mcp_client::Transport` ed è passato a `McpClient::with_transport`.
- I risultati sono registrati come prove da servizio esterno (`engine: plugin:<id>`).
- Gli id sono `<plugin id>_<tool name>` in minuscolo, sostituendo gli altri caratteri con `_`;
  i conflitti vengono saltati e registrati nel log.

## Plugin: componenti WASM

Le build con `--features wasm-plugins`, disattivato per default perché compila wasmtime,
caricano anche componenti WASM. Il componente esporta `craft-anything:plugin/tools` da
[`plugin.wit`](../../crates/engines/wit/plugin.wit): `describe` restituisce tool (nome, titolo,
descrizione e schema di input) come JSON; `call(name, input)` risponde con `{"ok": …}` oppure
`{"error": "…"}`. Configuralo in `config.toml`:

```toml
[[plugins.wasm]]
id = "wordtools"        # its toolset id; its tools become wordtools_<tool>
path = "C:/plugins/wordtools.wasm"
```

- Può esportare anche, o soltanto, `craft-anything:plugin/checks`: criteri di valutazione eseguiti
  dopo i check integrati di ogni ciclo per i tipi di progetto indicati. Riceve la build come JSON,
  con percorso e dimensione di ogni file e testo delle estensioni richieste; restituisce esito,
  somiglianza opzionale 0–100 e riepilogo. I fallimenti sono mostrati al builder per correggerli.
  I provider di asset non possono essere plugin perché richiedono rete.
- Non può importare nulla: né file, rete, ambiente o orologio; i tool quindi operano senza chiedere.
- Ogni chiamata usa una nuova istanza con limite di lavoro (fuel) e 256 MiB di memoria;
  superare i limiti causa un errore.
- Componenti non caricabili e tool con id non valido o già utilizzato vengono saltati e registrati.
- Esempi Rust completi con istruzioni di build:
  [`wasm-plugin-wordcount`](../../examples/wasm-plugin-wordcount) per un tool e
  [`wasm-plugin-readme-check`](../../examples/wasm-plugin-readme-check) per un check.

### Versioni dell'API dei plugin

L'API è `package craft-anything:plugin@<version>` in `plugin.wit`, con versionamento semver.
Il plugin esporta le interfacce della versione contro cui è stato compilato,
per esempio `craft-anything:plugin/tools@0.1.0`.

- **Compatibilità: stessa major e, durante 0.x, anche stessa minor.** 0.1.0 e 0.1.7 sono compatibili,
  0.2.0 no. Craft Anything carica qualsiasi patch compatibile e rifiuta esplicitamente le altre
  («exports … for API 0.2.0; this Craft Anything speaks 0.1.0»), anziché ignorarle silenziosamente.
- **Una patch aggiunge solo campi JSON opzionali**, sia nei risultati sia negli input.
  Craft Anything e plugin devono ignorare i campi sconosciuti.
- **Una minor durante 0.x, o una major**, copre tutto il resto: funzioni nuove o cambiate,
  campi obbligatori, variazioni di significato. `API_VERSION` dell'host (`engines::wasm_plugin`)
  e package WIT avanzano insieme; un test ne verifica la corrispondenza.

Chi definisce tool a runtime, come un host WASM o un proxy per un altro protocollo, usa
`registry::RuntimeTool` con `Engine::shared_with`: nomi posseduti, schema JSON e una funzione
che distingue i tool tramite `ctx.tool`.

## Mappa del workspace

La mappa tecnica della fonte è riprodotta senza modificare nomi, livelli e comandi:

```text
crates/
  evidence   L0  Evidence records, canonical ids, confidence, unknowns, ToolError (the error contract)
  formats    L0  Standalone parsers (no workspace deps, no I/O): ELF/PE/Mach-O/WASM/DEX/APK/ASAR/plist/.NET/Go/…
  disasm     L1  Our own native engine (Clean room): decode, functions, CFG, xrefs, call graph, pseudo-C
  js         L1  JavaScript/Electron/web bundles: parse, module graph, IPC, source maps, unbundling
  analysis   L2  Analyzers producing evidence (triage, dossiers, trace, compare, app graph, rebuild ledger)
  platform   L2  Native services: owned processes, PTY capture, sandbox, engine store, atomic files
  engines    L3  Optional external engines: Ghidra bridge (Deep mode), adb, CDP, Frida, JADX, Apktool…
  engine     L4  Session, projects (.cany), workspaces (what the person is making), the inbox
                 (questions/approvals), ToolSpec registry, settings, consent, the tool list
  ai         L5  AI backends (Anthropic, OpenAI, OpenRouter, local, agent CLIs, SSH) + agent loop + crews,
                 and the rebuild workflow (study → build → check → refine)
  mcp        L5  MCP server: progressive toolsets, resources, prompts
  setup      L5  Connect to coding-agent apps; doctor; uninstall
  ui-egui    L6  The egui interface (Beginner + Experienced). The only crate that may use egui/eframe/winit/rfd.
  testkit        Test helpers and synthetic sample builders
apps/  craft-anything (desktop) · craft-anything-cli (CLI + `mcp`) · craft-anything-web (browser viewer)
xtask/ cargo xtask layers | fmt [--check] | tools [--check] | wasm | secrets [--history] | ci | version [set X.Y.Z]
```

| Livello | Responsabilità |
|---|---|
| L0 | Record delle prove e parser autonomi senza I/O. |
| L1 | Disassembler nativo e analisi dei bundle JavaScript. |
| L2 | Analizzatori e servizi di piattaforma. |
| L3 | Engine esterni opzionali. |
| L4 | Sessioni, progetti, workspace, inbox, registro dei tool e consenso. |
| L5 | Backend AI, workflow di rebuild, server MCP e configurazione degli agent. |
| L6 | Interfaccia egui; unica crate che può usare egui/eframe/winit/rfd. |

`cargo xtask layers` fa rispettare i livelli.
