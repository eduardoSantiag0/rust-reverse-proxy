# Rust Reverse Proxy & Load Balancer

Projeto inspirado no [desafio técnico do PATOS UFSCar](https://github.com/patos-ufscar/psel)

Reverse Proxy TCP/HTTP e Load Balancer implementado do zero em Rust, utilizando prioritariamente a biblioteca padrão da linguagem, sem frameworks de rede ou bibliotecas de parsing HTTP.

O projeto explora conceitos de redes de computadores, programação concorrente, gerenciamento de conexões, distribuição de carga e tolerância a falhas.

## Features

- Reverse Proxy TCP (L4) e HTTP/1.1 (L7).
- Parser HTTP implementado do zero.
- Concorrência com Thread Pool e fila de capacidade limitada.
- Load Balancing: Round Robin e Least Connections.
- Active Health Checking e recuperação automática de upstreams.
- Streaming de dados com buffers limitados.
- Backpressure e gerenciamento de memória.
- Conexões persistentes e Connection Pooling.
- Timeouts, disponibilidade e tolerância a falhas.
- Configuração externa, observabilidade e access logs.
- Rate Limiting com Token Bucket
- Graceful Shutdown.
- Avaliação experimental de desempenho.

## Arquitetura

```
                          Reverse Proxy
                     ┌────────────────────┐
                     │    TCP Listener    │
                     │         ↓          │
                     │    Thread Pool     │
    Client ──────────►         ↓          │
                     │    HTTP Parser     │
                     │         ↓          │
                     │   Load Balancer    │
                     └─────────┬──────────┘
                               │
                   ┌───────────┼───────────┐
                   ▼           ▼           ▼
              Upstream A  Upstream B  Upstream C
```

A implementação utiliza sockets TCP, I/O bloqueante, concorrência baseada em threads e gerenciamento de estado compartilhado. O balanceador mantém informações sobre a disponibilidade e as conexões ativas de cada upstream.

## Executando

**Requisitos:** Rust, Docker e Docker Compose.

```bash
docker compose up -d
cargo run --release -- config proxy.conf
```

O proxy estará disponível em `http://localhost:8080`.

```bash
curl http://localhost:8080/
```

## Testes e benchmarks

```bash
cargo test

hey -n 10000 -c 8 -disable-keepalive \
    http://127.0.0.1:8080/
```

### Resultados preliminares

Benchmark local com 1.000 requisições, oito clientes concorrentes e keep-alive desabilitado no cliente.

| Métrica | Resultado |
| --- | ---: |
| Throughput | 1.557 req/s |
| Latência média | 5 ms |
| Latência p95 | 9,4 ms |
| Latência p99 | 12,2 ms |
| Taxa de sucesso | 100% |

Os resultados e experimentos estão disponíveis em [results/](results/).

---

## Diferencial D — Consistent Hashing e afinidade de arquivos

Nos requisitos principais deste trabalho, permitimos que todos os servidores utilizassem um diretório de armazenamento compartilhado.

Entretanto, suponha que cada servidor passe a armazenar seus próprios arquivos localmente.

Se um arquivo for enviado ao servidor A, uma requisição posterior ao servidor B poderá não encontrá-lo.

Implemente uma estratégia de distribuição baseada no identificador do arquivo, garantindo que requisições referentes ao mesmo arquivo sejam direcionadas ao mesmo upstream enquanto o conjunto de servidores permanecer estável.

Investigue o algoritmo de *Consistent Hashing*.

Considere o que acontece quando um servidor é adicionado ou removido.

Compare a quantidade de arquivos que têm seu servidor de destino alterado utilizando uma estratégia convencional de hashing e utilizando Consistent Hashing.

Observe que o algoritmo de distribuição, por si só, não garante a disponibilidade dos arquivos armazenados em um servidor que sofreu uma falha.

Também não garante que um arquivo continue disponível após a alteração do servidor ao qual está associado.

Documente essas limitações e discuta possíveis estratégias de migração e replicação.

## Diferencial E — Rate Limiting

Implemente um mecanismo que limite a quantidade de requisições que determinado cliente pode realizar em um intervalo de tempo.

Investigue os algoritmos *Token Bucket* e *Leaky Bucket*.

Clientes que excederem os limites estabelecidos deverão receber uma resposta `429 Too Many Requests`.

Estabeleça uma política para identificar os clientes submetidos à limitação.

O proxy HTTP identifica o cliente pelo IP da conexão TCP. Cada IP começa
com um balde cheio de `rate_limit_capacity` tokens e recupera um token a
cada `rate_limit_refill_interval_ms`. Cada requisição com cabeçalhos
válidos consome um token. Quando o balde fica vazio, o proxy devolve
`429 Too Many Requests`.

O `proxy.conf` de exemplo permite uma rajada de 100 requisições por IP
e repõe um token a cada 100 ms. Use `rate_limit_capacity=0` para
desativar o limite, que é o padrão quando a chave está ausente.


Considere que múltiplas requisições de um mesmo cliente poderão ser processadas simultaneamente por diferentes threads.

Tenha cuidado para que o próprio mecanismo de limitação não provoque crescimento ilimitado no consumo de memória.
