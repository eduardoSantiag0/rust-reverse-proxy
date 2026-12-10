# Rust Reverse Proxy & Load Balancer

Projeto inspirado no [desafio técnico do PATOS UFSCar](https://github.com/patos-ufscar/psel)

Reverse Proxy TCP/HTTP e Load Balancer implementado do zero em Rust, utilizando prioritariamente a biblioteca padrão da linguagem, sem frameworks de rede ou bibliotecas de parsing HTTP.

O projeto explora conceitos de redes de computadores, programação concorrente, gerenciamento de conexões, distribuição de carga e tolerância a falhas.

## Features

- Reverse Proxy TCP (L4) e HTTP/1.1 (L7).
- Parser HTTP implementado do zero.
- Thread Pool com fila de capacidade limitada.
- Load Balancing: Round Robin e Least Connections.
- Active Health Checking e recuperação automática de upstreams.
- Streaming de arquivos binários com buffers limitados.
- Backpressure e gerenciamento de recursos.
- Connection Pooling para conexões upstream.
- Timeouts e tratamento de falhas.
- Configuração externa e access logs.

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

# Atividades complementares

As atividades a seguir são opcionais e poderão ser realizadas após a conclusão dos requisitos principais.

## Diferencial A — Conexões persistentes e Connection Pooling

Até o momento, uma nova conexão TCP pode estar sendo estabelecida para cada requisição encaminhada ao upstream.

Entretanto, estabelecer uma conexão possui um custo.

Implemente o reaproveitamento de conexões HTTP/1.1 persistentes entre o proxy e os upstreams.

Para isso, desenvolva um mecanismo de gerenciamento de conexões disponíveis, ocupadas e expiradas.

Considere que um servidor poderá encerrar uma conexão ociosa antes que o proxy tente reutilizá-la.

Investigue também como identificar corretamente o término de uma mensagem HTTP sem depender do encerramento da conexão.

Uma conexão somente deverá retornar ao pool quando estiver em condições de ser reutilizada com segurança.

Estabeleça limites para a quantidade de conexões mantidas no pool e para o tempo durante o qual poderão permanecer ociosas.

Compare o desempenho dessa implementação com a versão que estabelece uma nova conexão para cada requisição.

Caso necessário, adapte o algoritmo Least Connections para distinguir conexões ocupadas de conexões ociosas.

Em modo HTTP, o proxy mantém até `max_idle_per_upstream` conexões ociosas por endereço (padrão 8). O prazo de ociosidade é configurado por `upstream_idle_timeout_ms` (padrão 30000). Use `max_idle_per_upstream=0` para abrir uma conexão upstream por requisição.

O pool reutiliza conexões HTTP/1.1 após respostas completas com tamanho conhecido ou sem corpo, desde que o upstream permita persistência. O proxy descarta conexões expiradas e verifica se o upstream já fechou o socket antes de reutilizá-lo. Se a conexão falhar durante a requisição, o proxy descarta o socket sem reenviar a requisição. O Least Connections conta as reservas em andamento e as conexões com clientes continuam sendo encerradas após cada resposta.

Veja a [comparação em loopback](results/RELATORIO.md#diferencial-a--pool-de-conexões-http11).

## Diferencial B — Chunked Transfer Encoding

Nem sempre o servidor conhece antecipadamente o tamanho do conteúdo que irá produzir.

Nesses casos, o HTTP/1.1 permite que o corpo de uma mensagem seja transmitido em fragmentos, utilizando o mecanismo de *chunked transfer encoding*.

Implemente o suporte a esse mecanismo de acordo com a RFC 9112.

Sua implementação deverá lidar com fragmentos recebidos parcialmente, extensões de chunks e trailers, respeitando os limites de recursos estabelecidos.

Considere que o delimitador de um chunk, seu tamanho e seu conteúdo poderão ser recebidos em diferentes operações de leitura.

A implementação deverá rejeitar mensagens que não respeitem o enquadramento esperado.

Teste o encaminhamento de mensagens chunked sem armazenar integralmente seus corpos em memória.

## Diferencial C — Multiplexação de I/O

Uma das limitações dos modelos baseados em threads bloqueantes é o custo associado ao gerenciamento de uma grande quantidade de conexões simultâneas.

Implemente uma segunda versão do mecanismo de atendimento de conexões utilizando I/O não bloqueante e multiplexação de eventos.

Em sistemas Linux, investigue a interface `epoll`.

É permitido utilizar bibliotecas que forneçam acesso direto às funcionalidades do sistema operacional, como `libc` ou `rustix`, desde que a lógica de gerenciamento das conexões seja implementada por você.

Sua implementação deverá preservar o estado individual de cada conexão, incluindo:

- Bytes recebidos parcialmente;
- Estado do parser HTTP;
- Dados pendentes de envio;
- Conexão correspondente ao upstream;
- Timeouts.

Considere que uma notificação de disponibilidade para leitura ou escrita não significa necessariamente que toda a operação desejada poderá ser concluída.

Investigue também a diferença entre os modos de operação *level-triggered* e *edge-triggered*.

Justifique o modo escolhido e explique como sua implementação trata operações que não podem ser concluídas imediatamente.

Compare experimentalmente essa versão com a implementação baseada em threads.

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

Considere que múltiplas requisições de um mesmo cliente poderão ser processadas simultaneamente por diferentes threads.

Tenha cuidado para que o próprio mecanismo de limitação não provoque crescimento ilimitado no consumo de memória.

## Diferencial F — Graceful Shutdown

Ao receber um sinal de encerramento do sistema operacional, o proxy deverá parar de aceitar novas conexões, mas permitir que as operações em andamento sejam concluídas dentro de um limite de tempo configurável.

Após esse período, os recursos restantes deverão ser liberados e o processo deverá ser encerrado.

Investigue como coordenar o encerramento entre as diferentes threads ou componentes responsáveis pelo processamento das conexões.

Considere também o encerramento das verificações periódicas de disponibilidade, das filas de trabalho e dos mecanismos de gerenciamento de conexões.

---

# Entrega

O projeto deverá ser entregue em um repositório Git, contendo:

- Código-fonte da implementação;
- Configuração do ambiente de testes e dos servidores de arquivos;
- Testes unitários;
- Testes de integração;
- Scripts para execução dos experimentos;
- Exemplo de configuração;
- Resultados da avaliação experimental;
- README.

O README deverá descrever:

- Como compilar e executar o projeto;
- Arquitetura da implementação;
- Protocolos e funcionalidades suportados;
- Modelo de concorrência utilizado;
- Algoritmos de balanceamento implementados;
- Decisões técnicas e alternativas consideradas;
- Problemas encontrados durante o desenvolvimento;
- Resultados dos experimentos;
- Limitações conhecidas;
- Materiais e referências utilizados.