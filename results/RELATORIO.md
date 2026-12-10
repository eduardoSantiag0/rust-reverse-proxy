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

## Diferencial A — Pool de conexões HTTP/1.1

### Objetivo e ambiente

Medir o efeito de reutilizar conexões TCP entre o proxy e o upstream sobre a quantidade de conexões, a vazão e a latência das requisições.

O cliente, o proxy e o upstream compartilharam a mesma máquina e se comunicaram pelo endereço de loopback. O ambiente tinha um Intel Core i3-1115G4 com quatro CPUs lógicas, Linux 7.0.0-44-generic x86_64, Rust 1.99.1 e Python 3.12.3. O proxy foi compilado em modo release e executado com oito workers, fila de 32 posições, Round Robin e um único servidor de laboratório (`upstream/server.py`), sem atraso artificial.

### Metodologia

Para cada nível de concorrência (1 e 8 clientes), foram executados três pares de rodadas, alternando o pool desativado (`max_idle_per_upstream=0`) e o pool ativado (`max_idle_per_upstream=8`, `upstream_idle_timeout_ms=30000`). O upstream permaneceu ativo e o processo do proxy foi reiniciado entre rodadas, começando com o pool vazio. A carga começou assim que a porta do proxy aceitou conexões, sem aquecimento dedicado.

Cada rodada fez 1.000 requisições GET a um arquivo de 1.152 bytes. Cada cliente usou `http.client` e abriu uma nova conexão TCP com o proxy a cada requisição. O teste conferiu o status HTTP 200 e a igualdade dos bytes recebidos com o conteúdo do arquivo em todas as respostas.

A vazão é a quantidade de respostas completas dividida pela duração da rodada. A latência por requisição inclui a abertura da conexão do cliente, o envio e a leitura integral da resposta. O p95 é a 950ª observação após ordenar as 1.000 latências. A quantidade de conexões upstream é a contagem de pares únicos de IP e porta de origem nas requisições ao arquivo, excluídos os health checks.

### Resultados

Cada linha apresenta a mediana de três rodadas para cada métrica.

| Clientes concorrentes | Pool | Conexões upstream | Requisições/s | p95 (ms) |
|---:|---|---:|---:|---:|
| 1 | Desativado | 1.000 | 1.445,99 | 1,03 |
| 1 | Ativado | 2 | 1.727,62 | 0,83 |
| 8 | Desativado | 1.000 | 735,37 | 9,27 |
| 8 | Ativado | 8 | 1.840,82 | 7,01 |

Os dados por rodada foram os seguintes.

| Clientes concorrentes | Pool | Rodada | Conexões upstream | Requisições/s | p95 (ms) |
|---:|---|---:|---:|---:|---:|
| 1 | Desativado | 1 | 1.000 | 1.445,99 | 1,03 |
| 1 | Ativado | 1 | 2 | 1.475,90 | 1,39 |
| 1 | Desativado | 2 | 1.000 | 1.459,30 | 0,99 |
| 1 | Ativado | 2 | 1 | 1.727,62 | 0,83 |
| 1 | Desativado | 3 | 1.000 | 1.445,55 | 1,09 |
| 1 | Ativado | 3 | 2 | 1.796,81 | 0,72 |
| 8 | Desativado | 1 | 1.000 | 773,59 | 9,27 |
| 8 | Ativado | 1 | 8 | 1.800,85 | 7,24 |
| 8 | Desativado | 2 | 1.000 | 686,52 | 9,97 |
| 8 | Ativado | 2 | 8 | 1.915,20 | 6,75 |
| 8 | Desativado | 3 | 1.000 | 735,37 | 8,69 |
| 8 | Ativado | 3 | 8 | 1.840,82 | 7,01 |

### Discussão

Com um cliente, o upstream atendeu 1.000 requisições em uma ou duas conexões por rodada com o pool ativado. A mediana de vazão aumentou 19,5%. O p95 mediano caiu de 1,03 ms para 0,83 ms, embora tenha subido de 1,03 ms para 1,39 ms no primeiro par de rodadas.

Com oito clientes, o pool reduziu as conexões upstream de 1.000 para 8 em cada rodada, uma queda de 99,2%. A vazão mediana aumentou de 735,37 para 1.840,82 requisições/s (2,50 vezes) e o p95 mediano caiu 24,4%, de 9,27 ms para 7,01 ms. O resultado inclui o efeito do modelo do servidor Python, que cria uma thread por conexão aceita. A medição de vazão combina o custo de abrir conexões TCP com o trabalho adicional do servidor para atendê-las.

O experimento cobre requisições GET curtas a um upstream em loopback. A duração das rodadas favorece o reuso de conexões ativas e deixa a expiração fora da medição de desempenho. A suíte de testes verifica separadamente o reuso de um socket ocioso, o descarte após fechamento pelo upstream e a expiração sem novas requisições. O benchmark não mede CPU, memória, redes remotas ou transferências de arquivos grandes.
