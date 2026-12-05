# Sicurezza

[Indice italiano](README.md) · [Originale inglese](../../SECURITY.md)

Traduzione assistita da AI della fonte alla revisione `eef22259`; revisione madrelingua pendente.
Le verifiche e le regole descritte sono quelle della fonte, non nuove prove eseguite per questa traduzione.
La nota sul consenso dei plugin MCP è corretta insieme alla fonte inglese in seguito alla review di questa PR.

Craft Anything legge file ostili ed esegue altri programmi: le segnalazioni vengono prese sul serio.

## Segnalare una vulnerabilità

Segnalala in privato: su GitHub apri la scheda **Security** del repository e scegli
**Report a vulnerability**. Non aprire un'issue pubblica. Indica le parti coinvolte,
come riprodurre il problema e cosa ottiene un attaccante. La policy originale prevede
una risposta entro una settimana con il piano d'intervento.

## Casi inclusi

- Crash, blocco o consumo di memoria incontrollato con qualsiasi file o sito:
  l'assenza di crash è un requisito vincolante in [AGENTS.md](../../AGENTS.md).
- Codice del target eseguito senza consenso, o tool che supera gli effetti dichiarati.
- Un percorso che consente a un coding agent di agire fuori dal progetto senza approvazione.
- Chiavi, token o altri segreti che finiscono in log, output dei tool, prove o repository.
- Un plugin che esce dalla sandbox: i plugin WASM non importano nulla; quelli MCP
  chiedono prima di ogni chiamata per impostazione predefinita. `consent = false` disattiva
  questa richiesta sistematica; restano applicabili gli altri effetti dichiarati.

## Versioni supportate

I fix vengono applicati alla release più recente.
