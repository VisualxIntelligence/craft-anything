# Stato verificato dei tool

[Indice italiano](README.md) · [Originale inglese](../tool-status.md)

Traduzione assistita da AI della fonte alla revisione `eef22259`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.

Il [catalogo dei tool](tools.md), corrispondente a `docs/tools.md` generato, elenca tutti i tool.
Questa pagina traduce gli esiti dell'audit funzionale del **16 ottobre 2026** su Windows 11
con input reali, le prove successive e i relativi fix. Sono verifiche della fonte storica,
non prove ripetute durante la traduzione.

Legenda: **Verificato** = eseguito su input reale con output plausibile controllato a campione;
**Parziale** = funziona con incompletezza nota; **Corretto** = guasto/parziale nell'audit,
poi corretto e ricontrollato; **Non verificato** = implementato ma non eseguibile nell'ambiente
dell'audit per dispositivo, engine o OS assente, con sorgenti esaminati;
**Nuovo** = aggiunto dopo l'audit, con unit test e smoke test.

## Riepilogo per toolset

| Toolset | Verificati | Parziali | Corretti | Non verificati | Note |
|---|---|---|---|---|---|
| Core: sessione, prove, triage, panoramica, report | 19 | 3 | 7 | 0 | corretti pacchetti di prove, core_session_show, report, core_target_open e triage |
| Native: elenchi, funzioni, xref, pseudo-C, byte, annotazioni | 43 | 3 | 2 | 0 | vedi limiti sotto |
| Browser / web | 10 | 1 | 2 | 0 | +3 nuovi tool di apertura/cattura/chiusura sito |
| JavaScript / Electron | 7 | 1 | 0 | 2 | il collegamento al runtime richiede un'app con debug disponibile |
| Grafi applicativi, confronto, ricostruzione | 12 | 3 | 0 | 2 | |
| Managed (.NET) | 7 | 0 | 0 | 0 | nessun decompiler C#: solo IL e struttura |
| Java | 6 | 0 | 0 | 0 | `java_vineflower_decompile` verificato su JAR reale: Commons IO 2.16.1, OpenJDK 21.0.12.1, Linux |
| Android statico | 9 | 0 | 0 | 4 | percorsi JADX/Apktool/JEB non verificati |
| Dispositivo Android, adb | 2 | 0 | 0 | 23 | nessun dispositivo collegato |
| Apple | 8 | 0 | 0 | 6 | solo Mach-O/plist sintetici; tool runtime solo macOS tranne `runtime_ui_read` e `runtime_ui_walkthrough_record`, che leggono e pilotano anche Windows con UI Automation, verificato su una finestra WinForms |
| Formati, firmware, database | 11 | 0 | 0 | 1 | |
| Runtime: cattura processi, chiamate native/UI | 0 | 0 | 0 | 5 | eseguono codice esterno; non avviati durante l'audit |
| Frida | 0 | 0 | 0 | 9 | non installato; parte della gestione sessioni è simulata nei sorgenti |
| Aggiunti dopo l'audit | — | — | — | — | 15 nuovi: `core_text_read`, `native_bytes_find`, `native_rust_binary_show`, `js_electron_fuses_show`, `formats_wasm_compare`, `packets_capture_show`, `packets_fields_show`, `engines_tshark_check`, `packets_inventory_show`, `native_objdump_run`, `native_rizin_command_run`, `native_gdb_session_begin`, `native_gdb_command_run`, `native_gdb_session_show`, `native_gdb_session_end` |

## Prova su binari reali del 21 ottobre 2026

Engine integrato, Clean room, su quattro programmi reali privati dei simboli: programma di
sistema Windows (MSVC, PE x86-64, 340 KB), tool CLI Rust (PE x86-64, 1.1 MB), libreria condivisa
Rust (ELF x86-64, 485 KB), tool CLI Go (PE x86-64, 43 MB). Valori prima → dopo il ciclo di fix:

| Programma | Funzioni | Funzioni con nome | Istruzioni | Stringhe | Tempo |
|---|---|---|---|---|---|
| Programma di sistema MSVC | 872 → 872 | 43 → 43 | 60,358 → 58,637 | 872 → 876 | 0.1 s |
| Tool Rust (PE) | 1,317 → 1,318 | 30 → 30 | 2,307,416 → 222,201 | 1,295 → 1,609 | 2.0 s → 0.2 s |
| Libreria Rust (ELF) | 571 → 561 | 17 → 17 | 385,399 → 90,680 | 144 → 298 | 0.3 s → 0.1 s |
| Tool Go | 36,536 → 43,687 | 1 → 43,686 | 3,665,388 → 3,708,492 | 127,701 → 134,759 | 3.2 s → 3.1 s |

Correzioni descritte dalla fonte:

- **Nomi delle funzioni Go.** Go conserva i nomi nella tabella delle funzioni anche senza simboli.
  Quelle voci inizializzano ora ricerca e nomi (`name_source: go_pclntab`), trovando anche
  7,726 funzioni non raggiunte altrimenti.
- **Funzioni che inglobano quelle vicine.** Una tabella switch senza limite prima del salto
  veniva letta fino a 256 voci; quelle oltre la fine trascinavano codice di altre funzioni,
  fino al limite di 60,000 istruzioni. Il totale del tool Rust era dieci volte quello reale.
  Le voci restano ora tra gli inizi delle funzioni intorno al salto; un salto all'entry di
  un'altra funzione è una tail call; quando si conoscono tutte le entry si ripetono le scansioni
  eseguite prima di scoprirne una successiva.
- **Stringhe contigue.** Rust e Go conservano testo consecutivo senza terminatori, causando
  la lettura di due letterali come uno solo. Se il codice punta dentro una stringa, ne viene
  ora iniziata una nuova in quella posizione.

## Funzionalità ancora parziali

- `native_function_pseudocode`, `native_function_study`: gli import fuori dalla tabella del
  numero di argomenti (`disasm::arity`) mostrano solo quelli impostati nel blocco chiamante.
- `native_strings_browse`: la maggior parte delle stringhe PE proviene dalle risorse;
  `section` limita l'elenco a una sezione.
- `web_page_show` con `launch` senza sito aperto vede una pagina vuota, per scelta progettuale:
  apri prima il sito con `web_site_open`.
- `web_site_open` conserva il browser per una sessione. Nella CLI ogni comando ha la propria:
  una successiva `web-site-capture` non trova il sito e lo segnala. Eseguili insieme in un
  client MCP (`craft-anything-cli mcp`), nell'app o in `rebuild` (#153).
- `web_coverage_measure`: una pagina senza script riporta copertura 0 su 0.

## Engine e utilizzo

- I tool pacchetti usano il decoder pcap/pcapng integrato: `packets_capture_show` per panoramica,
  `packets_fields_show` per campi del singolo pacchetto. `packets_inventory_show` usa tshark
  quando installato.
- Sessioni Cutter (`native_cutter_sessions_list`, `native_cutter_command_run`): **Nuove**.
  L'utente condivide una sessione con `=h& 9090` nella console Cutter. Comandi in sola lettura
  secondo l'allow-list native_rizin_command_run; contatta solo 127.0.0.1. Verificate con server
  HTTP sostitutivo, **non verificate** con Cutter reale.
- Decodifica radio (`radio_recording_decode`, `radio_decoders_list`): **Nuova**, tramite programma
  rtl_433. Verificata con rtl_433 25.12 su Windows su registrazione di pluviometro Acurite
  dai campioni pubblici rtl_433.
- Debug Rizin (`native_rizin_session_begin`, `_command_run`, `_show`, `_end`): **Nuovo**.
  Avvio, registri, righe d'errore e chiusura verificati con Rizin 0.9.1 su Windows.
  L'output console del programma sottoposto a debug non viene catturato.
- Vineflower (`java_vineflower_decompile`): **Verificato** su Linux x86-64 con OpenJDK 21.0.12.1
  e Vineflower fissato a 1.12.0, usando Apache Commons IO 2.16.1 (497 KB, 374 voci):
  253 file sorgente, exit 0. `org.apache.commons.io.FileUtils` ha restituito 1,350 righe,
  con classe e metodi di lettura presenti. Non verificati: Windows, macOS, input `.class`
  e un secondo JAR.
- Inoltre: tool Java (.class/JAR), Solana sBPF, SQLite, memoria d'indagine, report,
  apertura/cattura siti e workflow di rebuild.
