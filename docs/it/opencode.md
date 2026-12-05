# OpenCode come backend AI

[English](../opencode.md) · [Indice italiano](README.md)

Traduzione della guida alla revisione `eef22259`. Le indicazioni su versioni e prove live sono
quelle della fonte e non nuove verifiche eseguite durante questa traduzione.

Craft Anything può eseguire OpenCode V2 in locale o su un host SSH. Collegamenti ai provider e
accesso sono gestiti da OpenCode: configurali sul computer sul quale verrà eseguito.

Le scelte di modello e ragionamento possono essere rilevate, validate e salvate. Con una scelta
esplicita viene usato l'adapter nativo, `opencode run --standalone`, che passa il server MCP di
Craft Anything mediante un file indicato da `OPENCODE_CONFIG`. Le impostazioni personali restano
invariate. Su SSH un'esecuzione di `ssh` verifica che `craft-anything-cli` sia nel `PATH` remoto e
scrive il file direttamente sull'host, in `~/.cache/craft-anything/`, con nome derivato dal
contenuto e accesso privato. Il run remoto riceve così gli stessi tool. L'host deve avere
`craft-anything-cli` nel `PATH`: installa Craft Anything anche lì; l'app conserva l'helper accanto
a sé. Se il controllo fallisce, il turno si ferma prima di lavorare e spiega come correggerlo.

**Quale OpenCode.** Serve OpenCode 2.x, il cui comando `run` supporta `--standalone`.
Lo script di installazione e il pacchetto npm `opencode-ai` forniscono ancora la serie 1.x nella
situazione descritta dalla fonte, 1.19.5 l'8 novembre 2026, che non ha questa opzione.
La serie 2.x viene fornita dal pacchetto npm `@opencode/cli`, installabile con
`npm install -g @opencode/cli`, dall'app desktop OpenCode e dalle release GitHub di OpenCode.
La CLI dell'app desktop si chiama `opencode-cli` ed è nella directory resources:
nel pacchetto Linux, `/opt/OpenCode/resources/opencode-cli`.
Se `opencode` nel `PATH` è 1.x, installa `@opencode/cli` oppure scegli una CLI 2.x al passo 2 sotto,
o con `craft-anything-cli ai program OpenCode <path>`.
Se avevi installato 1.x con `opencode-ai`, rimuovilo prima con `npm uninstall -g opencode-ai`:
i due pacchetti installano entrambi `opencode`, e affiancarli produce `EEXIST`.

**Non avviare OpenCode durante una build.** Il servizio condiviso di OpenCode riprende ogni
sessione che trova attiva, inclusa quella guidata dal server privato di una build.
Avviandolo a metà build, anche aprendo l'app desktop, sono stati eseguiti i comandi del builder
in parallelo e il turno è terminato con un errore senza dettagli. Apri l'app desktop prima o
dopo una build, non durante.

## Desktop

1. Apri **Settings → AI → Detect** e aggiungi **OpenCode** o **OpenCode on `<host>`**.
   I suggerimenti remoti derivano dagli alias SSH: non confermano un'installazione di OpenCode.
2. Se necessario, scegli il programma locale o scrivi il percorso completo in **Remote program**.
3. Sotto il backend premi **Change…** per caricare i modelli di quell'installazione OpenCode.
4. Scegli modello e, quando disponibile, **Thinking depth**, poi premi **Apply**.

Il selettore elenca soltanto i modelli di chat abilitati restituiti da OpenCode.
Gli id provider/modello distinguono nomi simili e conservano gli alias personalizzati.
I cinque livelli di ragionamento sono **Low**, **Medium**, **High**, **Xhigh** e **Max**:
sono offerti soltanto quelli dichiarati come varianti del modello selezionato. Un modello può
avere meno livelli o nessuno.

**OpenCode default** delega la scelta del modello a OpenCode. **Model default** lascia il
ragionamento al modello scelto. Cambiare il modello nella selezione in bozza azzera la profondità
in bozza. **Reload models** aggiorna entrambe le liste dopo cambi di provider o configurazione.
Un modello o una variante salvati ma non più disponibili vengono indicati come tali:
non ci sono cataloghi di fallback o riduzioni silenziose del livello.

Il rilevamento gira in background, con scadenze e limiti di output. Elencare i modelli avvia il
processo OpenCode selezionato, può avviarne il servizio in background e aggiornare la cache:
**il rilevamento non è di sola lettura**. Le query locali usano esplicitamente la directory del
progetto; quelle SSH usano la directory di lavoro della shell remota, come il runner esistente.
Non viene mai sostituita una lista remota con una lista locale.

Cambiare programma, impostazioni del backend o progetto invalida un selettore aperto.
Salvare una scelta esplicita la verifica sul catalogo live dell'installazione selezionata.
Se un altro task mantiene la sessione occupata, apertura e ricaricamento chiedono di riprovare
invece di interrogare senza la directory del progetto. Un selettore già aperto conserva bozza
e risultati background compatibili finché è possibile ricontrollare la sessione.
In caso di validazione fallita o cancellata, la conversazione emette errore o stato fermato e poi
l'evento terminale del turno: la chat headless termina senza aspettare un agent mai avviato.

## CLI

```sh
craft-anything-cli ai add OpenCode --kind agent_cli --model opencode
craft-anything-cli ai model OpenCode
craft-anything-cli ai model OpenCode my-provider/my-model --thinking high
craft-anything-cli ai model OpenCode --thinking max
craft-anything-cli ai model OpenCode --default

craft-anything-cli ai add "OpenCode on studio" --kind agent_cli --model opencode --ssh-host studio
craft-anything-cli ai program "OpenCode on studio" /opt/opencode/bin/opencode
craft-anything-cli ai model "OpenCode on studio"
```

Sostituisci `my-provider/my-model` con un id dell'elenco. Elencare un backend OpenCode restituisce
anche i valori `thinking` supportati da ogni modello. Un nuovo modello senza `--thinking` usa
il suo default; `--thinking` da solo si applica al modello esplicito configurato.

I tool `ai_models_list` e `ai_model_set` espongono lo stesso rilevamento e la stessa validazione
ai client MCP e headless. Per esempio, `ai_model_set` accetta
`{"name":"OpenCode","model":"my-provider/my-model","thinking":"high"}`.
Ometti sia `model` sia `thinking` per ripristinare il default OpenCode.
`ai_models_list` restituisce un totale e una pagina controllata da `offset` e `limit`:
200 elementi per default, al massimo 1000. Selettore desktop e comando `ai model` caricano
l'intero catalogo entro quei limiti.

## Configurazione ed esecuzione

L'identità dell'agent resta `model = "opencode"`. Le scelte facoltative sono salvate separatamente:

```toml
[[ai.backends]]
name = "OpenCode"
kind = "agent_cli"
model = "opencode"
cli_model = "my-provider/my-model"
cli_thinking = "high"
```

I campi estendono il file di impostazioni versionato esistente. Le configurazioni vecchie senza
questi campi conservano i default OpenCode. Una variante nota già inclusa in un riferimento
`cli_model` viene letta in `cli_thinking`. Un comando con solo modello usa
`opencode run --model provider/model`; con profondità usa
`opencode run --model provider/model#variant`.
Il tipo condiviso `Effort` rappresenta tutti e cinque i livelli. `cli_thinking` di OpenCode resta
separato da `effort` API/Claude: una variante non disponibile viene rifiutata, mai ridotta.

Le selezioni da hub e tool seguono lo stesso salvataggio: rilettura rigorosa delle impostazioni,
conservazione delle modifiche non correlate sul disco e rifiuto se backend o progetto sono cambiati.
File malformati restano intatti; la sessione viene aggiornata soltanto dopo un salvataggio riuscito.
Anche chiudendo l'app viene conservata l'ultima selezione AI. Se un tool mantiene occupata la
sessione, le impostazioni non AI pendenti vengono conservate in `config.pending.toml`, senza
aspettare il tool o sovrascriverne i valori. All'avvio successivo sono unite all'ultima tabella
AI salvata. Il sidecar viene rimosso dopo il recupero o dopo un salvataggio completo all'uscita
che lo sostituisce. Usa schema e migrazioni esistenti: il recupero non sovrascrive file illeggibili
o di versioni più recenti.

Il trasporto ACP attuale non seleziona modelli o varianti. Una scelta esplicita usa quindi
l'adapter nativo anche se in precedenza era stato salvato `acp = true`. OpenCode V2 ignora
`OPENCODE_CONFIG_CONTENT`; un normale `opencode run` delega al servizio in background, che non
vede l'ambiente della singola esecuzione. Perciò l'adapter scrive un file di configurazione del
server e avvia un server privato con `--standalone`: in una directory temporanea locale, oppure
sull'host stesso via SSH. V2 chiama `id` l'identificatore di una chiamata di tool, V1 `callID`:
l'adapter legge entrambi, così le chiamate arrivano nel feed durante il turno.

Un builder usa `--auto`, quindi non chiede prima di modificare. Per una build, lo stesso file
contiene regole OpenCode `permissions` che negano al suo tool di modifica l'accesso ai record
di Craft Anything: ogni nome che il progetto riserva, da `workspace::OWN_NAMES`, come
`craft.json`, `feed.json`, `inbox/`, `investigation.cany/`, `reference/`…, e tutto il contenuto
sottostante. `checks/` è esclusa, perché il builder vi conserva le note. OpenCode applica il
rifiuto configurato anche con `--auto`; le regole valgono sia quando l'app è in `app/` sia quando
è direttamente nella directory del progetto. Le altre modifiche proseguono come prima.
La shell non è coperta: un comando può scrivere ovunque e il builder non è escluso dalle cartelle
esterne al progetto. Entrambi i limiti attendono la decisione sulle approvazioni di R2.2.
Chat e domande ricevono soltanto il server.

Anche un turno `--standalone` conserva la sessione nello storage condiviso OpenCode.
Se viene fermato a metà, la sessione resta `running`; il servizio in background la riprende
all'avvio successivo e continua i comandi del builder (#1115, osservato con 2.2.5 su Windows).
Un turno locale incompleto, fermato, fallito o scaduto, elimina quindi la propria sessione con
`opencode session delete --standalone <id>`, che la rimuove senza riprenderla; via SSH lo fa
sull'host. Un turno completo conserva la sessione.
Durante l'esecuzione, la sessione è registrata in `logs/unfinished-sessions/` nella directory di
configurazione, sotto un lock rilasciato dal sistema alla chiusura di Craft Anything.
Se l'app viene terminata a metà turno, il desktop controlla quei record all'avvio; lo fanno anche
il turno agent successivo e `craft-anything-cli uninstall`. Dopo tre tentativi non riusciti,
l'eliminazione viene abbandonata e viene mostrato il comando da eseguire manualmente.

Il rilevamento dei modelli usa `opencode api model.list --param location[directory]=...`,
operazione V2 `GET /api/model`. Credenziali e risoluzione della configurazione restano così
all'interno di OpenCode. Gli argomenti globali `--server` e `--standalone` sono condivisi con il
rilevamento. Senza `--server`, anche il rilevamento aggiunge `--standalone`: il normale comando
`api` avvia il servizio condiviso, che riprende ogni sessione incompleta del computer, in qualsiasi
progetto, e ne continua i comandi (#1115). Il controllo del modello prima di ciascun turno è un
rilevamento: senza questa scelta ogni build potrebbe risvegliare una vecchia sessione altrove.
Gli argomenti aggiuntivi del modello restano disponibili se non sono salvate scelte di modello
o ragionamento. Con una scelta esplicita, gli argomenti extra in conflitto sono rifiutati:
seleziona il modello tramite le impostazioni.
