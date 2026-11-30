# Redes de computadores — Reverse Proxy HTTP e Load Balancer (Rust)

Este repositório é um **template de trabalho prático**. O código inicial foi projetado para compilar em uma instalação Rust estável, mas as funções com `todo!()` ainda não estão implementadas. Os testes foram escritos para falhar até que os requisitos correspondentes sejam desenvolvidos.

## Como trabalhar

- Edite os arquivos de `src/`; você pode adicionar módulos e alterar detalhes internos. Preserve as interfaces públicas exercitadas pelos testes ou mantenha adaptadores compatíveis.
- Não altere os testes de avaliação nem o servidor auxiliar para obter aprovação artificial. Você pode adicionar testes próprios.
- Use `cargo test --test test1` para testar o Passo 1, `cargo test --test test2` para o Passo 2, e assim por diante até `test8`. `cargo test` executa todos os testes, inclusive os que ainda devem falhar.
- `cargo test --no-run` verifica se todos os testes compilam. `cargo fmt` formata o código.
- `python3 scripts/grade.py` executa os grupos e apresenta a pontuação automatizada (até 9/10). Cada grupo só pontua quando todos os seus testes passam. O Passo 9 vale 1 ponto, avaliado manualmente. Outros requisitos descritos no enunciado também exigem inspeção/testes manuais; a nota automática é indicativa, não certificação de conformidade completa.

### Executar

```bash
# Terminal 1: upstream de arquivos (Python 3 ou Docker)
python3 upstream/server.py --port 9001 --id A --root ./storage
# Terminal 2: proxy TCP, após o passo 1
cargo run -- tcp 127.0.0.1:8080 127.0.0.1:9001
# Ou modo HTTP, após o passo 3
cargo run -- http 127.0.0.1:8080 127.0.0.1:9001
# Após o passo 8
cargo run -- config proxy.conf
```

O modo HTTP inicial usa Round Robin por padrão. Para iniciar três upstreams: `docker compose up -d`. Use endereços `127.0.0.1:9001,127.0.0.1:9002,127.0.0.1:9003` (separados por vírgulas). O servidor auxiliar oferece `GET /`, `GET /health`, `PUT /files/NOME`, `GET /files/NOME` e `HEAD /files/NOME`, com o cabeçalho `X-Upstream-Id`. Não é necessário modificar esse servidor. Exemplos:

```bash
curl -T arquivo.bin http://127.0.0.1:8080/files/arquivo.bin
curl -o recebido.bin http://127.0.0.1:8080/files/arquivo.bin
sha256sum arquivo.bin recebido.bin
```

Consulte `API.md` para as convenções mínimas dos testes. Preencha `results/RELATORIO.md` e acrescente suas decisões técnicas ao README na entrega.

---

## Introdução

Neste trabalho, vamos implementar um *Reverse Proxy* HTTP capaz de distribuir requisições entre múltiplos servidores.

Diferentemente de um servidor HTTP convencional, nosso programa não será responsável por produzir o conteúdo solicitado pelo cliente. Em vez disso, deverá receber a requisição, selecionar um servidor de destino, encaminhar os dados e devolver ao cliente a resposta produzida por esse servidor.

Chamaremos esses servidores de destino de *upstreams*.

Ao longo deste trabalho, vamos investigar alguns dos problemas encontrados na implementação de servidores de rede, como recebimento parcial de mensagens, concorrência, gerenciamento de conexões, distribuição de carga, consumo de memória e indisponibilidade de servidores.

O protocolo HTTP utilizado neste trabalho será o HTTP/1.1, cuja especificação encontra-se principalmente nas seguintes RFCs:

- RFC 9110 — HTTP Semantics
- RFC 9112 — HTTP/1.1

Não é necessário implementar todas as funcionalidades previstas pelas RFCs. Entretanto, para as funcionalidades implementadas, o comportamento deverá respeitar as especificações do protocolo.

## Restrições

Sua implementação deverá ser realizada em Rust, utilizando prioritariamente a biblioteca padrão da linguagem.

**NÃO UTILIZE BIBLIOTECAS QUE IMPLEMENTEM OU ABSTRAIAM O PROTOCOLO HTTP, O PARSING DE REQUISIÇÕES, O PROXY OU O BALANCEAMENTO DE CARGA.**

Isso inclui bibliotecas como `hyper`, `reqwest`, `httparse`, `axum`, `actix-web` e `pingora`.

Bibliotecas que forneçam acesso a funcionalidades do sistema operacional poderão ser utilizadas, quando necessárias e devidamente justificadas.

O uso de `unsafe` não é obrigatório.

Para testar sua implementação, utilize `cargo test`, além de ferramentas como `curl`, `netcat`, Wireshark e `tcpdump`.

O trabalho vale 10 pontos, com atividades complementares opcionais.

## Preparação do ambiente

Para verificar o funcionamento do nosso proxy, precisaremos de servidores de destino capazes de receber requisições reais e executar algum trabalho útil.

Neste trabalho, utilizaremos servidores HTTP de arquivos como upstreams.

Você poderá utilizar um servidor de arquivos existente ou desenvolver uma aplicação auxiliar simples. O servidor deverá permitir o envio, armazenamento e recuperação de arquivos através do protocolo HTTP, incluindo arquivos binários.

Não é necessário que os servidores disponibilizem endpoints específicos, desde que seja possível realizar as operações necessárias para os testes.

Inicialmente, será suficiente executar uma única instância do servidor. Posteriormente, quando implementarmos o balanceamento de carga, precisaremos executar múltiplas instâncias.

É permitido utilizar Docker e Docker Compose para configurar o ambiente de testes.

**O servidor de arquivos não é o objeto principal deste trabalho. Não dedique tempo excessivo à implementação de funcionalidades que não estejam relacionadas ao funcionamento do proxy.**

---

## Passo 1 — Reverse Proxy TCP (1 ponto)

**Código-base:** Implemente `tcp::relay` e o modo TCP de `proxy::serve`. O teste exercita a comunicação entre sockets reais.

Nesta primeira etapa, vamos implementar um intermediário entre dois processos que se comunicam por meio do protocolo TCP.

Normalmente, quando um cliente deseja se comunicar com um servidor, ele estabelece uma conexão diretamente com o endereço desse servidor. Entretanto, nada impede que um terceiro processo receba essa conexão e estabeleça uma segunda conexão com o servidor de destino.

Implemente um programa capaz de escutar conexões TCP em uma porta configurável. Ao receber uma conexão de um cliente, seu programa deverá estabelecer uma nova conexão TCP com um servidor previamente configurado, denominado *upstream*.

A partir desse momento, todos os bytes recebidos do cliente deverão ser encaminhados ao upstream, assim como todos os bytes recebidos do upstream deverão ser encaminhados ao cliente.

Utilize `TcpListener` e `TcpStream`, disponíveis no módulo `std::net` da biblioteca padrão do Rust.

Inicialmente, não se preocupe com o conteúdo dos dados transmitidos. Seu programa deverá funcionar independentemente do protocolo de aplicação utilizado.

Entretanto, tome cuidado: o TCP fornece um fluxo contínuo de bytes, e não uma sequência de mensagens. Não existe garantia de que uma chamada à função de leitura retornará todos os bytes enviados pela outra ponta da conexão.

Também não existe garantia de que uma operação de escrita conseguirá transmitir todos os bytes fornecidos a ela.

Outro problema que você deverá enfrentar é que tanto o cliente quanto o servidor podem enviar dados a qualquer momento. Se seu programa estiver bloqueado esperando dados de uma das conexões, como poderá encaminhar os dados recebidos pela outra?

Sua implementação deverá permitir a comunicação bidirecional entre o cliente e o upstream.

Além disso, o encerramento de uma das conexões deverá ser tratado adequadamente. Lembre-se de que o TCP permite que uma das pontas encerre o envio de dados sem necessariamente deixar de recebê-los. Esse comportamento é conhecido como *half-close*.

Erros de comunicação e desconexões não deverão provocar o encerramento do proxy.

Neste momento, não é necessário atender múltiplos clientes simultaneamente.

Para testar sua implementação, utilize o `netcat` como cliente e como servidor de destino.

Ao final deste passo, deverá ser possível realizar uma comunicação entre dois processos sem que eles estabeleçam uma conexão diretamente entre si.

## Passo 2 — Parsing de requisições HTTP (1,5 ponto)

**Código-base:** Implemente `http::read_request_head`. A interface recebe um `BufRead`: preserve o corpo no mesmo leitor. `BodyKind` representa o enquadramento, não o conteúdo.

No passo anterior, nosso proxy encaminhava todos os bytes recebidos sem possuir qualquer conhecimento sobre seu conteúdo.

Essa abordagem caracteriza um proxy que opera na camada de transporte (L4).

Entretanto, determinadas decisões de encaminhamento podem depender de informações presentes na camada de aplicação (L7), como o caminho solicitado pelo cliente, o método HTTP ou os cabeçalhos de uma requisição.

Para que nosso proxy possa tomar decisões com base nessas informações, será necessário interpretar o protocolo HTTP.

A especificação do HTTP/1.1 encontra-se na RFC 9112.

Considere a seguinte requisição:

```
GET /files/document.pdf HTTP/1.1
Host: localhost:8080
Accept: application/pdf
```

Uma requisição HTTP possui uma linha inicial, seguida de campos de cabeçalho, uma linha vazia e, dependendo da requisição, um corpo.

Implemente um parser capaz de extrair:

- Método HTTP;
- Caminho e parâmetros da requisição;
- Versão do protocolo;
- Cabeçalhos;
- Informações necessárias para determinar o tamanho e a presença do corpo da requisição.

Observe que o término dos cabeçalhos é representado pela sequência de bytes `\r\n\r\n`.

Mas o que acontece se essa sequência for recebida parcialmente? E se uma operação de leitura retornar todos os cabeçalhos e também os primeiros bytes do corpo da requisição?

Assim como ocorre em outros protocolos implementados sobre TCP, seu programa deverá manter os dados recebidos que ainda não foram processados.

Inicialmente, implemente o suporte a corpos delimitados pelo cabeçalho `Content-Length`.

Lembre-se de que o valor desse cabeçalho representa uma quantidade de bytes, e não necessariamente uma quantidade de caracteres. O corpo de uma requisição poderá conter dados binários que não constituem uma string UTF-8 válida.

Os nomes dos campos de cabeçalho HTTP não fazem distinção entre letras maiúsculas e minúsculas.

Também deverão ser estabelecidos limites para o tamanho dos cabeçalhos e dos corpos das requisições.

Considere ainda o que aconteceria caso uma requisição apresentasse dois cabeçalhos `Content-Length` com valores diferentes, ou apresentasse simultaneamente os cabeçalhos `Content-Length` e `Transfer-Encoding`.

Essas situações podem provocar interpretações diferentes da mesma mensagem por parte do proxy e do servidor de destino, dando origem a uma classe de vulnerabilidades conhecida como *HTTP Request Smuggling*.

Consulte a RFC 9112 e implemente uma política que rejeite enquadramentos ambíguos ou não suportados.

Não é necessário implementar o suporte a *chunked transfer encoding* neste momento. Requisições que utilizem esse mecanismo deverão ser rejeitadas de maneira apropriada, e a conexão deverá ser encerrada.

Implemente testes unitários para verificar o comportamento do parser diante de requisições válidas, malformadas e recebidas parcialmente.

Ao final deste passo, seu programa deverá ser capaz de identificar e interpretar os componentes de uma requisição HTTP antes de encaminhá-la ao servidor de destino.

**Não utilize nenhuma biblioteca de parsing HTTP.**

## Passo 3 — Reverse Proxy HTTP (1,5 ponto)

**Código-base:** Implemente `http::read_response_head` e `proxy::forward_http`. Integre ao modo HTTP de `proxy::serve` (inicialmente sequencial).

No Passo 1, implementamos um proxy que encaminhava bytes entre duas conexões TCP. No Passo 2, desenvolvemos um mecanismo capaz de interpretar requisições HTTP.

Agora, vamos combinar essas duas implementações para construir um proxy que opere na camada de aplicação.

Diferentemente da implementação inicial, nosso proxy deverá compreender os limites das mensagens HTTP e realizar as modificações necessárias antes de encaminhá-las.

O proxy deverá:

1. Receber e interpretar a requisição HTTP.
2. Estabelecer uma conexão TCP com o upstream.
3. Encaminhar a requisição ao upstream.
4. Receber e interpretar a resposta HTTP.
5. Encaminhar a resposta ao cliente.

Note que o proxy precisará interpretar não apenas as requisições recebidas dos clientes, mas também o enquadramento das respostas produzidas pelos upstreams.

Como saber quando uma resposta terminou? Devemos esperar que o servidor encerre a conexão ou existe alguma informação nos cabeçalhos que permita determinar isso?

Consulte a RFC 9112.

Nesta etapa, implemente o encaminhamento de:

- Respostas delimitadas por `Content-Length`;
- Respostas delimitadas pelo encerramento da conexão;
- Respostas que não possuem corpo, considerando tanto o método da requisição quanto o código de resposta.

Respostas informacionais e mecanismos não suportados deverão receber tratamento explicitamente documentado.

É permitido utilizar uma conexão por requisição, desde que o comportamento seja corretamente indicado pelos cabeçalhos HTTP.

O proxy deverá tratar corretamente os cabeçalhos específicos de uma conexão, conhecidos como *hop-by-hop headers*, incluindo os campos indicados pelo cabeçalho `Connection`.

Observe que alguns desses cabeçalhos estão relacionados ao enquadramento da própria mensagem. Removê-los indiscriminadamente, sem considerar como os dados serão encaminhados, poderá produzir mensagens HTTP inválidas.

Também deverá adicionar o cabeçalho `Via` e possuir uma política documentada para os cabeçalhos `Host` e `X-Forwarded-For`.

Informações de identificação do cliente recebidas em cabeçalhos não deverão ser consideradas confiáveis sem uma política explícita de confiança.

Requisições malformadas deverão receber uma resposta `400 Bad Request`. Mensagens que excedam os limites estabelecidos deverão receber códigos de resposta apropriados.

Configure o servidor de arquivos apresentado na preparação do ambiente como upstream do proxy.

Realize os seguintes testes:

- Acesso ao servidor pelo navegador através do proxy;
- Envio e recuperação de arquivos;
- Transferência de arquivos binários;
- Solicitação de um arquivo inexistente;
- Envio de uma requisição malformada;
- Transferência de um arquivo maior que o buffer de leitura;
- Recebimento de uma resposta HTTP incompleta ou inválida.

Utilize SHA-256 para verificar se os arquivos recuperados são idênticos aos arquivos originalmente enviados.

Ao final deste passo, deverá ser possível utilizar o servidor de arquivos normalmente pelo navegador, acessando exclusivamente o endereço do proxy.

## Passo 4 — Concorrência (1 ponto)

**Código-base:** Implemente `pool::ThreadPool` e utilize-o em `proxy::serve`. A API `try_execute` devolve o trabalho se a fila estiver cheia. A política HTTP do servidor poderá ser 503 ou fechamento, desde que documentada.

Imagine que um cliente esteja realizando o download de um arquivo de 500 MB.

Caso nosso servidor processe apenas uma conexão por vez, todos os demais clientes precisarão aguardar o término dessa transferência antes que suas requisições possam ser atendidas.

Esse comportamento é indesejável.

Modifique sua implementação para permitir que múltiplos clientes sejam atendidos concorrentemente.

Inicialmente, você poderá utilizar uma thread para cada conexão recebida. Entretanto, considere o seguinte problema: o que aconteceria caso milhares de clientes estabelecessem conexões simultaneamente?

A criação de uma quantidade ilimitada de threads poderá provocar um consumo excessivo de memória e aumentar o custo de escalonamento realizado pelo sistema operacional.

Implemente uma estratégia que limite a quantidade de trabalho concorrente.

Uma possível abordagem consiste em implementar um *thread pool* com uma fila de tamanho limitado.

Caso escolha essa abordagem, você deverá implementar o gerenciamento do pool, a distribuição de trabalho e a sincronização entre as threads.

Quando a capacidade máxima de processamento for atingida, novas conexões deverão ser tratadas de acordo com uma política de sobrecarga explicitamente definida.

Tome cuidado para não manter mecanismos de sincronização bloqueados durante operações de rede desnecessariamente. Caso isso aconteça, sua implementação poderá ser concorrente apenas em teoria.

Sua implementação deverá permitir que clientes realizem uploads e downloads simultaneamente, sem corromper os dados transferidos.

Verifique também se uma conexão encerrada inesperadamente libera os recursos utilizados para atendê-la.

Justifique no README o modelo de concorrência escolhido e suas limitações.

## Passo 5 — Balanceamento de carga (1,5 ponto)

**Código-base:** Implemente `balance::Balancer::acquire` e a liberação de `Lease` ao sair de escopo. Integre a seleção em `proxy::serve`. O construtor já fornece o estado inicial.

Neste passo, vamos transformar nosso Reverse Proxy em um Load Balancer.

Até agora, todas as requisições eram encaminhadas para um único servidor de destino.

Modifique sua implementação para que múltiplos upstreams possam ser cadastrados simultaneamente.

Para cada nova requisição, o proxy deverá selecionar um dos servidores disponíveis de acordo com uma política de distribuição.

Execute pelo menos três instâncias do servidor de arquivos configurado anteriormente.

Cada instância deverá possuir algum mecanismo que permita identificá-la nas respostas ou nos logs.

Para evitar que a localização física dos arquivos interfira nos testes de balanceamento, será permitido que os servidores utilizem um diretório de armazenamento compartilhado.

Implemente os seguintes algoritmos.

### Round Robin

Distribua as requisições sequencialmente entre os servidores cadastrados.

Considerando três servidores A, B e C, requisições sucessivas deverão ser atribuídas na seguinte ordem:

```
A → B → C → A → B → C
```

Observe que a seleção poderá ocorrer simultaneamente em diferentes threads. Portanto, é necessário garantir que o estado utilizado pelo algoritmo seja atualizado corretamente.

A ordem de conclusão das requisições não será necessariamente igual à ordem em que os servidores foram selecionados.

Leve esse comportamento em consideração ao desenvolver seus testes.

### Least Connections

Encaminhe cada requisição ao servidor que possuir a menor quantidade de conexões ativas destinadas ao atendimento de clientes.

Para isso, será necessário manter informações sobre o estado de cada upstream.

Entretanto, considere o seguinte problema: duas threads podem consultar simultaneamente a quantidade de conexões ativas de um servidor e chegar à mesma conclusão antes que qualquer uma delas atualize esse valor.

Como garantir que a seleção do servidor e a atualização do contador ocorram de maneira consistente?

Uma conexão deverá deixar de ser contabilizada quando for encerrada, inclusive quando ocorrerem erros durante o encaminhamento da requisição.

Investigue também como os mecanismos de gerenciamento de recursos do Rust podem ajudar a garantir que esses contadores sejam atualizados mesmo quando uma função termina antecipadamente.

Estabeleça uma política para situações em que múltiplos servidores possuam a mesma quantidade de conexões ativas.

O algoritmo de distribuição deverá ser configurável sem que seja necessário recompilar o programa.

Realize testes com requisições sequenciais, simultâneas e com diferentes tempos de resposta.

## Passo 6 — Disponibilidade e tolerância a falhas (1 ponto)

**Código-base:** Implemente `health::probe`, `health::start` e `Balancer::record_probe`; integre as verificações em `proxy::serve` e trate falhas em `forward_http`.

Até agora, assumimos que todos os servidores cadastrados estão disponíveis.

Mas o que acontece se um dos upstreams for encerrado inesperadamente? Nosso Load Balancer continuará enviando requisições para ele?

Implemente um mecanismo de verificação periódica de disponibilidade, conhecido como *active health checking*.

O proxy deverá realizar requisições HTTP a um caminho configurável de cada servidor em intervalos definidos.

Após uma quantidade configurável de falhas consecutivas, um servidor deverá ser considerado indisponível e removido temporariamente da seleção de upstreams.

Quando voltar a responder corretamente às verificações de saúde, deverá ser reintegrado automaticamente.

As verificações de disponibilidade deverão ocorrer independentemente do atendimento das requisições dos clientes.

Além disso, trate falhas que ocorram durante o encaminhamento de requisições reais, independentemente do resultado da última verificação de saúde.

Configure limites de tempo para o estabelecimento de conexões, leitura e escrita.

Considere os seguintes códigos de resposta:

- `502 Bad Gateway`: falha na comunicação ou resposta inválida do upstream;
- `503 Service Unavailable`: nenhum upstream disponível;
- `504 Gateway Timeout`: o upstream não respondeu dentro do tempo estabelecido.

Caso parte da resposta já tenha sido encaminhada ao cliente, poderá não ser mais possível enviar um desses códigos. Nesse caso, encerre a conexão adequadamente.

Tenha cuidado com a repetição automática de requisições. Uma requisição que falhou durante o recebimento da resposta pode já ter produzido efeitos no servidor de destino.

Não é obrigatório implementar tentativas automáticas neste passo. Caso decida implementá-las, documente em quais circunstâncias sua implementação considera seguro realizar uma nova tentativa.

Para testar sua implementação, encerre uma das instâncias enquanto o proxy estiver recebendo requisições.

Verifique se as requisições posteriores são direcionadas aos servidores disponíveis e se o servidor encerrado volta a ser utilizado após sua recuperação.

## Passo 7 — Streaming e gerenciamento de memória (1 ponto)

**Código-base:** Implemente `http::copy_body` e use-o em `forward_http`. O método recebe o mesmo leitor usado para os cabeçalhos.

Considere que um cliente solicite o download de um arquivo de 2 GB.

Se o proxy precisar receber toda a resposta do servidor antes de começar a encaminhá-la ao cliente, precisará armazenar uma quantidade excessiva de dados em memória.

Além disso, o cliente precisará aguardar o término da transferência entre o upstream e o proxy antes de começar a receber os dados.

No Passo 1, já trabalhamos com o encaminhamento progressivo de bytes entre conexões TCP. Entretanto, após introduzirmos o parsing HTTP, nossa implementação pode ter passado a armazenar mensagens completas antes de encaminhá-las.

Modifique sua implementação HTTP para encaminhar progressivamente os corpos das requisições e das respostas, respeitando os limites de cada mensagem.

Caso sua implementação já realize esse encaminhamento progressivo, verifique se ela satisfaz todos os requisitos deste passo.

O encaminhamento deverá ser realizado utilizando buffers de tamanho limitado, independentemente do tamanho total do arquivo transferido.

Considere também a situação em que o upstream produz dados mais rapidamente do que o cliente consegue recebê-los.

Como impedir que os dados ainda não enviados sejam acumulados indefinidamente em memória?

Esse problema está relacionado ao conceito de *backpressure*.

Sua implementação deverá controlar o fluxo de dados de maneira que clientes lentos não provoquem crescimento ilimitado no consumo de memória.

Observe que o próprio TCP fornece mecanismos de controle de fluxo. Investigue de que maneira esses mecanismos interagem com as operações de leitura e escrita realizadas pelo seu programa.

Utilize arquivos de diferentes tamanhos para verificar experimentalmente o comportamento do programa.

Realize também testes nos quais a velocidade de recebimento do cliente seja artificialmente limitada.

Verifique:

- O consumo de memória do proxy durante a transferência;
- O tempo até o recebimento dos primeiros bytes do corpo;
- A integridade dos arquivos transferidos;
- O comportamento do proxy diante de clientes lentos.

Compare os hashes SHA-256 dos arquivos originais e dos arquivos recuperados através do proxy, garantindo que nenhuma alteração tenha sido introduzida durante a transferência.

## Passo 8 — Configuração e observabilidade (0,5 ponto)

**Código-base:** Implemente `Config::parse`, `Config::validate` e `logging::write_access_log`. Use a configuração e os logs no servidor.

Até este momento, diversas propriedades do programa podem estar definidas diretamente no código-fonte ou distribuídas entre diferentes mecanismos de configuração.

Modifique sua implementação para centralizar essas configurações e permitir que sejam alteradas externamente.

Deverão ser configuráveis:

- Endereço e porta do proxy;
- Lista de upstreams;
- Algoritmo de balanceamento;
- Limites de concorrência;
- Intervalo e caminho das verificações de disponibilidade;
- Timeouts;
- Limites de tamanho das mensagens HTTP.

O programa deverá validar as configurações fornecidas antes de iniciar sua execução.

Implemente também um sistema de logs que permita identificar:

- Método e caminho da requisição;
- Upstream selecionado;
- Código de resposta;
- Tempo de processamento;
- Quantidade de bytes transferidos;
- Falhas de comunicação;
- Alterações no estado de disponibilidade dos upstreams.

Evite registrar o conteúdo integral dos arquivos transferidos ou informações sensíveis presentes nos cabeçalhos e parâmetros das requisições.

Os logs deverão permitir investigar o comportamento do proxy sem a necessidade de modificar seu código-fonte.

## Passo 9 — Avaliação experimental (1 ponto)

**Código-base:** Execute `scripts/benchmark.sh` e preencha `results/RELATORIO.md`. Este passo depende de experimentos reais e não recebe nota automática.

O fato de um programa funcionar corretamente não significa necessariamente que sua implementação seja eficiente.

Neste último passo, vamos avaliar experimentalmente o comportamento do Load Balancer.

Utilize uma ferramenta como `wrk`, `hey` ou `oha` para gerar carga sobre sua implementação.

Realize experimentos com:

- Acesso direto ao servidor de arquivos;
- Reverse Proxy utilizando um único upstream;
- Load Balancer utilizando dois upstreams;
- Load Balancer utilizando três upstreams;
- Balanceamento com Round Robin;
- Balanceamento com Least Connections;
- Upstreams com diferentes tempos de resposta;
- Encerramento inesperado de um upstream durante um teste.

Realize os experimentos utilizando diferentes níveis de concorrência.

Para cada experimento, registre, quando aplicável:

- Requisições por segundo;
- Vazão de transferência em bytes por segundo;
- Latência média;
- Percentis de latência p95 e p99;
- Consumo de CPU;
- Consumo de memória;
- Taxa de erros;
- Distribuição das requisições entre os servidores.

Repita cada experimento pelo menos três vezes, mantendo as mesmas condições de execução.

Certifique-se de que as ferramentas de geração de carga utilizem configurações compatíveis com as funcionalidades HTTP implementadas pelo proxy.

Documente o hardware, o sistema operacional, as configurações utilizadas e as condições em que os experimentos foram realizados.

Observe que executar todos os upstreams na mesma máquina poderá introduzir competição pelos mesmos recursos de processamento, memória, armazenamento e rede.

Apresente os resultados utilizando tabelas ou gráficos e responda às seguintes questões:

1. Qual foi o overhead introduzido pelo Reverse Proxy?
2. A adição de novos upstreams aumentou proporcionalmente a capacidade de atendimento?
3. Em quais circunstâncias o Least Connections apresentou vantagens sobre o Round Robin?
4. Qual componente apresentou os principais gargalos de desempenho?
5. Como o aumento da concorrência afetou a latência e a vazão do sistema?
6. O consumo de memória aumentou proporcionalmente ao tamanho dos arquivos transferidos?
7. Como o sistema se comportou durante a indisponibilidade de um upstream?
8. Quais limitações da implementação impediriam sua utilização em um ambiente de produção?

Não é necessário que o Load Balancer apresente resultados superiores em todos os experimentos.

O objetivo deste passo é compreender e explicar os resultados obtidos, mesmo quando eles não correspondem às expectativas iniciais.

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
