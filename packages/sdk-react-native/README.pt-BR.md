# obtter-react-native

[English](README.md) · **Português (Brasil)**

Envia o tráfego de rede e as métricas de desempenho (FPS, memória e CPU) de um app React Native para o inspetor desktop obtter.

Fora de `__DEV__`, `connect()` não faz nada.

## Instalar

O pacote ainda não está no npm. Gere o arquivo no repositório do obtter e instale no seu app:

```bash
# no repositório do obtter
pnpm --dir packages/sdk-react-native pack
# no seu app
npm install /caminho/para/obtter-react-native-0.2.0.tgz
```

No Android, o pacote traz um módulo nativo em Kotlin, ligado pelo autolinking. **Recompile o app** depois de instalar (`npx react-native run-android`); só recarregar o JavaScript não basta. No iOS não há código nativo.

## Usar

No início do arquivo de entrada (`index.js`), antes de importar o app:

```ts
import Obtter from 'obtter-react-native'

if (__DEV__) {
  Obtter.connect({ appName: 'Minha Loja' })
}
```

| Opção | Padrão | Para quê |
|---|---|---|
| `appName` | obrigatório | Identificar o app no desktop |
| `host` | `'localhost'` | IP do computador, no caso de Wi-Fi |
| `port` | `8552` | Porta do desktop |
| `ignoreUrls` | `[]` | Trechos ou expressões de URLs a não capturar |
| `redactHeaders` | `[]` | Headers enviados como `***` |
| `maxBodyBytes` | 2 MB | Limite por body |
| `performance` | `true` | Coletar FPS, memória e CPU |

`Obtter.disconnect()` encerra a conexão e desfaz a instrumentação.

No Android, emulador ou USB: `adb reverse tcp:8552 tcp:8552`.

## O que é capturado

Tudo o que passa pelo `XMLHttpRequest`: o `fetch` do React Native, o axios e bibliotecas baseadas neles.

Não são capturados: bibliotecas de rede nativas, imagens carregadas por componentes nativos e requisições feitas antes do `connect()`.

De binários e arquivos são enviados só tipo, nome e tamanho.

Headers como `Authorization` são enviados como estão, a menos que listados em `redactHeaders`.

## Métricas

Coletadas a cada segundo, só com o desktop conectado e o app em primeiro plano. Não entram na fila: o que acontece sem conexão não é enviado depois.

| Métrica | Android | iOS |
|---|---|---|
| UI FPS | Quadros da thread principal (`Choreographer`) | não medida |
| JS FPS | `requestAnimationFrame` na thread JS | igual |
| Memória | Residente do processo (RSS) | não medida |
| CPU | Tempo de CPU do processo; 100% = um núcleo, como no `top` | não medida |

As taxas usam o tempo realmente decorrido: depois de um travamento da thread JS, a amostra seguinte cobre o travamento inteiro, com JS FPS perto de zero.

Medir tem custo: o `requestAnimationFrame` acorda a thread JS a cada quadro, e o `Choreographer`, a thread principal. Para desligar, passe `performance: false`.
