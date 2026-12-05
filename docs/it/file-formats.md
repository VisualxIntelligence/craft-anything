# Formati dei file

[Indice italiano](README.md) · [Originale inglese](../file-formats.md)

Traduzione assistita da AI della fonte alla revisione `eef22259`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.

La tabella elenca i file con una versione di formato Craft Anything e il trattamento delle
versioni precedenti e successive. Quando esistono migrazioni, il file viene letto come JSON o
TOML grezzo, aggiornato fino alla versione corrente e infine decodificato nei tipi Rust.
Il runner delle migrazioni è `crates/engine/src/versioned.rs`.

| File | Modulo proprietario | Versione corrente | File precedenti | File successivi |
|---|---|---|---|---|
| `<project>/craft.json` | `engine::workspace` (`Manifest`) | `MANIFEST_VERSION` = 7 (`version`; assente = 0; 3 aggiunge `approvals`, 4 la modalità della sessione salvata `agent_session_deep`, 5 quella della cattura corrente `capture_deep`, 6 la toolchain confermata per cambiare linguaggio, `toolchain`, 7 la scelta opzionale della lingua del sito `website_language`; sessione v3 e cattura v4 migrano come Deep) | aggiornati e salvati alla versione corrente | apertura in sola lettura; salvataggio rifiutato anche se una build aveva letto il file prima dell'aggiornamento. Le build anteriori a v6 non lo controllano: chiudile prima di usare una versione più recente sullo stesso progetto |
| `<project>/inbox/build-progress.json` | `engine::workspace::progress` (`BuildProgress`; scritto solo dal rebuild) | `BUILD_PROGRESS_VERSION` = 2 (`version`; assente = 0; 2 aggiunge `checked`, il ciclo conservato finché nulla di ciò che osservava cambia) | aggiornati; se assente, nessun turno conteggiato | build interrotta, record invariato |
| `<project>/inbox/queued-request.json` | `ai::rebuild::queued_request` (`QueuedRequest`; scritto prima di entrare in coda) | 3 (`version` obbligatorio; `message` e data originale `asked`; `shown`, `shown_pictures`, `carried_notes` opzionali e predefiniti a liste vuote. Le note portate registrano id e testo originali, testo mostrato, immagini e orario noto; schema derivato dal tipo) | v1 non identifica le note portate: quelle in attesa separata sono conservate. V1 e v2 non hanno data della richiesta e usano l'epoca Unix; assenza = nessuna richiesta in coda | avvio interrotto, record invariato |
| `config.toml` (`settings::config_dir()`) | `engine::settings` (`Settings`) | `SETTINGS_VERSION` = 2 (`version`; assente = 0; 2 sposta `[engines.ghidra] enabled` in `deep_mode`) | aggiornati | caricati, mai sovrascritti |
| `<name>.cany/project.toml` | `engine::project` (`ProjectMeta`) | `FORMAT_VERSION` = 1 (`format_version` obbligatorio) | aggiornati | rifiutati con richiesta di aggiornare Craft Anything |
| `<project>/transcript.json` | `ai::context`, conversazione del builder API | `TRANSCRIPT_VERSION` = 2 (`{version, deep, history}`; v1 è considerata Deep) | letti come prima; senza `deep`, ripresa solo in Deep | ignorati alla ripresa: vedi [file successivi](#file-successivi) |
| `<project>/app/mechanics.json` | `engine::mechanics`, scritto dal builder e letto da `MechanicsCheck` | `MECHANICS_VERSION` = 1 (`version`; assente = 1) | — | check fallito con spiegazione |
| `<project>/checks/round-N/self-test.json` | `engine::self_test`, scritto da `--self-test` del gioco e letto da `SelfTestCheck` | 1 (`version`; assente = 1) | — | check fallito con spiegazione |
| `<project>/usage.json` | `engine::workspace` (`ProjectUsage`; scritto da build e domande) | `USAGE_VERSION` = 2 (`version`; assente = 0; 2 aggiunge `restarted`, così una build che legge fino a v1 rifiuta il record riavviato anziché salvarlo senza indicatore) | aggiornati e salvati; v1 senza `restarted` migra a `false`, se presente lo conserva. Senza `tokens_incomplete` non risultano conteggi token mancanti | letti per i campi noti, mai sovrascritti |
| `<project>/questions.json` | `engine::questions` (`AskedQuestion`, scritto da `rebuild_question_ask`) | `QUESTIONS_VERSION` = 1 (`{version, items}`) | letti come prima | letti per i campi noti |
| `<project>/pinned/<n>/pin.json` | `engine::pins` (`Pin`) | `PIN_VERSION` = 3 (`version`; assente = 1, altri valori non interi rifiutati; 2 registra il programma scelto per avviare direttamente una copia; 3 identifica il pin di un sito, `site`) | aggiornati | letti per i campi noti, mai sovrascritti; rinomina rifiutata |
| `<folder>/standin.json` | `engine::tools::standin_tools` (`analysis::standin::StandIn`; scritto solo da `web_standin_build`) | `STANDIN_VERSION` = 2 (`version` obbligatorio; 2 aggiunge posizione del campione nella registrazione, `order`, e `write` per risposte a scritture. V1 non li ha: riproduce le risposte a turno e ogni scrittura le riceve una volta ciascuna) | aggiornati | rifiutati con richiesta di aggiornamento; mai sovrascritti |
| `<folder>/craft-pseudocode-export.json` | `engine::tools::program_facts_tools` (`ExportState`; scritto da `native_source_folder_write`) | `EXPORT_STATE_VERSION` = 2 (`version` obbligatorio; 2 registra la fonte di ogni funzione) | v1 migra come codice integrato, conservando i file completati | rifiutati e mai sovrascritti |
| `<project>/feed.json` | `engine::feed`, scritto dai client di esecuzione e risposta | `FEED_VERSION` = 6 (`{version, items}`; lista senza involucro = 0; 4 aggiunge `PlanDismissed`, 5 ferma i passi aperti a fine esecuzione, 6 aggiunge l'identità di consegna opzionale `Ask.submission`) | risposte precedenti mantengono il significato originale senza identità di invio; salvati alla versione corrente | mai sovrascritti; conversazione ricostruita dal progetto per mostrarla |
| `<project>/inbox/<id>.delivery.json` | `engine::inbox::delivery`, scritto mantenendo il lock OS sidecar della richiesta | `format = "craft-anything-inbox-delivery"`, `version = 1`; id richiesta, hash invio, hash risposta, stato `staged`/`delivered` | assente = nessuna ricevuta, non prova di consegna | record non supportati, malformati, collegati, non regolari o troppo grandi conservati; invio rifiutato |

Un messaggio `User` con immagini è `{text, pictures: [paths]}`; i percorsi sono copie in
`attachments/` del progetto. Senza immagini resta la semplice stringa usata dalle versioni precedenti.

Gli altri JSON del progetto (`assets.json`, `inbox/` tranne `build-progress.json`,
`queued-request.json` e `*.delivery.json`, `checks/`, record delle prove) non hanno ancora una
versione: aggiungila alla prima modifica della struttura.

La richiesta in coda conserva parole dell'utente, percorsi degli allegati e data originale,
non builder, modalità, budget o posizione in coda. L'avvio manuale successivo la ripristina
se non c'è un nuovo messaggio. V3 richiede `asked` originale con precisione inferiore al secondo.
V1 e v2 usano prudentemente l'epoca Unix, così un riavvio non consente a una vecchia richiesta
di annullare uno stop Ghidra successivo. Un nuovo messaggio esplicito mantiene la propria data.
Il limite è 16 MiB: record malformati, troppo grandi, illeggibili o successivi non sono mai
trattati come assenti o sovrascritti. Leggere non li consuma. Avviare il worker rimuove il
record corrispondente; avvio fallito o pausa lo conservano per riprovare. Questo backup non
garantisce consegna esattamente una volta in caso di crash dopo l'avvio del worker.

## Risposte in cache dei backend sostitutivi

I file stand-in v1 mantengono un 304 registrato quando non era disponibile un body di cache
utilizzabile. I campioni restano per diagnostica, ma il replay li salta nel gruppo con percorso,
query e operazione più pertinenti. Se il gruppo non ha risposte utilizzabili, restituisce
`cached_body_unavailable` anziché un 304 senza contenuto a un client nuovo. Un body utilizzabile
è conservato e riprodotto come 200 con `was_not_modified: true`. Vale anche per file v1
esistenti; struttura persistente e versione non cambiano.

## Esportazioni pseudo-C riprendibili

V2 registra `source` per ogni funzione: decompiler (`engine`), `entry` della funzione restituita
nello spazio di indirizzi integrato ed `engine_entry` se Ghidra ha caricato altrove il programma.
Versione dell'engine e linguaggio scelto sono conservati se noti. Chiave della mappa e nome file
usano l'entry richiesta: una funzione contenitrice restituita non cambia la chiave di ripresa.
`structured` è null quando il decompiler non fornisce tale proprietà.

V1 usava solo il lifter integrato. La migrazione registra quella fonte per ogni funzione e
conserva `structured`. I file di codice esistenti non vengono modificati; esecuzioni successive
possono completare la stessa cartella con Ghidra, attribuendo ciascun file vecchio o nuovo
all'engine che l'ha scritto. Lo stato descrive quanto scritto; completamento e conteggi delle
fonti verificano quali file esistono ancora. Un file assente è incompleto anche con budget di
scrittura pari a zero.

Lo stato deve essere un file regolare di massimo 256 MiB. Stati danneggiati, sconosciuti o
successivi vengono rifiutati prima delle scritture. Schema generato:
[`pseudocode-export.schema.json`](../schemas/pseudocode-export.schema.json).

## Conversazioni di progetto danneggiate

Le letture di `feed.json` accettano file regolari fino a 64 MiB. Se manca, si usa la cronologia
del manifest. Un file illeggibile, troppo grande o successivo resta intatto: il writer conserva
l'esito fallito e non può sovrascriverlo con la cronologia di fallback nemmeno se torna
leggibile durante l'esecuzione. Riaprire il progetto avvia una nuova lettura.

Byte leggibili ma non riconosciuti come feed supportato causano fallback al manifest con avviso.
Prima di sostituirli, il salvataggio crea un nuovo file in `feed-recovery/`, scrive esattamente
i byte originali e sincronizza la copia e, su Unix, le cartelle superiori. Non sostituisce né
elimina copie precedenti. L'avviso indica la copia completa; se copiarla fallisce, `feed.json`
resta intatto e viene riportato l'errore. Se i byte sono cambiati dopo la lettura, viene chiesto
di riaprire il progetto. I successivi salvataggi ordinari non creano altre copie.
Preservare i byte non cambia la struttura degli elementi; v6 aggiunge separatamente l'identità
di consegna delle risposte descritta sotto.

## Consegna delle risposte nell'inbox

La risposta apre `<id>.request.json`, riserva `<id>.request.lock` tramite lock OS, scrive una
ricevuta `staged`, salva parole mostrate e identità di invio in `feed.json`, poi pubblica
`<id>.answer.json`. Un salvataggio fallito ritorna prima della pubblicazione. Se non è stata
pubblicata una risposta, parole salvate e domanda pendente restano; una risposta modificata
successiva può sostituire quell'invio. Se la scrittura della risposta riesce ma la successiva
sincronizzazione inbox fallisce, la risposta è già visibile: un tentativo identico ripete la
sincronizzazione, uno diverso viene rifiutato.

L'identità è SHA-256 della tupla JSON `(request id, complete Answer, shown words)`;
un hash separato vincola `Answer` serializzata canonicamente. Stesso testo con diverse scelte
di approvazione produce quindi invii diversi. Letture ricevute: massimo 4 KiB; scritture e
letture limitate delle richieste: 1 MiB; lettura e serializzazione risposte: 64 MiB.
Le risposte eccessive falliscono prima di staging o persistenza. Gli hash scorrono sul JSON
canonico senza allocare un'altra copia della risposta. Chi osserva senza riserva associa una
risposta solo a un'identità della ricevuta invariata prima e dopo la lettura. Un'identità che
cambia viene ritentata un numero limitato di volte: un nuovo tentativo modificato non può
prendere l'identità di un vecchio invio staged.

Chi attende acquisisce lo stesso lock sidecar prima di consumare una risposta o ritirare la
domanda. Un salvataggio accettato termina prima dell'annullamento: una risposta pubblicata
prevale, mentre un salvataggio fallito consente il ritiro. Identità incompatibili, ricevute
invalide per contenuto o forma del file, versioni non supportate e limiti superati terminano
subito l'attesa. Errori di accesso potenzialmente transitori (`FileError` o `NoPermission`,
incluse violazioni di condivisione Windows) hanno un budget separato di due secondi consecutivi,
limitato anche da annullamento e scadenza della domanda. Una lettura pendente sana azzera quel
budget breve, non la scadenza. Se l'attesa illeggibile termina, la richiesta viene ritirata
prima dell'errore; byte di risposta e ricevuta restano per recupero. Un ritiro fallito è
segnalato senza dichiarare terminata la richiesta.

Lo stato `delivered` è prova conservata della pubblicazione, non conferma che l'agent abbia
ricevuto la risposta. Una risposta leggibile e coerente è già prova anche con ricevuta `staged`.
Prima di restituirla al chiamante, chi attende conferma e sincronizza la ricevuta, poi rimuove
o rende tombstone la richiesta. Errori di accesso transitori nella finalizzazione hanno un
budget distinto di due secondi nella stessa attesa, limitato da annullamento e scadenza.
Tra i tentativi la riserva viene rilasciata e risposta/ricevuta rilette; una lettura riuscita
non azzera questo budget. I tool domanda e approvazione non devono avviare una seconda attesa
per un errore transitorio.

Un errore permanente o budget esaurito ritorna senza consegnare la risposta. La prova di
pubblicazione resta e l'errore indica l'id inbox originale. Se la richiesta è ancora attiva,
il chiamante può ritentare lo stesso id quando l'accesso torna disponibile; richiamare il tool
di domanda o approvazione crea invece una nuova richiesta e non riprende la risposta salvata.
Risposte modificate restano rifiutate. La richiesta non viene ritirata prima della conferma:
se questa fallisse, servirebbe ancora per il recupero. Se il ritiro segnala errore dopo aver
reso la richiesta assente o vuota, per esempio per sync della tombstone fallita, chi attende
ricontrolla quello stato terminale mantenendo la riserva, registra l'errore e restituisce la
risposta una volta. Un'attesa successiva non può recuperarla da una richiesta terminata.
È garantito il passaggio a runtime, non un acknowledgement atomico rispetto ai crash né la
durabilità di una sincronizzazione fallita.

Un'attesa riuscita rimuove o rende tombstone la richiesta prima di restituire la risposta;
attese successive non possono consegnarla di nuovo nemmeno se la pulizia della risposta fallisce.
Su Unix pubblicazione ricevuta e sostituzione feed sincronizzano le cartelle superiori.
Ripetere lo stesso invio pubblicato riesce senza ripetere la persistenza, anche dopo il consumo;
un payload diverso viene rifiutato.

I dati della richiesta restano leggibili mentre il file di coordinamento separato è bloccato,
anche su Windows. Elencare le richieste non acquisisce quel lock: la persistenza può richiamare
il caricamento feed senza aspettare la propria riserva. Richieste pendenti precedenti ricevono
un sidecar al primo uso. Ogni detentore ricontrolla la richiesta immutabile dopo il lock.
La pulizia terminale rimuove o rende tombstone la richiesta prima del sidecar. Gli id non sono
riutilizzati: né handle vecchi né sidecar ricreati riattivano una domanda terminata.
Una pulizia fallita può lasciare un sidecar inutilizzato, conservato dall'inbox proprietaria.

Le ricevute confermate restano intenzionalmente come tombstone di consegna dopo il consumo:
identità e hash distinguono ritentativi identici da risposte cambiate anche quando richiesta
e risposta non esistono più. Una scadenza temporale romperebbe questa garanzia. Ogni ricevuta
occupa al massimo 4 KiB e non contiene una copia del testo. Resta nella cronologia del progetto
e viene eliminata con l'inbox quando si elimina il progetto; nessuna pulizia automatica per età.
Ricevute sconosciute o malformate non vengono modificate. Restano anche le staged referenziate
dalle righe feed: la loro identità consente a writer obsoleti di distinguere la propria risposta
da una più recente salvata ma non pubblicata. Rimuoverle al ritiro romperebbe la decisione di
merge, lasciando le parole nuove senza protezione. Entrambi gli stati seguono la vita del progetto.

I lettori per la visualizzazione proiettano su worker una copia dei dati del writer, salvati o
attivi. Una riga vincolata alla ricevuta appare risposta solo se l'identità corrisponde a una
risposta leggibile o ricevuta confermata. Altrimenti il testo resta con indicazioni di consegna
pendente e la domanda ancora in attesa può ricevere risposta. Le righe v5 o precedenti non
hanno identità e conservano il significato originale. Solo una richiesta assente o una
tombstone di ritiro vuota prova la fine della domanda; l'illeggibilità non equivale a ritiro.
Prima di proiettare una richiesta terminale come ritirata, il lettore ricontrolla la ricevuta
per preservare conferme concorrenti. La UI traduce gli avvisi di proiezione prima di inserire
letteralmente domanda e risposta; CLI e MCP li mantengono in inglese. Gli avvisi non sono
riscritti nella conversazione. Anche gli invii UI usano un worker; se falliscono, la bozza
scritta rimane.

Ogni salvataggio feed mantiene il file regolare permanente accessibile solo al proprietario
`<project>/inbox/feed.lock`, rilegge il feed più recente e conserva risposte vincolate a ricevute
salvate da altri writer. Ordine dei lock: prima richiesta, poi feed; salvare non acquisisce
lock di richiesta. Writer o mittenti concorrenti segnalano occupato dopo due secondi.
Un'inbox assente è creata solo sotto una radice di progetto esistente, senza creare antenati;
inbox collegate o non directory vengono rifiutate. Salvare non rimuove il lock. Le vecchie
versioni riservavano già l'inbox: copie la escludono, eliminazioni ordinarie la rimuovono con
gli altri record. Un `feed.lock` alla radice resta contenuto dell'app dell'utente, anche durante
copia o eliminazione. L'identità stabile dei lock è garantita solo nelle normali operazioni feed;
il coordinamento con eliminazione, ricreazione e copia concorrenti del progetto appartiene
alla modifica separata del ciclo di vita dei progetti.

## File successivi

Craft Anything non migra all'indietro i file di versioni successive. Il salvataggio dipende dal
formato. `craft.json` e `config.toml` sono letti per i campi noti per mostrare progetto o
impostazioni; ogni salvataggio restituisce `ToolError` con richiesta di aggiornamento.
Un `craft.json` successivo completamente illeggibile viene rifiutato allo stesso modo;
un `config.toml` successivo illeggibile usa i default senza toccare il file. Un `.cany` successivo
è rifiutato subito perché la struttura delle prove potrebbe essere cambiata.

Il builder API ignora transcript successivi alla ripresa e conserva il file. Se una nuova build
salva poi un transcript nello stesso percorso, sostituisce il file esistente.

Un file non parsabile non è «successivo»: `config.toml` viene spostato in `config.toml.broken`
e si usano i default; un `craft.json` illeggibile mostra un errore in inglese semplice
all'apertura ed è escluso dall'elenco progetti.

## Aggiungere una migrazione

1. Incrementa la costante (`MANIFEST_VERSION`, `SETTINGS_VERSION` o `FORMAT_VERSION`).
2. Aggiungi una funzione in coda alla lista corretta (`MANIFEST_STEPS`, `SETTINGS_STEPS`,
   `FORMAT_STEPS`): porta il documento grezzo da n a n + 1, rinominando, spostando o riempiendo
   chiavi. Restituisci `Err` con spiegazione in inglese semplice quando non riesce.
   Un'asserzione a compile time fallisce se lista e costante non coincidono.
3. Aggiungi un test che legge un esempio letterale del vecchio file. Conserva gli esempi
   esistenti: i file precedenti devono continuare a essere caricabili per sempre.
4. Per `craft.json`, `inbox/build-progress.json`, `mechanics.json`, `self-test.json` e
   `craft-pseudocode-export.json`, esegui `cargo xtask schemas` e includi `docs/schemas/` nel commit.
   `cargo xtask schemas --check` e un test dell'engine falliscono se lo schema pubblicato è obsoleto.
