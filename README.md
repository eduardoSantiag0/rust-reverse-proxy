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
diferentes threads.
