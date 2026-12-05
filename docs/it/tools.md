# Tool

[English](../tools.md) · [Indice italiano](README.md)

Traduzione dell’elenco generato da `cargo xtask tools` alla revisione `eef22259`.
Gli id e l’ordine sono quelli della fonte. I nomi italiani riprendono il catalogo dell’app e
le proposte per le stringhe ancora in attesa; alcune etichette restano quindi inglesi nell’app.
Traduzione assistita da AI; revisione madrelingua pendente.

**311 tool dell’engine** in 17 toolset. Ciascuno è un tool MCP, un comando CLI
(`craft-anything-cli <id with dashes>`) e un tool chiamabile dall’agent. I livelli AI e setup
ne aggiungono altri (`rebuild_*`, `assets_key_*`, `ai_models_list`, `ai_model_set`, `setup_*`);
`craft-anything-cli commands` li elenca tutti. La guida [OpenCode](opencode.md) descrive i tool
per selezionare modello e ragionamento.

## Funzioni essenziali (`core`, 37)

- `core_target_open`: Apri
- `core_target_close`: Chiudi
- `core_session_show`: Stato della sessione
- `core_targets_list`: Elenca i target aperti
- `core_target_select`: Cambia target
- `core_evidence_show`: Prove finora
- `core_evidence_export`: Esporta le prove
- `core_evidence_import`: Importa le prove
- `core_unknowns_show`: Domande aperte
- `core_unknown_add`: Registra una domanda aperta
- `core_unknown_edit`: Aggiorna una domanda aperta
- `core_unknown_verify`: Controlla una risposta
- `core_evidence_groups_list`: Risultati salvati per tipo
- `core_archive_show`: Inventaria un archivio o un pacchetto di app
- `core_archive_extract`: Estrai un archivio
- `core_archives_compare`: Confronta due artefatti
- `core_person_ask`: Chiedi alla persona
- `core_action_approve`: Approva un'azione dell'agent
- `assets_image_generate`: Genera un'immagine
- `assets_model_generate`: Genera un modello 3D
- `core_investigation_show`: Indagine finora
- `core_brief_write`: Scrivi il brief
- `core_plan_update`: Aggiorna il piano
- `core_hypothesis_record`: Registra un'ipotesi
- `core_hypothesis_update`: Aggiorna un'ipotesi
- `core_finding_record`: Registra un risultato
- `core_finding_edit`: Aggiorna un risultato
- `core_handoff_write`: Scrivi il passaggio di consegne
- `core_journal_read`: Leggi il diario
- `core_report_save`: Salva un report
- `core_report_write`: Scrivi un report leggibile
- `core_overview_show`: Panoramica
- `native_function_study`: Dossier della funzione
- `core_feature_find`: Traccia una funzione
- `core_target_triage`: Cos'è questo?
- `core_evidence_browse`: Sfoglia le prove
- `core_text_read`: Leggi un file di testo

## Programmi (codice nativo) (`native`, 55)

- `native_cursor_show`: Dove sono
- `native_functions_list`: Elenca le funzioni
- `native_sections_list`: Elenca i segmenti
- `native_strings_browse`: Elenca le stringhe
- `native_named_addresses_list`: Elenca i nomi
- `native_open_documents_list`: Elenca i documenti
- `native_bookmarks_show`: Elenca i segnalibri
- `native_functions_search`: Cerca funzioni
- `native_strings_find`: Cerca stringhe
- `native_bytes_show`: Leggi i byte
- `native_address_offset_show`: Da indirizzo a offset nel file
- `native_xrefs_list`: Riferimenti incrociati
- `native_name_show`: Nome all'indirizzo
- `native_comment_read`: Leggi il commento
- `native_inline_comment_read`: Leggi il commento in linea
- `native_function_show`: Informazioni sulla funzione
- `native_function_disassemble`: Assembly della funzione
- `native_function_callees_list`: Cosa chiama
- `native_function_callers_list`: Chi lo chiama
- `native_function_references_list`: Riferimenti della funzione
- `native_function_pseudocode`: Decompila
- `native_function_address_show`: Indirizzo della funzione
- `native_function_instructions_list`: Istruzioni della funzione
- `native_function_find`: In quale funzione si trova
- `native_instruction_show`: Ispeziona un'istruzione
- `native_call_site_resolve`: Risolvi una chiamata
- `native_data_show`: Ispeziona i dati
- `native_name_set`: Dai un nome a un indirizzo
- `native_names_set`: Dai un nome a molti indirizzi
- `native_comment_write`: Scrivi un commento
- `native_inline_comment_write`: Scrivi un commento in linea
- `native_bookmark_add`: Segnalibro
- `native_bookmark_remove`: Rimuovi il segnalibro
- `native_function_label`: Annota una funzione
- `native_cursor_address_show`: Indirizzo del cursore
- `native_cursor_function_show`: Funzione del cursore
- `native_document_show`: Documento corrente
- `native_cursor_goto`: Vai all'indirizzo
- `native_cursor_forward`: Indirizzo successivo
- `native_cursor_back`: Indirizzo precedente
- `native_call_graph_show`: Grafo delle chiamate
- `native_call_path_find`: Percorso di chiamata
- `native_functions_decompile`: Decompila in blocco
- `native_name_xrefs_list`: Riferimenti a un nome
- `native_api_show`: Confine dell'API
- `native_value_flow_show`: Flusso dei valori
- `native_dos_image_show`: Immagine di caricamento DOS
- `native_address_show`: Cosa c'è a questo indirizzo
- `native_bytes_find`: Cerca byte
- `app_builds_line_up`: Abbina le funzioni tra due build
- `native_source_folder_write`: Scrivi pseudo-C in una cartella
- `native_objdump_run`: output di objdump
- `native_rizin_command_run`: Comando Rizin
- `native_cutter_sessions_list`: Elenca le sessioni Cutter condivise
- `native_cutter_command_run`: Comando di Cutter

## App Apple (`apple`, 14)

- `apple_objc_classes_list`: Classi Objective-C
- `apple_objc_protocols_list`: Protocolli Objective-C
- `apple_swift_types_list`: Tipi Swift
- `apple_dispatch_show`: Metadati di dispatch
- `apple_ui_action_trace`: Traccia un'azione dell'interfaccia
- `apple_macho_show`: Struttura Mach-O
- `apple_signature_show`: Firma del codice
- `apple_plist_show`: Elenco di proprietà
- `apple_slices_list`: Architetture
- `apple_swift_symbols_demangle`: Demangla i simboli Swift
- `apple_nib_decode`: Documenti di Interface Builder
- `apple_archive_decode`: Keyed archive
- `apple_assets_list`: Catalogo degli asset
- `apple_dylibs_resolve`: Risoluzione delle librerie

## Formati dei file (`formats`, 37)

- `web_recording_show`: Ispeziona una registrazione di rete
- `native_pe_resources_list`: Risorse di Windows
- `native_layout_show`: Disposizione binaria
- `native_crash_show`: Dump di un crash
- `native_go_binary_show`: Dettagli di un programma Go
- `formats_wasm_module_show`: Modulo WebAssembly
- `formats_evm_interface_show`: Interfaccia dello smart contract
- `formats_sbpf_show`: Programma Solana (sBPF)
- `formats_sbpf_disassemble`: Disassembla codice sBPF
- `firmware_regions_list`: Zone del firmware
- `firmware_image_extract`: Estrai il firmware
- `core_packed_files_list`: File impacchettati dentro un file
- `core_packed_files_unpack`: Estrai i file impacchettati
- `formats_bytecode_show`: File Python compilato
- `game_archives_list`: Elenca gli archivi di un gioco
- `game_pak_list`: Elenca un pak Unreal
- `game_iostore_list`: Elenca un contenitore Unreal IoStore
- `game_unity_list`: Elenca un file di asset Unity
- `game_unity_bundle_list`: Elenca un bundle Unity
- `game_unity_asset_export`: Estrai un asset da un gioco Unity
- `game_unreal_texture_export`: Estrai una texture da un gioco Unreal
- `game_pak_extract`: Estrai file da un pak Unreal
- `game_unreal_sound_export`: Estrai un suono da un gioco Unreal
- `game_unity_code_names_show`: Leggi i metadati IL2CPP di un gioco Unity
- `app_folder_explain`: Capisci su cosa è costruita un'app installata
- `native_rust_binary_show`: Dettagli di un programma Rust
- `native_library_calls_list`: Cosa importa un programma
- `native_offered_symbols_list`: Cosa esporta un programma
- `native_publisher_show`: Chi ha firmato questo programma Windows
- `formats_ai_weights_show`: File di un modello di AI
- `formats_wasm_compare`: Confronta interfacce WebAssembly
- `packets_capture_show`: Panoramica della cattura dei pacchetti
- `packets_fields_show`: Campi del pacchetto
- `engines_tshark_check`: Controllo dei tool Wireshark
- `packets_inventory_show`: Inventari della cattura
- `radio_recording_decode`: Decodifica una registrazione radio
- `radio_decoders_list`: Elenca i decoder radio

## App .NET (`managed`, 8)

- `managed_assembly_show`: Panoramica di un assembly .NET
- `managed_members_list`: Tipi e metodi .NET
- `managed_native_calls_list`: Chiamate native .NET
- `managed_assemblies_compare`: Confronta due build .NET
- `managed_native_calls_verify`: Controlla le chiamate native .NET
- `managed_reconstruction_check`: Controlla il C# decompilato
- `managed_app_graph_build`: Grafo di un'applicazione .NET
- `managed_ilspy_decompile`: Decompilazione ILSpy

## App Android (`android`, 14)

- `android_package_show`: Pacchetto di un'app Android
- `android_classes_find`: Trova classi Android
- `android_class_show`: Classe Android
- `android_method_show`: Bytecode di un metodo Android
- `android_class_users_find`: Chi usa questa classe Android?
- `android_resources_read`: Risorse Android
- `android_components_list`: Componenti di un'app Android
- `engines_apktool_check`: Apktool è disponibile?
- `android_flutter_identify`: Riconosci una build Flutter
- `android_dart_snapshot_show`: Ispeziona uno snapshot Dart AOT
- `engines_jeb_check`: Controlla la connessione a JEB
- `android_jeb_open`: Apri un file in JEB
- `android_jeb_units_browse`: Elenca le unità JEB
- `android_jeb_decompile`: Decompila con JEB

## Programmi Java (`java`, 6)

- `java_archive_show`: Panoramica di un archivio Java
- `java_classes_find`: Trova classi Java
- `java_class_show`: Classe Java
- `java_method_show`: Bytecode di un metodo Java e pseudo-Java
- `java_class_users_find`: Chi usa questa classe Java?
- `java_vineflower_decompile`: Decompila Java con Vineflower

## Telefono collegato (`adb`, 24)

- `engines_adb_check`: adb è disponibile?
- `adb_devices_find`: Dispositivi connessi
- `adb_device_show`: Dettagli del dispositivo
- `adb_apps_list`: App installate
- `adb_log_read`: Log del dispositivo
- `adb_app_show`: Dettagli dell'app sul dispositivo
- `adb_running_processes_list`: Processi in esecuzione
- `adb_folder_list`: Cartella del dispositivo
- `adb_device_features_list`: Funzioni del dispositivo
- `adb_system_services_list`: Servizi di sistema
- `adb_display_show`: Informazioni sullo schermo
- `adb_window_show`: Informazioni su finestra e focus
- `adb_setting_get`: Leggi un'impostazione
- `adb_apps_find`: Trova un'app
- `adb_app_download`: Copia un'app dal telefono
- `adb_file_download`: Copia un file dal telefono
- `adb_screenshot_take`: Schermata
- `adb_bugreport_save`: Segnalazione di un bug
- `adb_file_upload`: Copia un file sul telefono
- `adb_app_install`: Installa un'app
- `adb_app_remove`: Rimuovi un'app
- `adb_app_launch`: Avvia un'app
- `adb_activity_open`: Avvia un'activity
- `adb_app_force_stop`: Chiudi forzatamente un'app

## Siti web (`browser`, 24)

- `web_browser_connect`: Connettiti a un browser
- `web_pages_list`: Elenca le pagine del browser
- `web_page_show`: Ispeziona una pagina web
- `web_page_js_analyze`: Analizza il JavaScript di una pagina
- `web_page_watch`: Osserva una pagina nel tempo
- `web_mcp_tools_list`: Trova tool MCP nella pagina
- `web_page_screenshot_take`: Schermata di una pagina
- `web_snapshots_compare`: Confronta due catture di pagina
- `web_pixels_compare`: Confronta due schermate
- `web_walkthrough_record`: Esegui una sessione web con script
- `web_walkthrough_check`: Controlla una sessione web con script
- `web_site_open`: Apri un sito
- `web_site_capture`: Cattura un sito da ricostruire
- `web_page_states_capture`: Cattura menu, finestre di dialogo e schede
- `web_site_close`: Chiudi il sito
- `web_site_sign_in`: Accedi a un sito web
- `web_site_sign_out`: Dimentica l'accesso a un sito web
- `web_standin_build`: Costruisci un backend sostitutivo
- `web_standin_start`: Avvia un backend sostitutivo
- `web_standin_stop`: Ferma un backend sostitutivo
- `web_standin_show`: Guarda cosa è stato chiesto a un sostituto
- `web_coverage_measure`: Misura quale codice è stato eseguito
- `web_listeners_list`: Elenca i listener di eventi di un nodo
- `web_modules_trace`: Mappa il grafo dei moduli di una pagina

## Electron e JavaScript (`javascript`, 11)

- `js_app_map`: Analizza un'app JavaScript
- `js_runtime_code_match`: Abbina il codice statico a ciò che è stato eseguito
- `web_scripts_save`: Esporta gli script catturati
- `js_source_locate`: Trova la riga di sorgente originale
- `js_sources_restore`: Recupera sorgenti leggibili
- `js_electron_pages_list`: Elenca le pagine Electron
- `js_electron_page_show`: Ispeziona una pagina Electron
- `js_electron_walkthrough_record`: Esegui una sessione Electron con script
- `js_runtimes_list`: Elenca i target del runtime JS
- `js_runtime_watch`: Osserva un runtime JS
- `js_electron_fuses_show`: Fuse di Electron

## Programmi in esecuzione (`runtime`, 14)

- `native_window_capture`: Fotografa la finestra di un programma
- `runtime_walkthrough_record`: Esegui e osserva un programma
- `runtime_captures_compare`: Confronta due esecuzioni
- `runtime_ui_read`: Leggi lo schermo di un'app
- `runtime_ui_walkthrough_record`: Guida lo schermo di un'app
- `apple_calls_observe`: Osserva le chiamate di un'app Mac
- `native_gdb_session_begin`: Avvia una sessione GDB
- `native_gdb_command_run`: Comando GDB
- `native_gdb_session_show`: Stato della sessione GDB
- `native_gdb_session_end`: Chiudi una sessione GDB
- `native_rizin_session_begin`: Avvia una sessione di debug Rizin
- `native_rizin_session_command_run`: Comando di debug Rizin
- `native_rizin_session_show`: Stato della sessione di debug Rizin
- `native_rizin_session_end`: Chiudi una sessione di debug Rizin

## Instrumentation Frida (`frida`, 9)

- `frida_devices_find`: Dispositivi Frida
- `frida_targets_list`: Processi Frida
- `frida_session_begin`: Avvia una sessione Frida
- `frida_script_run`: Esegui uno script Frida
- `frida_session_continue`: Riprendi una sessione Frida
- `frida_script_forget`: Rimuovi uno script Frida dalla sessione
- `frida_session_show`: Stato della sessione Frida
- `frida_session_end`: Chiudi una sessione Frida
- `frida_instrument_run`: Strumentazione una tantum

## Confronto e rebuild (`application`, 17)

- `app_feature_follow`: Traccia una funzione
- `js_function_explain`: Spiega una funzione
- `app_graphs_compare`: Confronta due versioni di un'app
- `js_exports_compare`: Confronta le esportazioni di un modulo
- `app_source_import`: Importa una cartella di sorgenti
- `js_source_bundle_compare`: Allinea il sorgente al bundle
- `app_ledger_build`: Crea un registro della ricostruzione
- `app_coverage_evaluate`: Quanto è completa la ricostruzione
- `android_app_graph_build`: Mappa un'app Android
- `apple_app_graph_build`: Mappa un'app Apple
- `harmony_app_graph_build`: Mappa un'app HarmonyOS
- `app_function_versions_compare`: Confronta due funzioni
- `core_evidence_exports_compare`: Confronta due pacchetti di prove
- `app_changes_summarize`: Riassumi cosa è cambiato
- `app_call_path_find`: Trova un percorso di chiamata
- `app_runtime_correlate`: Allinea codice e comportamento
- `app_rebuild_claim_check`: Controlla un'affermazione sulla ricostruzione

## Database (`database`, 1)

- `db_sqlite_show`: Contenuto di un database SQLite

## Progetti (`projects`, 22)

- `project_list`: Elenca i progetti
- `project_show`: Mostra un progetto
- `project_inbox_answer`: Rispondi a una domanda del progetto
- `project_play`: Gioca il risultato di un progetto
- `project_preview`: Anteprima del sito di un progetto
- `project_open_folder`: Apri la cartella di un progetto
- `project_rename`: Rinomina un progetto
- `project_plan_fold`: Ripiega il piano di un progetto
- `project_duplicate`: Duplica un progetto
- `project_delete`: Elimina un progetto
- `project_questions_set`: Scegli come gestire le domande del builder
- `project_approvals_set`: Scegli come gestire le richieste di approvazione del builder
- `project_build_finish`: Dichiara finita la build
- `project_assets_budget`: Imposta il budget degli asset di un progetto
- `project_assets_allow`: Lascia che un progetto generi asset
- `project_usage_reset`: Riprendi il conteggio dell’utilizzo di un progetto
- `project_pin_create`: Fissa la build di un progetto
- `project_pins_list`: Elenca le build fissate
- `project_pin_open`: Apri una build fissata
- `project_pin_stop`: Ferma una build fissata
- `project_pin_rename`: Rinomina una build fissata
- `project_pin_delete`: Rimuovi una build fissata

## Engine e impostazioni (`setup`, 11)

- `engines_list`: Elenca gli engine
- `engines_install`: Installa un engine
- `settings_show`: Mostra le impostazioni
- `settings_set`: Cambia un'impostazione
- `plugins_list`: Elenca i plugin
- `plugins_refresh`: Ricarica i plugin
- `plugins_add`: Aggiungi un plugin
- `plugins_test`: Prova un plugin
- `plugins_remove`: Rimuovi un plugin
- `engines_app_open`: Apri l'app di un engine
- `engines_analysis_stop`: Ferma l'analisi di Ghidra

## Build (`build`, 7)

- `build_files_list`: Elenca i file del progetto
- `build_file_read`: Leggi un file del progetto
- `build_files_search`: Cerca nei file del progetto
- `build_file_write`: Scrivi un file del progetto
- `build_file_edit`: Modifica un file del progetto
- `build_checklist`: Aggiorna la lista di controllo
- `build_command_run`: Esegui un comando di build
