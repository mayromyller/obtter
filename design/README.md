# Design: obtter

Protótipo estático com dados fictícios. Abra `index.html`.

Este design define como o obtter deve ser. Ele não descreve o que o app faz hoje.

## Ideias centrais

- **Overview** com Performance, Network e Native Logs ao mesmo tempo, e o detalhe da requisição ao lado.
- **Performance** com as quatro métricas em cartões, o gráfico da escolhida na janela de 30 s, 1 min ou 5 min, os eventos marcados no gráfico e os componentes mais lentos.
- **Navegação na lateral**, só com ícones (Overview, Network, Performance, Native Logs). Não há barra de cima: o nome obtter fica no botão que expande a lateral, e o tema, no pé dela, acima da conexão.
- **Header de ponta a ponta:** URL e ações numa linha, busca com filtros na outra. O resultado fica no topo da Resposta.
- **Lista única** em ordem cronológica, mostrando o arquivo que disparou cada chamada.
- **Requisição e resposta visíveis juntas**, com reenviar e copiar como.
- **Somente tráfego real** do dispositivo: sem mock.
- **Cores:** petróleo e coral. Coral é ação e seleção; verde, âmbar e vermelho indicam estado. Métodos e itens normais são neutros.
- **Forma:** painéis separados por linhas, uma família de texto, mono só para código, um raio de 6px.

Os temas usam `light-dark()`, que exige um WebKitGTK recente (2.44 ou mais novo) no Linux.

## Referências

| Referência | Inspiração |
|---|---|
| Flipper | Várias ferramentas no mesmo app |
| Requestly | Inspeção das chamadas capturadas |
| HTTPie | Barra de URL, requisição e resposta separadas, reenvio |
| Rozenite | Prévia conforme o conteúdo, WebSocket, tempos |

## O que é interativo

A lateral começa comprimida e expande pelo botão no topo dela. O botão de gravar aparece só na Overview.

Seleção, abas, filtros, busca (`/`), pausa, limpar, tema e menu de cópia. Na Performance: janela de tempo, métrica do gráfico e evento marcado.
Reenviar, copiar são apenas visuais. `app.js` cuida só da busca.
