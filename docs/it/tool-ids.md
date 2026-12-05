# Id dei tool

[English](../tool-ids.md) · [Indice italiano](README.md)

Traduzione della guida alla revisione `eef22259`.

Ogni tool ha un solo id. È il nome del tool MCP e del tool esposto all'agent;
la sua forma kebab-case è il comando CLI.

## Schema

`<area>_<object>_<action>`, tutto minuscolo, con parole unite da `_`:

- **area**: `core`, `native`, `managed`, `java`, `android`, `apple`, `harmony`, `js`, `web`, `app`,
  `firmware`, `formats`, `radio`, `packets`, `db`, `assets`, `game`, `project`, `rebuild`, `build`,
  `runtime`, `adb`, `frida`, `engines`, `settings`, `plugins`, `setup`.
  L'elenco è `registry::AREAS`.
- **object**: l'oggetto su cui opera; plurale per le raccolte, come `functions`, `page`, `feed`, `inbox`.
- **action**: un verbo semplice, come `list`, `show`, `open`, `capture`, `compare`, `start`, `answer`.

Esempi: `native_functions_list`, `native_function_pseudocode`, `web_page_capture`,
`project_feed_show`, `rebuild_start`, `engines_ghidra_install`.

Gli id non possono contenere punti o spazi. Client MCP e API dei modelli ammettono soltanto
lettere, cifre, `_` e `-` nei nomi dei tool. La CLI sostituisce `_` con `-`:
`craft-anything-cli web-page-capture`.

## Regole

- I nuovi tool seguono lo schema dall'inizio; un test controlla tutti gli id.
- La funzione Rust del tool ha lo stesso nome del suo id.
- I testi per persone e agent, inclusi prompt, riepiloghi ed errori, citano i tool con i loro id.
- Il codice non decide dal nome di un tool trattato come testo. Confronta
  `Registry::canonical(name)`, che copre nomi CLI e `mcp__<server>__<name>`, legge un fatto
  dichiarato dal tool, come `Effects::CARRIES_TARGET_CONTENT`, oppure usa la costante conservata
  accanto al tool, come `PSEUDOCODE_TOOL`, `APPROVE_TOOL` o `SESSION_TOOL`.
- Anche i prompt MCP seguono lo schema: `core_feature_explain`, `native_crash_explain`,
  `core_unknowns_review`, `runtime_run_plan`, `app_graphs_compare`, `app_rebuild_claim_check`.
