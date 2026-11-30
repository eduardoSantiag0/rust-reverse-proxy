# Avaliação experimental — Passo 9

Preencha após implementar o proxy. Não há resultados simulados.

## Ambiente

Hardware, SO/kernel, versão do Rust, versões das ferramentas, configuração do proxy, número/tamanho dos arquivos, recursos compartilhados, localização dos processos, duração/aquecimento e nível de concorrência:

## Procedimento

1. Inicie os três servidores com `docker compose up -d`. Prepare um arquivo de tamanho fixo no diretório `storage/` (ou via PUT). Use o mesmo arquivo para todas as medições comparáveis.
2. Execute `cargo build --release`. Use `target/release/redes-proxy` para medir, não a compilação de debug.
3. Execute `scripts/benchmark.sh direto http://127.0.0.1:9001/files/bench.bin`, e repita para as configurações com um, dois e três upstreams, ambos algoritmos, usando `scripts/benchmark.sh ROTULO http://127.0.0.1:8080/files/bench.bin PID`.
4. Para latências diferentes, recrie o Compose com `DELAY_B_MS=50 DELAY_C_MS=150 docker compose up -d --force-recreate`. Para falha, inicie uma medição suficientemente longa (`DURATION=60s`) e pare um servidor durante a execução com `docker compose stop upstream-b`; registre instante da falha e reinício. Repita o cenário três vezes nas mesmas condições, recuperando o upstream entre execuções.
5. O script guarda saídas de `hey` (sem keep-alive) e amostras opcionais de RSS (KiB) e %CPU de `ps`. %CPU de `ps` é média desde o início do processo; para CPU por intervalo utilize `pidstat` ou outra ferramenta e documente. Colete distribuição por logs do proxy/upstreams, com contagem por experimento; exclua health checks. Para comparação direta, colete também recursos do upstream.
6. Use `SIZE_MB=128 scripts/check-files.sh` e depois arquivos maiores, inclusive 2 GiB se houver espaço suficiente. Para clientes lentos use `curl --limit-rate 1m -o /dev/null URL`; use `curl -w '%{time_starttransfer}\n'` como aproximação de tempo ao primeiro byte da resposta (inclui cabeçalhos; meça primeiro byte do corpo separadamente se necessário). Observe RSS, integridade e latência concorrente.

## Resultados

| Cenário | Algoritmo | Concorrência | Repetição | req/s | bytes/s | média ms | p95 ms | p99 ms | CPU % | RSS MiB | erros % | A/B/C |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| A preencher | | | | | | | | | | | | |

Inclua os dados brutos relevantes no repositório ou indique como reproduzi-los. `results/raw` é ignorado por padrão para evitar arquivos enormes; adicione amostras selecionadas com `git add -f` se desejar.

## Discussão

Responda às oito perguntas do Passo 9 com base nos resultados efetivamente observados. Explique variações entre repetições, gargalos e limitações.
